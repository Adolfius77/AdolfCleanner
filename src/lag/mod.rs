//! Latencia de todo el equipo. Reúne en una sola revisión lo que retrasa la
//! respuesta en Windows, en la gráfica y en los juegos. Aquí solo se decide: los
//! cambios los hacen `optimize`, `turbo` y `games`, que guardan antes el valor
//! original y saben deshacerlo. Nunca se propone activar V-Sync.
pub mod mouse;
pub mod net;

use crate::{
    batch::{Batch, Part},
    disk::explorer::Notify,
    games::{self, Game},
    optimize::{self, LAG, OptionState, Setting},
    turbo::{self, Row, State as Stage},
};
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};

/// Un ajuste de Turbo contado desde el punto de vista del retraso.
struct Driver {
    code: &'static str,
    /// Valor que tendrá.
    goal: &'static str,
    detail: &'static str,
}
const DRIVER: [Driver; 3] = [
    Driver {
        code: "nv-queue",
        goal: "Ultra",
        detail: "Cada fotograma se prepara justo a tiempo, sin esperar en cola.",
    },
    Driver {
        code: "nv-vsync",
        goal: "Desactivada",
        detail: "La imagen sale en cuanto está lista, sin esperar a la pantalla.",
    },
    Driver {
        code: "nv-power",
        goal: "Máximo rendimiento",
        detail: "La gráfica no baja su velocidad entre un fotograma y otro.",
    },
];
impl Driver {
    fn of(row: &Row) -> Option<&'static Self> {
        DRIVER.iter().find(|driver| driver.code == row.tweak.code)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    /// Ajustes de Windows y del controlador, con un solo botón.
    #[default]
    System,
    Mouse,
    Games,
    /// El retraso de las partidas en línea.
    Net,
}
impl Tab {
    pub const ALL: [Self; 4] = [Self::System, Self::Mouse, Self::Games, Self::Net];
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Windows y gráfica",
            Self::Mouse => "Mouse y pantalla",
            Self::Games => "Juegos",
            Self::Net => "Conexión",
        }
    }
}

/// Identifica un ajuste de la lista y dice quién sabe cambiarlo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Windows(Setting),
    Driver(&'static str),
}

/// Un ajuste tal como está en este equipo.
#[derive(Clone, Copy, Debug)]
pub enum Item<'a> {
    Windows(&'a OptionState),
    Driver(Row),
}
impl Item<'_> {
    pub fn key(&self) -> Key {
        match self {
            Self::Windows(option) => Key::Windows(option.setting),
            Self::Driver(row) => Key::Driver(row.tweak.code),
        }
    }
    pub fn title(&self) -> &'static str {
        match self {
            Self::Windows(option) => option.title(),
            Self::Driver(row) => row.tweak.title,
        }
    }
    pub fn detail(&self) -> &'static str {
        match self {
            Self::Windows(option) => option.description(),
            Self::Driver(row) => Driver::of(row).map_or(row.tweak.detail, |driver| driver.detail),
        }
    }
    /// Cómo está ahora y, si se puede mejorar, cómo quedará.
    pub fn note(&self) -> String {
        match self {
            Self::Windows(option) if self.stage() == Stage::Ready => {
                format!("{} → {}", option.status, option.destination)
            }
            Self::Windows(option) => option.status.clone(),
            Self::Driver(row) => Driver::of(row).map_or("", |driver| driver.goal).into(),
        }
    }
    pub fn stage(&self) -> Stage {
        match self {
            Self::Driver(row) => row.state,
            Self::Windows(option) => match (option.enabled, option.undo) {
                (true, false) => Stage::Ready,
                (true, true) => Stage::Applied,
                (false, _) if option.ready => Stage::Already,
                (false, _) => Stage::Missing,
            },
        }
    }
}

