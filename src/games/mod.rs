//! Perfiles persistentes por juego. La interfaz nunca proporciona rutas ni
//! valores de escritura. Se comprueba de nuevo el plan al confirmar.
mod catalog;
mod format;
mod locate;
mod plan;
mod storage;
#[cfg(test)]
pub(crate) mod tests;

use crate::cleanup::fs_guard::{self as guard, Stamp};
use catalog::Profile;
pub use locate::{latency, scan};
pub use plan::Fact;
use std::{
    io,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Preset {
    #[default]
    Balanced,
    Fast,
}
impl Preset {
    /// En los juegos de `latency`, Reflex solo se propone si la gráfica es NVIDIA.
    pub fn latency(nvidia: bool) -> Self {
        if nvidia { Self::Fast } else { Self::Balanced }
    }
}

#[derive(Default)]
pub struct Library {
    pub games: Vec<Game>,
    pub preset: Preset,
    pub feedback: Option<(bool, String)>,
    job: Option<Receiver<Reply>>,
}
/// Juegos leídos y, si se aplicaron perfiles, cómo fue.
struct Reply {
    games: Vec<Game>,
    outcome: Option<(bool, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    pub name: String,
    /// Logo guardado en el equipo, por si el juego no sale en la Biblioteca.
    pub logo: String,
    pub variant: String,
    pub readonly: bool,
    pub conflict: bool,
    pub damaged: bool,
    profile: &'static Profile,
    values: Vec<plan::Value>,
    restore: Option<Vec<plan::Change>>,
    dir: PathBuf,
    stamp: Stamp,
    backup: Option<Stamp>,
}

impl Game {
    pub fn saved(&self) -> bool {
        self.backup.is_some() || self.damaged
    }
    pub fn changes(&self, preset: Preset) -> Vec<plan::Change> {
        self.restore
            .clone()
            .unwrap_or_else(|| plan::plan(&self.values, preset))
    }
    /// Nombre del juego para mostrarlo. `name` puede ser el de su carpeta.
    pub fn title(&self) -> &str {
        catalog::title(&self.name)
    }
    /// Su archivo está protegido y la app no lo cambia en este juego.
    pub fn locked(&self) -> bool {
        self.readonly && !self.profile.relock
    }
    pub fn available(&self, preset: Preset) -> bool {
        !self.locked() && !self.damaged && self.change_count(preset) > 0
    }
    /// Tiene margen de mejora y la app aún no lo cambió.
    pub fn pending(&self, preset: Preset) -> bool {
        !self.saved() && self.available(preset)
    }
    /// Los ajustes que mira un perfil, con su valor actual y siempre en el mismo
    /// orden, sin depender de cómo escriba cada juego su archivo.
    pub fn facts(&self, preset: Preset) -> Vec<Fact> {
        let mut facts: Vec<_> = self.values.iter().filter_map(|v| v.fact(preset)).collect();
        facts.sort_by_key(|fact| fact.label);
        facts
    }
    pub fn change_count(&self, preset: Preset) -> usize {
        self.restore
            .as_ref()
            .map_or_else(|| plan::targets(&self.values, preset).len(), Vec::len)
    }
    fn inspect(
        profile: &'static Profile,
        dir: &Path,
        name: &str,
        variant: &str,
    ) -> Option<(Self, String)> {
        let (text, stamp, readonly) = storage::read(&dir.join(profile.file), 256 * 1024).ok()?;
        let values = plan::parse(profile, &text);
        let path = dir.join(profile.backup);
        let (backup, restore, conflict, damaged) = match storage::read(&path, 2048) {
            Err(e) if e.kind() == io::ErrorKind::NotFound && !path.is_symlink() => {
                (None, None, false, false)
            }
            Err(_) => (None, None, false, true),
            Ok((data, id, locked)) => {
                match plan::undo(profile, values.as_deref().unwrap_or_default(), &data) {
                    Some((changes, conflict)) => (Some(id), Some(changes), conflict, locked),
                    None => (Some(id), None, false, true),
                }
            }
        };
        if values.is_none() && !damaged {
            return None;
        }
        Some((
            Self {
                name: name.into(),
                logo: crate::play::logo(catalog::title(name)).unwrap_or_default(),
                variant: variant.into(),
                profile,
                dir: dir.into(),
                stamp,
                backup,
                values: values.unwrap_or_default(),
                readonly,
                conflict,
                damaged,
                restore,
            },
            text,
        ))
    }
    /// Las modificaciones posteriores de un juego requieren confirmación
    /// individual con la lista actualizada. La restauración global las omite.
    pub fn commit(&self, preset: Preset, individual: bool) -> Result<(), &'static str> {
        // Los juegos vuelven a escribir su archivo al cerrarse, así que un cambio
        // hecho con el juego abierto se perdería.
        let open = crate::process::running(self.profile.processes)
            || crate::process::list()
                .iter()
                .any(|p| p.game || p.name.to_lowercase().starts_with(&self.name.to_lowercase()));
        if open {
            return Err("Cierra los juegos abiertos y vuelve a intentarlo.");
        }
        self.write(preset, individual)
    }
    fn write(&self, preset: Preset, individual: bool) -> Result<(), &'static str> {
        const STALE: &str = "La configuración cambió. Vuelve a revisarla.";
        const BLOCKED: &str =
            "No se pudo escribir en el archivo del juego. Su copia sigue guardada.";
        if !self.available(preset) || (self.conflict && !individual) {
            return Err("Un juego cambió después. Revísalo en su página para restaurarlo.");
        }
        let _pins = guard::directories(&self.dir, false).map_err(|_| STALE)?;
        let (now, text) =
            Self::inspect(self.profile, &self.dir, &self.name, &self.variant).ok_or(STALE)?;
        if now != *self {
            return Err(STALE);
        }
        let changes = self.changes(preset);
        let edited = plan::edit(text.clone(), &changes).ok_or(STALE)?;
        let backup = self.dir.join(self.profile.backup);
        let file = self.dir.join(self.profile.file);
        let id = match self.backup {
            Some(id) => id,
            None => storage::save(&backup, &plan::encode(&changes)).map_err(|_| BLOCKED)?,
        };
        // Mantener el respaldo abierto durante la sustitución. No se puede
        // truncar, mover ni borrar hasta verificar la escritura.
        let (held, identity) = guard::config(&backup).map_err(|_| BLOCKED)?;
        if identity != id {
            return Err(STALE);
        }
        if text != edited {
            storage::replace(&file, self.stamp, &text, &edited, self.profile.relock)
                .map_err(|_| BLOCKED)?;
        }
        drop(held);
        if self.saved() {
            let (handle, actual) = guard::checked(&backup, true).map_err(|_| BLOCKED)?;
            if actual != id {
                return Err(STALE);
            }
            guard::delete(&handle).map_err(|_| BLOCKED)?;
        }
        Ok(())
    }
}

