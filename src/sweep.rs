//! «Optimizar todo»: reúne en una sola revisión lo que cada página sabe mejorar
//! sin quitar ninguna protección. Aquí solo se decide qué entra y se anota cómo
//! terminó; los cambios los hacen `optimize`, `turbo` y `games`, que guardan
//! antes el valor original y saben deshacerlo.
use crate::{
    batch::{Batch, Part},
    games::Game,
    lag::{Item, Lag},
    optimize::{self, OptionState, QUICK},
    turbo::{
        self, Turbo,
        catalog::{Risk, Tweak},
    },
};

/// Bloques que se pueden incluir o dejar fuera.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Windows,
    Turbo,
    Lag,
    Auto,
    Games,
}
impl Group {
    pub fn title(self) -> &'static str {
        match self {
            Self::Windows => "Windows para jugar",
            Self::Turbo => "Gráfica y procesador",
            Self::Lag => "Menos latencia",
            Self::Auto => "Perfil FPS automático",
            Self::Games => "Gráficos de tus juegos",
        }
    }
    /// Qué cambia y qué se nota a cambio.
    pub fn detail(self) -> &'static str {
        match self {
            Self::Windows => "Modo de juego, plan de energía, menús sin espera y sin anuncios.",
            Self::Turbo => "Sin bajones de velocidad ni fotogramas en cola. No quita protecciones.",
            Self::Lag => {
                "Mouse sin aceleración y ventanas sin animación. Se nota en el escritorio."
            }
            Self::Auto => "Al abrir un juego le da prioridad. Lo deshace al cerrarlo.",
            Self::Games => "Más FPS con menos detalle. Cambia la imagen de los juegos.",
        }
    }
    /// Quién hace el trabajo de este bloque.
    fn parts(self) -> &'static [Part] {
        match self {
            Self::Windows => &[Part::Windows],
            Self::Turbo => &[Part::Driver],
            Self::Lag => &[Part::Windows, Part::Driver],
            Self::Games => &[Part::Games],
            Self::Auto => &[],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub group: Group,
    pub count: usize,
    pub on: bool,
}

/// Cómo va un bloque después de confirmar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome<'a> {
    /// El usuario lo dejó fuera.
    Skipped,
    Waiting,
    Done,
    Failed(&'a str),
}

/// Lo que se sabe del equipo al pulsar «Optimizar todo».
pub struct Sources<'a> {
    pub quick: Vec<OptionState>,
    pub lag: &'a Lag,
    pub turbo: &'a Turbo,
    /// Juegos con margen que la app aún no ha cambiado.
    pub games: Vec<Game>,
    /// El Perfil FPS automático ya está activado.
    pub auto: bool,
}

pub struct Sweep {
    pub choices: Vec<Choice>,
    /// Cada ajuste pertenece a un solo bloque aunque lo compartan dos páginas.
    windows: Vec<OptionState>,
    desktop: Vec<OptionState>,
    safe: Vec<&'static Tweak>,
    screen: Vec<&'static Tweak>,
    games: Vec<Game>,
    run: Option<Batch>,
}
impl Sweep {
    /// `None` si no queda nada por mejorar.
    pub fn new(sources: Sources) -> Option<Self> {
        let ready = |option: &OptionState| option.enabled && !option.undo;
        let windows: Vec<_> = sources.quick.into_iter().filter(ready).collect();
        let safe: Vec<_> = sources
            .turbo
            .of(Risk::Safe)
            .filter(|row| row.action() == Some(false))
            .map(|row| row.tweak)
            .collect();
        let (mut desktop, mut screen) = (vec![], vec![]);
        for item in sources.lag.items(&sources.turbo.rows) {
            // Se respeta lo que el usuario dejó fuera en Latencia.
            if !sources.lag.included(&item) {
                continue;
            }
            match item {
                Item::Windows(option) if !QUICK.contains(&option.setting) => {
                    desktop.push(option.clone());
                }
                Item::Driver(row) if row.tweak.risk != Risk::Safe => screen.push(row.tweak),
                _ => {}
            }
        }
        let choices: Vec<_> = [
            (Group::Windows, windows.len(), true),
            (Group::Turbo, safe.len(), true),
            (Group::Lag, desktop.len() + screen.len(), true),
            (Group::Auto, usize::from(!sources.auto), true),
            // Cambia la imagen, así que lo decide el usuario.
            (Group::Games, sources.games.len(), false),
        ]
        .into_iter()
        .filter(|(_, count, _)| *count > 0)
        .map(|(group, count, on)| Choice { group, count, on })
        .collect();
        (!choices.is_empty()).then_some(Self {
            choices,
            windows,
            desktop,
            safe,
            screen,
            games: sources.games,
            run: None,
        })
    }
    pub fn toggle(&mut self, group: Group) {
        if self.run.is_some() {
            return;
        }
        for choice in self.choices.iter_mut().filter(|c| c.group == group) {
            choice.on = !choice.on;
        }
    }
    fn on(&self, group: Group) -> bool {
        self.choices.iter().any(|c| c.group == group && c.on)
    }
    /// Cambios que se van a hacer, o que se hicieron.
    pub fn count(&self) -> usize {
        let chosen = self.choices.iter().filter(|c| c.on);
        chosen.map(|c| c.count).sum()
    }