/// Lo que hay que activar a mano con otra gráfica: su programa ofrece algo
/// parecido, pero no deja que otra app lo cambie.
#[derive(Debug, PartialEq)]
pub struct Tip {
    vendor: u32,
    pub title: &'static str,
    pub detail: &'static str,
}
const TIPS: [Tip; 2] = [
    Tip {
        vendor: 0x1002,
        title: "Radeon Anti-Lag",
        detail: "Actívalo en AMD Software, en los gráficos globales. Hace lo mismo con tu gráfica.",
    },
    Tip {
        vendor: 0x8086,
        title: "Modo de baja latencia de Intel",
        detail: "Actívalo en Intel Graphics Software, en Gráficos. Sirve en DirectX 9 y 11.",
    },
];
/// Consejo para el fabricante de la gráfica principal, si no es NVIDIA.
pub fn tip(vendor: u32) -> Option<&'static Tip> {
    TIPS.iter().find(|tip| tip.vendor == vendor)
}

/// El controlador de NVIDIA responde: sus ajustes y Reflex sirven en este equipo.
pub fn nvidia(rows: &[Row]) -> bool {
    rows.iter()
        .any(|row| row.tweak.code == DRIVER[0].code && row.state != Stage::Missing)
}

/// Cuántos ajustes están ya en su sitio y cuántos admite el equipo.
pub fn score(items: &[Item]) -> (usize, usize) {
    let count = |stage| items.iter().filter(|item| item.stage() == stage).count();
    let done = count(Stage::Applied) + count(Stage::Already);
    (done, done + count(Stage::Ready))
}

/// Cambios que se hacen con una sola confirmación.
#[derive(Clone, Debug)]
pub struct Plan {
    pub undo: bool,
    pub windows: Option<optimize::Plan>,
    pub driver: Option<turbo::Plan>,
}
impl Plan {
    pub fn in_windows(&self) -> Vec<&'static str> {
        let entries = self.windows.iter().flat_map(|plan| &plan.entries);
        entries.map(OptionState::title).collect()
    }
    pub fn in_driver(&self) -> Vec<&'static str> {
        let tweaks = self.driver.iter().flat_map(|plan| &plan.tweaks);
        tweaks.map(|tweak| tweak.title).collect()
    }
    pub fn count(&self) -> usize {
        self.in_windows().len() + self.in_driver().len()
    }
    pub fn has(&self, key: Key) -> bool {
        match key {
            Key::Windows(setting) => {
                let mut entries = self.windows.iter().flat_map(|plan| &plan.entries);
                entries.any(|option| option.setting == setting)
            }
            Key::Driver(code) => {
                let mut tweaks = self.driver.iter().flat_map(|plan| &plan.tweaks);
                tweaks.any(|tweak| tweak.code == code)
            }
        }
    }
    /// Lo que se nota a cambio, según lo que se haya elegido.
    pub fn costs(&self) -> Vec<&'static str> {
        let motion = [
            Setting::Windows,
            Setting::Menus,
            Setting::Fades,
            Setting::Taskbar,
        ];
        [
            (
                motion.into_iter().any(|s| self.has(Key::Windows(s))),
                "Las ventanas y los menús cambian sin animación.",
            ),
            (
                self.has(Key::Windows(Setting::Controls)),
                "El puntero va sin aceleración. Al principio puede sentirse distinto.",
            ),
            (
                self.has(Key::Windows(Setting::Power)) || self.has(Key::Driver("nv-power")),
                "El equipo gasta algo más de electricidad y calienta más.",
            ),
            (
                self.has(Key::Driver("nv-vsync")),
                "Sin V-Sync la imagen puede verse cortada al girar la cámara.",
            ),
        ]
        .into_iter()
        .filter_map(|(applies, text)| applies.then_some(text))
        .collect()
    }
}