/// Restaura varios juegos y devuelve por qué falló cada uno que falló. Un mismo
/// archivo puede tener perfil gráfico y de retraso: tras restaurar el primero,
/// el segundo se vuelve a leer.
pub fn restore(games: &[Game]) -> Vec<&'static str> {
    restore_with(games, |game| game.commit(Preset::default(), false))
}
fn restore_with(
    games: &[Game],
    commit: impl Fn(&Game) -> Result<(), &'static str>,
) -> Vec<&'static str> {
    let mut touched: Vec<PathBuf> = vec![];
    let mut problems = vec![];
    for game in games {
        let file = game.dir.join(game.profile.file);
        let again = touched
            .contains(&file)
            .then(|| Game::inspect(game.profile, &game.dir, &game.name, &game.variant))
            .flatten();
        let current = again.as_ref().map_or(game, |(fresh, _)| fresh);
        problems.extend(commit(current).err());
        touched.push(file);
    }
    problems
}

impl Library {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// Juegos a los que se puede aplicar el perfil elegido.
    pub fn ready(&self) -> Vec<Game> {
        self.games
            .iter()
            .filter(|g| g.pending(self.preset))
            .cloned()
            .collect()
    }
    pub fn refresh(&mut self, notify: crate::disk::explorer::Notify) {
        self.start(vec![], notify);
    }
    /// Guarda el perfil elegido en varios juegos. Si uno falla, sigue el resto.
    pub fn apply_all(&mut self, games: Vec<Game>, notify: crate::disk::explorer::Notify) {
        self.start(games, notify);
    }
    fn start(&mut self, games: Vec<Game>, notify: crate::disk::explorer::Notify) {
        if self.busy() {
            return;
        }
        self.feedback = None;
        let preset = self.preset;
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        std::thread::spawn(move || {
            let results: Vec<_> = games.iter().map(|g| g.commit(preset, false)).collect();
            let _ = tx.send(Reply {
                games: scan(),
                outcome: outcome(&results),
            });
            if let Some(wake) = notify {
                wake();
            }
        });
    }
    pub fn poll(&mut self) -> bool {
        let Some(job) = &self.job else { return false };
        match job.try_recv() {
            Ok(reply) => {
                self.games = reply.games;
                // Una lectura sin cambios conserva el aviso anterior.
                self.feedback = reply.outcome.or(self.feedback.take());
            }
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                self.feedback = Some((
                    false,
                    "No se pudieron leer los perfiles. Pulsa Actualizar.".into(),
                ));
            }
        }
        self.job = None;
        true
    }
}

/// Resume cuántos perfiles se guardaron y por qué falló el primero que falló.
fn outcome(results: &[Result<(), &'static str>]) -> Option<(bool, String)> {
    let done = results.iter().filter(|r| r.is_ok()).count();
    let problem = results.iter().find_map(|r| r.err());
    Some(match (results.len(), problem) {
        (0, _) => return None,
        (_, Some(problem)) if done == 0 => (false, problem.into()),
        (all, Some(_)) => (
            false,
            format!("{done} de {all} juegos con su perfil guardado"),
        ),
        (1, None) => (true, "Perfil guardado. Abre el juego para probarlo.".into()),
        (all, None) => (true, format!("{all} juegos con su perfil guardado")),
    })
}