    pub fn windows(&self) -> Option<optimize::Plan> {
        let quick = self.windows.iter().filter(|_| self.on(Group::Windows));
        let desktop = self.desktop.iter().filter(|_| self.on(Group::Lag));
        optimize::Plan::of(quick.chain(desktop), false)
    }
    pub fn driver(&self) -> Option<turbo::Plan> {
        let safe = self.safe.iter().filter(|_| self.on(Group::Turbo));
        let screen = self.screen.iter().filter(|_| self.on(Group::Lag));
        let tweaks: Vec<_> = safe.chain(screen).copied().collect();
        (!tweaks.is_empty()).then_some(turbo::Plan {
            tweaks,
            undo: false,
        })
    }
    pub fn games(&self) -> Vec<Game> {
        if self.on(Group::Games) {
            self.games.clone()
        } else {
            vec![]
        }
    }
    pub fn auto(&self) -> bool {
        self.on(Group::Auto)
    }
    /// Algún cambio espera a que se reinicie el equipo.
    pub fn restart(&self) -> bool {
        self.driver().is_some_and(|plan| plan.restart())
    }

    /// Empieza el cambio confirmado.
    pub fn start(&mut self) {
        self.run = Some(Batch::new(&[
            (Part::Windows, self.windows().is_some()),
            (Part::Driver, self.driver().is_some()),
            (Part::Games, !self.games().is_empty()),
        ]));
    }
    pub fn started(&self) -> bool {
        self.run.is_some()
    }
    pub fn finished(&self) -> bool {
        self.run.as_ref().is_some_and(Batch::finished)
    }
    pub fn answer(&mut self, part: Part, result: &(bool, String)) -> bool {
        let run = self.run.as_mut();
        run.is_some_and(|run| run.answer(part, result))
    }
    /// Algo no se pudo cambiar.
    pub fn failed(&self) -> bool {
        self.run
            .as_ref()
            .is_some_and(|run| run.problems().is_some())
    }
    pub fn outcome(&self, choice: Choice) -> Outcome<'_> {
        let Some(run) = self.run.as_ref().filter(|_| choice.on) else {
            return Outcome::Skipped;
        };
        // De un bloque repartido solo cuenta la parte que tenía algo que hacer.
        let parts = choice.group.parts().iter().filter(|part| {
            choice.group != Group::Lag
                || match part {
                    Part::Windows => !self.desktop.is_empty(),
                    _ => !self.screen.is_empty(),
                }
        });
        let mut state = Outcome::Done;
        for part in parts {
            if let Some(problem) = run.problem(*part) {
                return Outcome::Failed(problem);
            }
            if run.waits(*part) {
                state = Outcome::Waiting;
            }
        }
        state
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        games::tests::sample as games,
        optimize::{LAG, tests::sample},
    };

    /// Un equipo con todo por hacer.
    pub(crate) fn full() -> Sweep {
        Sweep::new(Sources {
            quick: sample(&QUICK),
            lag: &Lag::sample(),
            turbo: &Turbo::sample(),
            games: games(),
            auto: false,
        })
        .unwrap()
    }
    fn good() -> (bool, String) {
        (true, "Cambios guardados".into())
    }

    /// Lo que comparten dos páginas se cambia una sola vez.
    #[test]
    fn every_change_is_counted_once() {
        let mut sweep = full();
        let windows = sweep.windows().unwrap();
        let mut settings: Vec<_> = windows.entries.iter().map(|e| e.setting).collect();
        let all = settings.len();
        settings.dedup();
        assert_eq!(settings.len(), all);
        let shared = LAG.iter().filter(|s| QUICK.contains(s)).count();
        assert_eq!(all, QUICK.len() + LAG.len() - shared);
        let driver = sweep.driver().unwrap();
        assert!(!driver.consent(), "Nunca quita una protección");
        // Los juegos cambian de aspecto: solo entran si se eligen.
        assert!(sweep.games().is_empty());
        assert_eq!(sweep.count(), all + driver.tweaks.len() + 1);
        sweep.toggle(Group::Games);
        assert_eq!(sweep.games().len(), games().len());
        sweep.toggle(Group::Lag);
        assert_eq!(sweep.windows().unwrap().entries.len(), QUICK.len());
    }

    #[test]
    fn a_finished_pc_has_nothing_to_review() {
        let nothing = Sweep::new(Sources {
            quick: vec![],
            lag: &Lag::default(),
            turbo: &Turbo::default(),
            games: vec![],
            auto: true,
        });
        assert!(nothing.is_none());
    }

    #[test]
    fn each_block_tells_how_it_went() {
        let mut sweep = full();
        let choice = |sweep: &Sweep, group| {
            let mut list = sweep.choices.iter();
            *list.find(|c| c.group == group).unwrap()
        };
        sweep.start();
        // Una vez en marcha ya no se puede cambiar lo elegido.
        sweep.toggle(Group::Windows);
        assert!(choice(&sweep, Group::Windows).on && !sweep.finished());
        assert_eq!(sweep.outcome(choice(&sweep, Group::Auto)), Outcome::Done);
        assert_eq!(
            sweep.outcome(choice(&sweep, Group::Games)),
            Outcome::Skipped
        );
        assert!(!sweep.answer(Part::Windows, &good()));
        assert_eq!(sweep.outcome(choice(&sweep, Group::Windows)), Outcome::Done);
        assert_eq!(sweep.outcome(choice(&sweep, Group::Lag)), Outcome::Waiting);
        // La respuesta que falta cierra el cambio, aunque sea un fallo.
        assert!(sweep.answer(Part::Driver, &(false, "Cancelado".into())));
        assert!(sweep.finished() && sweep.failed());
        let failed = Outcome::Failed("Cancelado");
        assert_eq!(sweep.outcome(choice(&sweep, Group::Turbo)), failed);
        assert!(!sweep.answer(Part::Games, &good()));
    }
}
