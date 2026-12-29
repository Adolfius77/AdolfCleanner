//! Comando local --fps. No carga archivos ni ejecuta comandos de terceros.
//! La misma propuesta revisada en pantalla se valida de nuevo al aplicarla.
mod display;
pub(crate) mod memory;
pub mod recap;
use crate::{
    monitor::size,
    optimize::{
        OptionState,
        session::{self, Settings},
    },
    process::{App, Change, Id, Mode, lane},
};
pub use display::{Screen, Trial};
use std::time::Instant;

/// Apps de voz, transmisión y lanzadores: suelen hacer falta durante la
/// partida, así que la sugerencia automática no las toca.
const KEEP: [&str; 12] = [
    "discord.exe",
    "obs64.exe",
    "obs32.exe",
    "streamlabs obs.exe",
    "ts3client_win64.exe",
    "teamspeak.exe",
    "mumble.exe",
    "steam.exe",
    "epicgameslauncher.exe",
    "riotclientservices.exe",
    "battle.net.exe",
    "eadesktop.exe",
];
const HEAVY_RAM: u64 = 150 << 20;
const BUSY_CPU: f32 = 1.0;
const MAX_SUGGESTED: usize = 10;

#[derive(Default)]
pub struct Profile {
    pub cards: Vec<OptionState>,
    pub screen: Option<Screen>,
    pub lower: bool,
    pub game: Option<Id>,
    pub background: Vec<Id>,
    pub picker: bool,
    pub active: Option<Session>,
    pub note: Option<(bool, String)>,
}

/// Juego más probable y apps pesadas que pueden ir en segundo plano.
/// El juego más pesado abierto, aunque Windows ya le haya dado prioridad.
fn top_game(apps: &[App]) -> Option<&App> {
    apps.iter().filter(|a| a.game).max_by_key(|a| a.ram)
}
pub fn suggest(apps: &[App]) -> (Option<Id>, Vec<Id>) {
    let top = top_game(apps);
    // Si el juego ya tiene otra prioridad no se toca, pero tampoco se elige
    // en su lugar un proceso secundario de la misma carpeta.
    let game = top.filter(|a| a.normal()).map(|a| a.id);
    let mut heavy: Vec<&App> = apps
        .iter()
        .filter(|a| {
            a.normal()
                && Some(a.id) != top.map(|t| t.id)
                && !a.game
                && !KEEP.contains(&a.name.to_lowercase().as_str())
                && (a.ram >= HEAVY_RAM || a.cpu.is_some_and(|c| c >= BUSY_CPU))
        })
        .collect();
    heavy.sort_by_key(|a| std::cmp::Reverse(a.ram));
    (
        game,
        heavy.iter().take(MAX_SUGGESTED).map(|a| a.id).collect(),
    )
}

#[derive(Clone)]
pub struct Request {
    pub cards: Vec<OptionState>,
    pub game: Option<App>,
    pub background: Vec<App>,
    pub screen: Option<Screen>,
}
impl Request {
    pub fn summary(&self) -> String {
        let mut lines: Vec<String> = vec![];
        if let Some(game) = &self.game {
            lines.push(format!("Prioridad para {}", game.display_name()));
        }
        if !self.background.is_empty() {
            let mut names: Vec<String> = self
                .background
                .iter()
                .take(3)
                .map(App::display_name)
                .collect();
            if self.background.len() > 3 {
                names.push(format!("{} más", self.background.len() - 3));
            }
            let list = match names.split_last() {
                Some((last, rest)) if !rest.is_empty() => {
                    format!("{} y {last}", rest.join(", "))
                }
                _ => names.concat(),
            };
            lines.push(format!("Segundo plano y liberar RAM · {list}"));
        }
        for c in &self.cards {
            lines.push(format!("{} · {}", c.setting.title(), c.destination));
        }
        if let Some(s) = &self.screen
            && let Some(t) = s.offer
        {
            lines.push(format!("Pantalla · {} → {}", s.mode.label(), t.label()));
        }
        lines.join("\n")
    }
    pub fn empty(&self) -> bool {
        self.game.is_none()
            && self.background.is_empty()
            && self.screen.is_none()
            && self.cards.is_empty()
    }
}