struct Running {
    undo: bool,
    changes: usize,
    batch: Batch,
}
impl Running {
    fn summary(self) -> (bool, String) {
        if let Some(problems) = self.batch.problems() {
            return (false, problems);
        }
        let verb = if self.undo {
            "Valores restaurados"
        } else {
            "Latencia reducida"
        };
        let what = match self.changes {
            1 => "1 ajuste".into(),
            n => format!("{n} ajustes"),
        };
        (true, format!("{verb} · {what}"))
    }
}

struct Reading {
    options: Vec<OptionState>,
    games: Vec<Game>,
}

/// Datos de la página. Las filas de la gráfica las guarda Turbo.
#[derive(Default)]
pub struct Lag {
    pub tab: Tab,
    pub options: Vec<OptionState>,
    pub games: Vec<Game>,
    pub feedback: Option<(bool, String)>,
    pub mouse: mouse::Test,
    pub net: net::Test,
    /// Ajustes que el usuario prefiere dejar como están.
    skipped: Vec<Key>,
    running: Option<Running>,
    job: Option<Receiver<Reading>>,
}
impl Lag {
    pub fn loaded(&self) -> bool {
        !self.options.is_empty()
    }
    /// Hay un cambio confirmado que aún no ha terminado.
    pub fn applying(&self) -> bool {
        self.running.is_some()
    }
    pub fn busy(&self) -> bool {
        self.applying() || self.job.is_some()
    }
    /// Ajustes de la lista, primero los que se pueden mejorar. Sin una gráfica
    /// NVIDIA los suyos no aparecen.
    pub fn items(&self, rows: &[Row]) -> Vec<Item<'_>> {
        let driver = DRIVER
            .iter()
            .filter_map(|driver| rows.iter().find(|row| row.tweak.code == driver.code))
            .filter(|row| row.state != Stage::Missing)
            .map(|row| Item::Driver(*row));
        let mut items: Vec<_> = driver
            .chain(self.options.iter().map(Item::Windows))
            .collect();
        items.sort_by_key(|item| match item.stage() {
            Stage::Ready => 0,
            Stage::Applied => 1,
            Stage::Already => 2,
            Stage::Missing => 3,
        });
        items
    }
    /// El botón principal va a cambiar este ajuste.
    pub fn included(&self, item: &Item) -> bool {
        item.stage() == Stage::Ready && !self.skipped.contains(&item.key())
    }
    pub fn toggle(&mut self, key: Key) {
        if self.skipped.contains(&key) {
            self.skipped.retain(|k| *k != key);
        } else {
            self.skipped.push(key);
        }
        self.feedback = None;
    }
    /// Todo lo elegido, todo lo que se puede deshacer, o un solo ajuste.
    pub fn plan(&self, rows: &[Row], undo: bool, only: Option<Key>) -> Option<Plan> {
        let items = self.items(rows);
        let chosen: Vec<_> = items
            .iter()
            .filter(|item| only.is_none_or(|key| item.key() == key))
            .filter(|item| {
                if undo {
                    item.stage() == Stage::Applied
                } else {
                    self.included(item)
                }
            })
            .collect();
        let options = chosen.iter().filter_map(|item| match item {
            Item::Windows(option) => Some(*option),
            Item::Driver(_) => None,
        });
        let tweaks: Vec<_> = chosen
            .iter()
            .filter_map(|item| match item {
                Item::Driver(row) => Some(row.tweak),
                Item::Windows(_) => None,
            })
            .collect();
        let windows = optimize::Plan::of(options, undo);
        let driver = (!tweaks.is_empty()).then_some(turbo::Plan { tweaks, undo });
        (windows.is_some() || driver.is_some()).then_some(Plan {
            undo,
            windows,
            driver,
        })
    }
    /// Empieza un cambio confirmado: espera una respuesta de cada parte.
    pub fn begin(&mut self, plan: &Plan) {
        self.feedback = None;
        self.running = Some(Running {
            undo: plan.undo,
            changes: plan.count(),
            batch: Batch::new(&[
                (Part::Windows, plan.windows.is_some()),
                (Part::Driver, plan.driver.is_some()),
            ]),
        });
    }
    /// Anota cómo terminó una parte. Con la última se resume el cambio entero.
    pub fn answer(&mut self, part: Part, result: &(bool, String)) {
        let run = self.running.as_mut();
        if run.is_some_and(|run| run.batch.answer(part, result)) {
            self.feedback = self.running.take().map(Running::summary);
        }
    }
    /// Vuelve a leer Windows y los juegos en otro hilo. Una lectura anterior que
    /// no haya terminado ya no interesa.
    pub fn refresh(&mut self, notify: Notify) {
        // Las pruebas trabajan con datos de ejemplo y nunca leen el equipo.
        if cfg!(test) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(Reading {
                options: optimize::inspect(&LAG),
                games: games::latency(),
            });
            if let Some(wake) = notify {
                wake();
            }
        });
    }
    pub fn poll(&mut self) -> bool {
        let changed = self.mouse.poll() | self.net.poll();
        let Some(job) = &self.job else {
            return changed;
        };
        match job.try_recv() {
            Ok(reading) => {
                self.options = reading.options;
                self.games = reading.games;
            }
            Err(TryRecvError::Empty) => return changed,
            Err(TryRecvError::Disconnected) => {
                self.feedback =
                    Some((false, "No se pudo leer la configuración de Windows.".into()));
            }
        }
        self.job = None;
        true
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        games::tests::latency_sample,
        optimize::tests::{applied, sample},
        turbo::Turbo,
    };

    impl Lag {
        /// Un Windows recién instalado con una gráfica NVIDIA.
        pub(crate) fn sample() -> Self {
            Self {
                options: sample(&LAG),
                games: latency_sample(),
                ..Default::default()
            }
        }
        /// El mismo equipo después de pulsar el botón.
        pub(crate) fn applied() -> Self {
            Self {
                options: applied(&LAG),
                ..Self::sample()
            }
        }
    }
    /// Filas de la gráfica en un estado concreto.
    pub(crate) fn rows(state: Stage) -> Vec<Row> {
        let mut rows = Turbo::sample().rows;
        rows.iter_mut().for_each(|row| row.state = state);
        rows
    }

    #[test]
    fn one_button_covers_windows_and_the_card() {
        let lag = Lag::sample();
        let rows = rows(Stage::Ready);
        assert_eq!(score(&lag.items(&rows)), (0, LAG.len() + DRIVER.len()));
        let plan = lag.plan(&rows, false, None).unwrap();
        assert_eq!(plan.in_windows().len(), LAG.len());
        assert_eq!(plan.in_driver().len(), DRIVER.len());
        assert_eq!(plan.costs().len(), 4);
        // Con todo por hacer no hay nada que deshacer.
        assert!(lag.plan(&rows, true, None).is_none());
    }

    #[test]
    fn left_out_items_stay_out() {
        let mut lag = Lag::sample();
        let rows = rows(Stage::Ready);
        lag.toggle(Key::Driver("nv-vsync"));
        lag.toggle(Key::Windows(Setting::Controls));
        let plan = lag.plan(&rows, false, None).unwrap();
        assert_eq!(plan.count(), LAG.len() + DRIVER.len() - 2);
        assert!(!plan.costs().iter().any(|cost| cost.contains("V-Sync")));
        assert!(!plan.costs().iter().any(|cost| cost.contains("puntero")));
        lag.toggle(Key::Driver("nv-vsync"));
        assert!(lag.plan(&rows, false, None).unwrap().in_driver().len() == 3);
        lag.skipped = lag.items(&rows).iter().map(Item::key).collect();
        assert!(lag.plan(&rows, false, None).is_none());
    }

    #[test]
    fn undo_reaches_only_what_the_app_changed() {
        let lag = Lag::applied();
        let already = rows(Stage::Already);
        let items = lag.items(&already);
        let changed = items
            .iter()
            .filter(|item| item.stage() == Stage::Applied)
            .count();
        assert!(changed > 0 && lag.plan(&already, false, None).is_none());
        let plan = lag.plan(&already, true, None).unwrap();
        assert_eq!((plan.count(), plan.driver.is_none()), (changed, true));
        // Un solo ajuste, de Windows o de la gráfica.
        let one = Some(Key::Windows(Setting::Keyboard));
        assert_eq!(lag.plan(&already, true, one).unwrap().count(), 1);
        let card = Some(Key::Driver("nv-queue"));
        assert!(lag.plan(&already, true, card).is_none());
        let plan = lag.plan(&rows(Stage::Applied), true, card).unwrap();
        assert!(plan.windows.is_none() && plan.in_driver().len() == 1);
    }

    /// En un equipo con AMD o Intel no se habla de NVIDIA.
    #[test]
    fn other_cards_only_get_the_windows_part() {
        let lag = Lag::sample();
        let missing = rows(Stage::Missing);
        assert!(!nvidia(&missing) && nvidia(&rows(Stage::Already)));
        for rows in [missing.as_slice(), &[]] {
            assert_eq!(score(&lag.items(rows)), (0, LAG.len()));
            assert!(lag.plan(rows, false, None).unwrap().driver.is_none());
        }
    }

    #[test]
    fn both_answers_make_one_message() {
        let mut lag = Lag::sample();
        let ready = rows(Stage::Ready);
        let plan = lag.plan(&ready, false, None).unwrap();
        let good = (true, "Cambios guardados".to_string());
        lag.begin(&plan);
        lag.answer(Part::Windows, &good);
        assert!(lag.applying() && lag.feedback.is_none());
        lag.answer(Part::Windows, &good);
        assert!(lag.applying());
        lag.answer(Part::Driver, &good);
        assert_eq!(
            lag.feedback,
            Some((true, "Latencia reducida · 13 ajustes".into()))
        );
        // Si una parte falla se dice cuál, aunque la otra haya ido bien.
        lag.begin(&plan);
        lag.answer(Part::Driver, &(false, "Cancelado".into()));
        lag.answer(Part::Windows, &good);
        assert_eq!(lag.feedback, Some((false, "Gráfica · Cancelado".into())));
        assert!(!lag.applying());
        // Un cambio hecho en otra página no se anuncia aquí.
        lag.feedback = None;
        lag.answer(Part::Windows, &good);
        assert!(lag.feedback.is_none());
    }

    /// La app no debe activar V-Sync por ningún camino.
    #[test]
    fn vsync_is_never_turned_on() {
        use crate::turbo::catalog::{Slot, TWEAKS};
        const FORCED_OFF: Option<u32> = Some(0x0841_6747);
        let writes = TWEAKS.iter().flat_map(|tweak| tweak.writes);
        for (slot, value) in writes {
            if matches!(slot, Slot::Nvidia(_, 0x00a8_79cf)) {
                assert_eq!(*value, FORCED_OFF);
            }
        }
        for game in latency_sample() {
            for nvidia in [true, false] {
                let preset = games::Preset::latency(nvidia);
                for change in game.changes(preset) {
                    if change.label() == "V-Sync" && !game.saved() {
                        assert_eq!(change.display(&change.to), "Desactivada");
                    }
                }
            }
        }
    }

    /// `cargo test -- --ignored lag_of_this_pc --nocapture`. Solo lee.
    #[test]
    #[ignore = "Diagnóstico de solo lectura de este equipo"]
    fn lag_of_this_pc() {
        let start = std::time::Instant::now();
        let options = optimize::inspect(&LAG);
        println!("Leído en {:?}", start.elapsed());
        for option in &options {
            let item = Item::Windows(option);
            println!(
                "{:?} · {} · {} → {}",
                item.stage(),
                item.title(),
                option.status,
                option.destination
            );
        }
    }
}