/// Qué ganó el juego con las apps en segundo plano en su propio carril.
fn lane_notes(changes: &[Change]) -> Vec<String> {
    let mut notes = vec![];
    let plan = lane::plan();
    if changes.iter().any(|c| c.lane.cores) {
        notes.push(format!(
            "Carril para el juego · {} de {} núcleos reservados",
            plan.reserved, plan.cores
        ));
    }
    if changes.iter().any(|c| c.lane.gpu) {
        notes.push("Gráfica · El juego va antes que las apps en segundo plano".into());
    }
    notes
}

pub struct Session {
    settings: Settings,
    changes: Vec<Change>,
    display: Option<Trial>,
    pub since: Instant,
    pub notes: Vec<String>,
    pub stopping: bool,
    /// RAM que dejaron de ocupar las apps en segundo plano al empezar.
    pub freed: u64,
}
impl Session {
    fn begin(request: Request) -> Result<Self, &'static str> {
        if request.empty() {
            return Err("Elige al menos un cambio para empezar.");
        }
        let mut changes = Vec::new();
        let mut notes = vec![];
        // Valida todas las aplicaciones antes de modificar las opciones globales.
        // Si una falla, Drop revierte las que ya se habían ajustado.
        for (app, mode) in request
            .game
            .iter()
            .map(|a| (a, Mode::Game))
            .chain(request.background.iter().map(|a| (a, Mode::Background)))
        {
            let change = Change::for_session(app, mode)?;
            let mut result = match (mode, change.has_policy()) {
                (Mode::Game, true) => "Prioridad preferente y alto rendimiento",
                (Mode::Game, false) => "Prioridad preferente",
                (Mode::Background, true) => "Segundo plano y ahorro de recursos",
                (Mode::Background, false) => "Segundo plano",
            }
            .to_string();
            if change.freed > 0 {
                result.push_str(&format!(" · {} de RAM liberada", size(change.freed)));
            }
            notes.push(format!("{} · {result}", app.display_name()));
            changes.push(change);
        }
        let freed: u64 = changes.iter().map(|c| c.freed).sum();
        if freed > 0 {
            let apps = changes.iter().filter(|c| c.freed > 0).count();
            let label = if apps == 1 { "app" } else { "apps" };
            notes.insert(
                0,
                format!("Memoria recuperada · {} de {apps} {label}", size(freed)),
            );
        }
        notes.extend(lane_notes(&changes));
        let (settings, details) = Settings::start(&request.cards)?;
        notes.extend(details);
        let mut run = Self {
            settings,
            changes,
            display: None,
            since: Instant::now(),
            notes,
            stopping: false,
            freed,
        };
        if let Some(screen) = request.screen {
            run.display = Trial::start(screen);
            if run.display.is_none() {
                run.notes
                    .push("No se pudo cambiar la resolución. Se conservó la original.".into());
            }
        }
        if run.changes.is_empty() && !run.settings.changed() && run.display.is_none() {
            return Err("No se pudo aplicar el perfil. Actualiza las opciones y revísalas.");
        }
        Ok(run)
    }
    pub fn game(&self) -> Option<&Change> {
        self.changes.iter().find(|c| c.mode == Mode::Game)
    }
    pub fn finished(&self) -> bool {
        !self.stopping
            && (self.game().is_some_and(|c| !c.active())
                || (self.changes.iter().all(|c| !c.active())
                    && !self.settings.changed()
                    && !self.has_display()))
    }
    pub fn trial(&self) -> Option<u64> {
        self.display.as_ref()?.remaining()
    }
    pub fn has_display(&self) -> bool {
        self.display.is_some()
    }
    pub fn keep_display(&mut self) {
        if let Some(t) = self.display.as_mut() {
            t.accept();
        }
    }
    pub fn reset_display(&mut self) -> bool {
        if let Some(t) = self.display.as_mut()
            && !t.restore()
        {
            return false;
        }
        self.display = None;
        true
    }
    fn restore(&mut self) -> bool {
        self.stopping = true;
        let screen_ok = self.reset_display();
        self.changes.retain_mut(|c| !c.restore());
        self.settings.restore() && self.changes.is_empty() && screen_ok
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}
impl Profile {
    pub fn refresh(&mut self) {
        if self.active.is_some() {
            return;
        }
        self.cards = session::inspect();
        self.screen = Screen::read();
        self.lower = false;
        self.note = None;
    }
    /// Sustituye la selección por la sugerencia automática. No aplica nada:
    /// el usuario la revisa antes de activar el perfil.
    pub fn auto(&mut self, apps: &[App]) -> (bool, String) {
        if self.active.is_some() {
            return (false, "El perfil ya está activo.".into());
        }
        let (game, background) = suggest(apps);
        self.game = game;
        let found = game.and_then(|id| apps.iter().find(|a| a.id == id));
        // Con un juego ya jugado se repite la selección que usaste entonces.
        let saved = found.and_then(memory::recall);
        self.background = match (&saved, found) {
            (Some(names), Some(app)) => memory::pick(names, apps, app.id),
            _ => background,
        };
        let count = self.background.len();
        let rest = match (count, saved.is_some()) {
            (0, true) => "Como la última vez, sin apps en segundo plano.".to_string(),
            (n, true) => format!("Tus apps de la última vez · {n}"),
            (0, false) => "No hay apps pesadas abiertas.".to_string(),
            (1, false) => "1 app irá en segundo plano.".to_string(),
            (n, false) => format!("{n} apps irán en segundo plano."),
        };
        match found {
            Some(app) => (
                true,
                format!("Juego detectado: {} · {rest}", app.display_name()),
            ),
            None if let Some(app) = top_game(apps) => (
                true,
                format!(
                    "{} ya tiene prioridad propia en Windows y se respeta · {rest}",
                    app.display_name()
                ),
            ),
            None => (
                false,
                format!("No encontramos un juego abierto. Ábrelo y pulsa Automático. {rest}"),
            ),
        }
    }
    pub fn pick(&mut self, id: Id, mode: Mode) {
        if self.active.is_some() {
            return;
        }
        if mode == Mode::Game {
            self.background.retain(|&i| i != id);
            self.game = if self.game == Some(id) {
                None
            } else {
                Some(id)
            };
        } else {
            if self.game == Some(id) {
                self.game = None;
            }
            if let Some(i) = self.background.iter().position(|&i| i == id) {
                self.background.remove(i);
            } else {
                self.background.push(id);
            }
        }
        self.note = None;
    }
    pub fn request(&self, apps: &[App]) -> Result<Request, &'static str> {
        let lookup = |id: Id| {
            apps.iter()
                .find(|a| a.id == id && a.normal())
                .cloned()
                .ok_or("Una app cambió o se cerró. Revisa la selección de aplicaciones.")
        };
        let request = Request {
            game: self.game.map(lookup).transpose()?,
            background: self
                .background
                .iter()
                .copied()
                .map(lookup)
                .collect::<Result<Vec<_>, _>>()?,
            cards: self
                .cards
                .iter()
                .filter(|c| c.selected && c.enabled && !c.undo)
                .cloned()
                .collect(),
            screen: if self.lower {
                self.screen.clone().filter(|s| s.offer.is_some())
            } else {
                None
            },
        };
        if request.empty() {
            return Err("Elige un juego, una app o un ajuste disponible.");
        }
        Ok(request)
    }
    pub fn start(&mut self, request: Request) -> Result<(), &'static str> {
        if self.active.is_some() {
            return Err("El perfil ya está activo.");
        }
        let memo = request
            .game
            .clone()
            .map(|game| (game, request.background.clone()));
        self.active = Some(Session::begin(request)?);
        if let Some((game, background)) = memo {
            memory::remember(&game, &background);
        }
        self.note = None;
        Ok(())
    }
    pub fn stop(&mut self) -> bool {
        if let Some(active) = self.active.as_mut()
            && !active.restore()
        {
            self.note = Some((
                false,
                "Windows no restauró todo. Vuelve a intentarlo.".into(),
            ));
            return false;
        }
        self.active = None;
        self.game = None;
        self.background.clear();
        self.picker = false;
        self.lower = false;
        self.cards.clear();
        true
    }
    /// La pantalla ya bajó a 1080p antes de abrir el juego: el perfil se queda
    /// con ella para devolverla al terminar.
    pub fn adopt_display(&mut self, screen: Option<Trial>) {
        if let (Some(run), Some(screen)) = (self.active.as_mut(), screen) {
            run.notes.push(format!("Pantalla · {}", screen.label()));
            run.display = Some(screen);
        }
    }
    pub fn trial(&self) -> Option<u64> {
        self.active.as_ref()?.trial()
    }
    pub fn display_choice(&mut self, keep: bool) {
        if let Some(active) = self.active.as_mut() {
            if keep && active.trial().is_some_and(|s| s > 0) {
                active.keep_display();
            } else if !active.reset_display() {
                self.note = Some((
                    false,
                    "Comprueba la resolución en Windows y vuelve a restaurar.".into(),
                ));
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launcher_is_not_taken_for_the_game() {
        let mb = 1 << 20;
        let mut game = App::sample(1, "League of Legends.exe", 1200 * mb, true);
        game.class = windows::Win32::System::Threading::HIGH_PRIORITY_CLASS.0;
        let client = App::sample(2, "LeagueClientUx.exe", 200 * mb, true);
        let apps = [game, client];
        let (picked, background) = suggest(&apps);
        assert_eq!(picked, None);
        assert!(background.is_empty());
        let (found, msg) = Profile::default().auto(&apps);
        assert!(found && msg.contains("League of Legends"), "{msg}");
        assert!(!crate::process::likely_game(
            r"C:\Riot Games\League of Legends\LeagueClientUx.exe"
        ));
        assert!(crate::process::likely_game(
            r"C:\Riot Games\League of Legends\Game\League of Legends.exe"
        ));
    }

    #[test]
    fn suggestion_picks_game_and_heavy_apps() {
        let mb = 1 << 20;
        let apps = [
            App::sample(1, "cs2.exe", 3000 * mb, true),
            App::sample(2, "chrome.exe", 900 * mb, false),
            App::sample(3, "Discord.exe", 400 * mb, false),
            App::sample(4, "notepad.exe", 20 * mb, false),
            App::sample(5, "Spotify.exe", 300 * mb, false),
            App::sample(6, "UnityCrashHandler64.exe", 5 * mb, true),
        ];
        let (game, background) = suggest(&apps);
        assert_eq!(game, Some(apps[0].id));
        // Ordenadas por memoria. Voz, apps ligeras y otros juegos quedan fuera.
        assert_eq!(background, vec![apps[1].id, apps[4].id]);

        let mut profile = Profile::default();
        let (found, msg) = profile.auto(&apps);
        assert!(found && msg.contains("Cs2") && msg.contains("2 apps"));
        assert!(profile.active.is_none());
        let request = profile.request(&apps).unwrap();
        assert!(request.summary().contains("Chrome y Spotify"));

        let (found, _) = profile.auto(&apps[1..5]);
        assert!(!found && profile.game.is_none() && profile.background.len() == 2);
    }
    #[test]
    fn nothing_changes_before_confirmation() {
        let mut profile = Profile::default();
        profile.refresh();
        assert!(!profile.lower && profile.game.is_none() && profile.background.is_empty());
        assert!(profile.active.is_none());
        let _ = profile.request(&[]);
        assert!(profile.active.is_none());
        for card in &mut profile.cards {
            card.selected = false;
        }
        assert!(profile.request(&[]).is_err());
    }
}
