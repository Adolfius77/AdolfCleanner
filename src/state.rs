//! Estado y transiciones de la aplicación. Los trabajos de disco devuelven
//! inventarios inmutables al hilo de interfaz a través de un canal.
use crate::{
    batch::Part,
    cleanup::{self, Action, Category, Item, Outcome, Report},
    disk::{self, Explorer, Filter, Safety, Tip, View},
    fps::{Profile, Request},
    i18n,
    journal::Journal,
    lag::Tab,
    monitor::{Monitor, size},
    optimize::{
        Optimizer, Plan, Section, Setting, Shortcut,
        advice::{self, Act, Facts},
        startup::{self, Entry, Status},
    },
    process::{self, App, Change, Id, Mode},
    programs::{self, Action as ProgramAction, Programs},
};
use std::{
    collections::BTreeSet,
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

use crate::preferences::{INTERVALS, Preferences};

mod boost;
mod lag;
mod language;
mod measure;
mod release;
mod sweep;
pub use language::Note as LanguageNote;

/// Cada cuánto se recalcula la nota de salud con Resumen abierto.
const HEALTH_EVERY: Duration = Duration::from_secs(120);
/// Tiempo máximo de espera tras «Jugar»: incluye colas y selección de campeón.
const WAIT_LIMIT: Duration = Duration::from_secs(2 * 3600);
/// Memoria mínima del proceso para tomarlo por el juego y no por un
/// arranque pequeño como VALORANT.exe. Los juegos ligeros la superan.
const PLAYABLE_RAM: u64 = 100 << 20;
/// La lista de apps es más costosa de leer que los contadores del sistema.
const APPS_EVERY: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
pub enum Page {
    #[default]
    Home,
    Optimize,
    /// Plan para ganar FPS y ajustes avanzados.
    Turbo,
    /// Menos retraso en todo el equipo.
    Lag,
    Library,
    Fps,
    Graphics,
    /// Medidor de FPS reales.
    Meter,
    Processes,
    Cleanup,
    Programs,
    History,
    Settings,
}
impl Page {
    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "Resumen",
            Self::Optimize => "Optimizar PC",
            Self::Turbo => "Turbo",
            Self::Lag => "Latencia",
            Self::Library => "Biblioteca",
            Self::Fps => "Perfil FPS",
            Self::Graphics => "Gráficos",
            Self::Meter => "Medidor",
            Self::Processes => "Aplicaciones",
            Self::Cleanup => "Limpieza",
            Self::Programs => "Desinstalar",
            Self::History => "Actividad",
            Self::Settings => "Ajustes",
        }
    }
    /// Páginas que forman la sección Juegos, en el orden de sus pestañas.
    pub const GAMES: [Page; 5] = [
        Page::Library,
        Page::Fps,
        Page::Graphics,
        Page::Meter,
        Page::Processes,
    ];
    pub fn in_games(self) -> bool {
        Self::GAMES.contains(&self)
    }
}

/// Juego abierto con «Jugar» a la espera de que empiece la partida.
pub struct Waiting {
    pub game: crate::play::Installed,
    since: Instant,
    /// Proceso visto en la comprobación anterior: el perfil solo se aplica si
    /// sigue siendo el mismo, para no confundir el juego con su arranque.
    candidate: Option<Id>,
    /// Pantalla a 1080p desde antes de abrir el juego. Vuelve sola al soltarla.
    screen: Option<crate::fps::Trial>,
}
#[cfg(test)]
impl Waiting {
    pub fn sample(game: crate::play::Installed) -> Self {
        Self {
            game,
            since: Instant::now(),
            candidate: None,
            screen: None,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AppOrder {
    Cpu,
    Ram,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    /// Abre un juego de la biblioteca y aplica el perfil al empezar.
    Play(usize),
    /// Deja de esperar al juego abierto con «Jugar».
    StopWaiting,
    /// Copia al portapapeles un informe anónimo para pedir ayuda.
    CopyDiagnostic,
    /// Borra la lista de Actividad, también la guardada.
    ClearHistory,
    /// Abre el detalle de la nota de salud del PC.
    Health,
    Preset(crate::games::Preset),
    ReviewGame(usize),
    /// Propone el perfil gráfico elegido para todos los juegos a la vez.
    ReviewGames,
    /// Abre una pestaña de Turbo. `None` es el plan para este equipo.
    TurboTab(Option<crate::turbo::catalog::Risk>),
    /// Revisa un ajuste de Turbo por su código, o toda la pestaña con `None`.
    TurboReview(Option<&'static str>),
    /// Marca que se entiende el riesgo de quitar una protección.
    AcceptRisk,
    /// Activa o quita «Jugar a 1080p».
    PlayHd,
    LagTab(crate::lag::Tab),
    /// Incluye o deja fuera un ajuste del botón de Latencia.
    LagToggle(crate::lag::Key),
    /// Revisa los cambios de Latencia, o deshacerlos. `only` es un solo ajuste.
    LagReview {
        undo: bool,
        only: Option<crate::lag::Key>,
    },
    /// Revisa Reflex y V-Sync de un juego.
    LagGame(usize),
    /// Empieza o detiene la prueba del mouse.
    MouseTest,
    /// Empieza o detiene la prueba de conexión.
    NetTest,
    /// Mide los FPS de una app abierta.
    Measure(Id),
    StopMeter,
    Program(ProgramAction),
    OrderBy(AppOrder),
    Find,
    Route(crate::launcher::Destination),
    Graph(crate::monitor::Metric),
    WindowSize(usize),
    ChooseApps,
    Suggest,
    Role(Id, Mode),
    ToggleFps(usize),
    ToggleHd,
    ReviewFps,
    EndFps,
    ResetHd,
    Go(Page),
    Refresh,
    Section(Section),
    Startup(usize),
    Pick(Setting),
    Review {
        undo: bool,
        only: Option<Setting>,
    },
    /// Abre algo fuera de la app: Windows o el navegador.
    Open(Shortcut),
    /// Acción de una recomendación de Tu equipo.
    Advise(Act),
    Scan(bool),
    Adjust(Id, Mode),
    Undo(Id),
    Toggle(usize),
    SelectAll,
    Temporaries,
    Inspect(usize),
    Ask(Action),
    Confirm,
    Cancel,
    Step(i32),
    /// Milisegundos entre lecturas de recursos.
    ToggleDark,
    Interval(u64),
    Pause,
    /// Abre la lista de idiomas.
    Languages,
    Language(i18n::Lang),
    /// Guarda en Descargas el archivo para traducir la app a otro idioma.
    LanguageTemplate,
    /// Pide un archivo ya traducido.
    LanguageFile,
    Disks,
    DiskPick(char),
    DiskScan(Option<char>),
    DiskCancel,
    DiskView(View),
    DiskFilter(Filter),
    DiskOpen(u32),
    DiskUp,
    /// Abre en el Explorador la carpeta actual o un archivo grande.
    DiskReveal(Option<usize>),
    /// Limpia un grupo seguro, o todos los seguros con `None`.
    DiskClean(Option<Tip>),
    DiskReview(Tip),
    DiskToggle(usize),
    DiskRecycle,
    /// Revisa de una vez lo que se puede mejorar en todas las páginas.
    QuickOptimize,
    /// Incluye o deja fuera un bloque de «Optimizar todo».
    Include(crate::sweep::Group),
    ToggleAutostart,
    ToggleAutoFps,
    /// Muestra u oculta a Adi, la mascota.
    ToggleMascot,
    /// Avisa o no cuando sale una versión nueva de la app.
    ToggleUpdates,
    /// Tocar a Adi: salta y dice algo.
    Poke,
    /// Deshace todo lo que AdolfCleanner cambió en el equipo.
    RestoreAll,
}
/// Lo que «Restaurar todo» va a devolver a su estado anterior.
pub struct Restore {
    pub games: Vec<crate::games::Game>,
    pub plan: Option<Plan>,
    pub startup: Vec<Entry>,
    pub gpus: usize,
    pub apps: usize,
    pub turbo: Vec<&'static crate::turbo::catalog::Tweak>,
}
impl Restore {
    fn empty(&self) -> bool {
        self.turbo.is_empty()
            && self.plan.is_none()
            && self.startup.is_empty()
            && self.gpus == 0
            && self.apps == 0
            && self.games.is_empty()
    }
    pub fn lines(&self) -> String {
        let mut out = vec![];
        if !self.games.is_empty() {
            out.push(format!("Perfiles de juegos · {}", self.games.len()));
        }
        if let Some(plan) = &self.plan {
            out.push(format!("Ajustes de Windows · {}", plan.entries.len()));
        }
        if !self.turbo.is_empty() {
            out.push(format!("Ajustes de Turbo · {}", self.turbo.len()));
        }
        if !self.startup.is_empty() {
            out.push(format!("Inicio automático · {} apps", self.startup.len()));
        }
        if self.gpus > 0 {
            out.push(format!("GPU de juegos · {}", self.gpus));
        }
        if self.apps > 0 {
            out.push(format!("Prioridad de apps y Perfil FPS · {}", self.apps));
        }
        out.join("\n")
    }
}
pub enum Dialog {
    Graphics(Box<crate::games::Game>),
    /// Perfil gráfico para varios juegos con una sola confirmación.
    GraphicsAll(Vec<crate::games::Game>),
    /// Ajustes de Turbo por confirmar y si se aceptó su riesgo.
    Turbo(crate::turbo::Plan, bool),
    /// Cambios de Latencia en Windows y en la gráfica.
    Lag(crate::lag::Plan),
    /// Reflex y V-Sync de un juego.
    LagGame(Box<crate::games::Game>),
    ExportApps,
    Program(Box<programs::Entry>),
    /// Apps de Windows que sobran, para quitar varias a la vez.
    Spare(Vec<programs::Pick>),
    Search(crate::launcher::Finder),
    Details(crate::monitor::Metric, usize),
    Fps(Box<Request>),
    Display,
    Startup(Entry),
    Optimize(Plan),
    /// «Optimizar todo»: qué entra y, tras confirmar, cómo va.
    Sweep(Box<crate::sweep::Sweep>),
    /// GPU dedicada para un juego, o restaurar las elegidas con `None`.
    Gpu(Option<App>),
    Adjust(App, Mode),
    File(usize),
    Batch(Action),
    DiskClean(Vec<Tip>, u64),
    DiskRecycle(usize, u64),
    Restore(Restore),
    /// Resumen de la partida que acaba de terminar.
    Played(Box<crate::fps::recap::Recap>),
    /// Detalle de la nota de salud del PC.
    Health,
    /// Lista de idiomas y lo último que pasó con un archivo de traducción.
    Languages(language::Note),
}
struct Reply {
    report: Report,
    outcome: Option<Outcome>,
}
pub struct State {
    pub library: crate::games::Library,
    pub programs: Programs,
    pub fps: Profile,
    pub notify: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
    pub optimizer: Optimizer,
    tuning: Option<Receiver<(Optimizer, Vec<String>)>>,
    pub page: Page,
    pub monitor: Monitor,
    pub apps: Vec<App>,
    pub app_order: AppOrder,
    pub changes: Vec<Change>,
    pub saved: bool,
    pub report: Option<Report>,
    pub disk: Explorer,
    /// La pestaña Discos está abierta en Limpieza.
    pub disks: bool,
    pub selected: BTreeSet<usize>,
    pub dialog: Option<Dialog>,
    pub offset: usize,
    pub rows: usize,
    pub journal: Journal,
    pub notice: Option<(String, Instant)>,
    pub prefs: Preferences,
    pub release: crate::release::Watch,
    pub mascot: crate::mascot::Mascot,
    /// AdolfCleanner se abre en la bandeja al iniciar sesión.
    pub autostart: bool,
    /// El Perfil FPS se activa solo al detectar un juego.
    pub auto_fps: bool,
    /// Último juego que activó el perfil automático; no se repite con él.
    auto_seen: Option<Id>,
    watched: Instant,
    /// Lecturas de la partida en curso para el resumen final.
    recap: Option<crate::fps::recap::Recap>,
    recorded: Instant,
    /// Datos de la nota de salud; se leen en segundo plano al abrir Resumen.
    pub health: Option<crate::health::Checks>,
    /// Juegos instalados para «Jugar».
    pub installed: Vec<crate::play::Installed>,
    pub waiting: Option<Waiting>,
    pub turbo: crate::turbo::Turbo,
    pub boost: crate::boost::Boost,
    pub lag: crate::lag::Lag,
    pub meter: crate::meter::Meter,
    /// Última vez que se miró el equipo durante una medición.
    watched_game: Instant,
    hd_test: Option<boost::HdTest>,
    health_job: Option<Receiver<crate::health::Checks>>,
    /// Búsqueda de juegos instalados en curso: lee carpetas y logos.
    scan_job: Option<Receiver<Vec<crate::play::Installed>>>,
    health_due: bool,
    health_at: Instant,
    job: Option<Receiver<Reply>>,
    /// Ventana abierta para elegir un archivo de traducción.
    picking: Option<Receiver<Option<std::path::PathBuf>>>,
    /// «Optimizar todo» espera a que termine de leerse el equipo.
    sweep_due: bool,
    pub mutating: bool,
    sampled: Instant,
    listed: Instant,
}
impl State {
    pub fn new() -> Self {
        let mut monitor = Monitor::default();
        monitor.sample();
        let mut state = Self {
            programs: Programs::default(),
            library: Default::default(),
            fps: Profile::default(),
            notify: None,
            optimizer: Optimizer::default(),
            tuning: None,
            page: Page::Home,
            monitor,
            apps: process::list(),
            app_order: AppOrder::Ram,
            changes: vec![],
            saved: false,
            report: None,
            disk: Explorer::default(),
            disks: true,
            selected: BTreeSet::new(),
            dialog: None,
            offset: 0,
            rows: 1,
            journal: Journal::open(),
            notice: None,
            prefs: Preferences::load(),
            release: crate::release::Watch::load(),
            mascot: Default::default(),
            autostart: crate::background::autostart(),
            auto_fps: crate::background::auto_profile(),
            auto_seen: None,
            watched: Instant::now(),
            recap: None,
            recorded: Instant::now(),
            health: None,
            installed: vec![],
            waiting: None,
            turbo: Default::default(),
            boost: Default::default(),
            lag: Default::default(),
            meter: crate::meter::Meter::load(),
            watched_game: Instant::now(),
            hd_test: None,
            health_job: None,
            scan_job: None,
            health_due: true,
            health_at: Instant::now(),
            job: None,
            picking: None,
            sweep_due: false,
            mutating: false,
            sampled: Instant::now(),
            listed: Instant::now(),
        };
        state.greet();
        state
    }
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    /// Tras pulsar «Jugar», aplica el Perfil FPS en cuanto aparece el proceso
    /// del juego en su carpeta, con las apps que elegiste la última vez.
    fn watch_launch(&mut self) -> bool {
        let Some(waiting) = &self.waiting else {
            return false;
        };
        if waiting.since.elapsed() >= WAIT_LIMIT {
            let name = waiting.game.name.clone();
            self.waiting = None;
            self.logged(format!(
                "{name} no llegó a abrirse. Pulsa Jugar de nuevo cuando quieras."
            ));
            return true;
        }
        if self.fps.active.is_some()
            || self.tuning()
            || self.watched.elapsed() < Duration::from_secs(3)
        {
            return false;
        }
        self.watched = Instant::now();
        let apps = process::list();
        let Some(game) = apps
            .iter()
            .filter(|a| {
                waiting.game.owns(&a.path)
                    && a.normal()
                    && !process::helper(&a.path)
                    && a.ram >= PLAYABLE_RAM
            })
            .max_by_key(|a| a.ram)
            .cloned()
        else {
            return false;
        };
        if waiting.candidate != Some(game.id) {
            if let Some(waiting) = &mut self.waiting {
                waiting.candidate = Some(game.id);
            }
            return false;
        }
        let screen = self.waiting.take().and_then(|w| w.screen);
        self.auto_seen = Some(game.id);
        if self.fps.cards.is_empty() {
            self.fps.refresh();
        }
        let saved = crate::fps::memory::recall(&game).unwrap_or_default();
        self.fps.game = Some(game.id);
        self.fps.background = crate::fps::memory::pick(&saved, &apps, game.id);
        self.apps = apps;
        let name = game.display_name();
        match self.fps.request(&self.apps).and_then(|r| self.fps.start(r)) {
            Ok(()) => {
                self.fps.adopt_display(screen);
                self.measure_session();
                self.logged(format!("Perfil FPS aplicado · {name}"));
            }
            Err(e) => self.logged(e.into()),
        }
        true
    }
    /// Perfil FPS automático: al abrirse un juego se le da prioridad, y al
    /// cerrarlo se restaura como cualquier perfil. No toca otras apps ni ajustes.
    fn watch_games(&mut self) -> bool {
        if self.waiting.is_some() {
            return false;
        }
        if !self.auto_fps
            || self.watched.elapsed() < Duration::from_secs(3)
            || self.fps.active.is_some()
            || self.game().is_some()
            || self.dialog.is_some()
            || self.tuning()
        {
            return false;
        }
        self.watched = Instant::now();
        let apps = process::list();
        let Some(id) = crate::fps::suggest(&apps).0 else {
            return false;
        };
        if self.auto_seen == Some(id) {
            return false;
        }
        self.auto_seen = Some(id);
        let Some(game) = apps.iter().find(|a| a.id == id).cloned() else {
            return false;
        };
        let name = game.display_name();
        // Solo se tocan otras apps si las elegiste antes para este juego.
        let saved = crate::fps::memory::recall(&game).unwrap_or_default();
        let picked = crate::fps::memory::pick(&saved, &apps, game.id);
        let background: Vec<App> = apps
            .iter()
            .filter(|a| picked.contains(&a.id))
            .cloned()
            .collect();
        let request = Request {
            game: Some(game),
            background,
            cards: vec![],
            screen: None,
        };
        let started = self.fps.start(request);
        self.measure_session();
        match started {
            Ok(()) if picked.is_empty() => self.logged(format!("Perfil FPS automático · {name}")),
            Ok(()) => self.logged(format!(
                "Perfil FPS automático · {name} · {} apps como la última vez",
                picked.len()
            )),
            Err(e) => self.logged(e.into()),
        }
        self.apps = apps;
        true
    }
    pub fn tuning(&self) -> bool {
        self.tuning.is_some()
    }
    fn commit(&mut self, plan: Plan) {
        if self.tuning() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.tuning = Some(rx);
        self.notice = None;
        let notify = self.notify.clone();
        let section = self.optimizer.section;
        thread::spawn(move || {
            let mut optimizer = Optimizer {
                section,
                ..Default::default()
            };
            let events = optimizer.apply(plan);
            if optimizer.cards.is_empty() {
                let feedback = optimizer.feedback.take();
                optimizer.refresh();
                optimizer.feedback = feedback;
            }
            let _ = tx.send((optimizer, events));
            if let Some(wake) = notify {
                wake();
            }
        });
    }
    /// Hay un juego con prioridad o un Perfil FPS en marcha.
    pub fn playing(&self) -> bool {
        self.fps.active.is_some() || self.game().is_some()
    }
    pub fn game(&self) -> Option<&Change> {
        self.changes
            .iter()
            .find(|c| c.mode == Mode::Game)
            .or_else(|| self.fps.active.as_ref()?.game())
    }
    pub fn open_fps_command(&mut self) {
        self.handle(Command::Go(Page::Fps));
        self.handle(Command::ReviewFps);
    }
    /// Toma una lectura cada 2 s mientras dura el Perfil FPS, aunque la ventana
    /// esté minimizada o en la bandeja: es lo que resume el informe final.
    fn record_session(&mut self) {
        let Some(run) = &self.fps.active else {
            return;
        };
        if self.recap.is_none() {
            let game = run
                .game()
                .map(|c| c.app.display_name())
                .unwrap_or_else(|| "Partida".into());
            self.recap = Some(crate::fps::recap::Recap::new(game, run.freed));
        }
        if self.recorded.elapsed() >= Duration::from_secs(2) {
            self.recorded = Instant::now();
            self.monitor.sample();
            if let Some(recap) = &mut self.recap {
                recap.add(&self.monitor);
            }
        }
    }
    /// Recalcula la nota de salud al abrir Resumen si cambió algo o pasaron
    /// unos minutos. La lectura va en otro hilo para no frenar la interfaz.
    fn check_health(&mut self, minimized: bool) -> bool {
        if let Some(job) = &self.health_job {
            return match job.try_recv() {
                Ok(checks) => {
                    self.health = Some(checks);
                    self.health_job = None;
                    true
                }
                Err(mpsc::TryRecvError::Empty) => false,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.health_job = None;
                    false
                }
            };
        }
        let due = self.health_due || self.health_at.elapsed() >= HEALTH_EVERY;
        if !due || minimized || self.page != Page::Home || self.tuning() {
            return false;
        }
        self.health_due = false;
        self.health_at = Instant::now();
        // Resumen anuncia cuántos pasos quedan en el plan.
        if self.boost.facts.is_none() {
            self.refresh_plan();
        }
        let apps = self.apps.clone();
        let notify = self.notify.clone();
        let (tx, rx) = mpsc::channel();
        self.health_job = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(crate::health::Checks::read(&apps));
            if let Some(wake) = notify {
                wake();
            }
        });
        false
    }
    /// Busca los juegos en otro hilo: recorrer carpetas y logos puede tardar
    /// en discos lentos y la ventana debe seguir respondiendo.
    fn scan_games(&mut self) {
        // Las pruebas usan juegos de ejemplo y no leen los lanzadores.
        if self.scan_job.is_some() || cfg!(test) {
            return;
        }
        let notify = self.notify.clone();
        let (tx, rx) = mpsc::channel();
        self.scan_job = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(crate::play::scan());
            if let Some(wake) = notify {
                wake();
            }
        });
    }
    pub fn scanning_games(&self) -> bool {
        self.scan_job.is_some()
    }
    fn poll_games(&mut self) -> bool {
        let Some(job) = &self.scan_job else {
            return false;
        };
        match job.try_recv() {
            Ok(games) => {
                self.scan_job = None;
                // Si esperas a un juego, sigue siendo el mismo aunque cambie el orden.
                self.installed = games;
                self.clamp();
                true
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.scan_job = None;
                true
            }
            Err(mpsc::TryRecvError::Empty) => false,
        }
    }
    fn end_profile(&mut self) {
        let measured = self.meter.end_session();
        let recap = self.recap.take().and_then(crate::fps::recap::Recap::finish);
        if let Some(mut recap) = recap
            && self.dialog.is_none()
        {
            recap.fps = measured;
            self.dialog = Some(Dialog::Played(Box::new(recap)));
        }
        if self.fps.stop() {
            if self.page == Page::Fps {
                self.fps.refresh();
            }
            if self.page == Page::Optimize {
                self.optimizer.refresh();
                self.advise();
            }
            self.logged("Perfil FPS finalizado · Ajustes restaurados".into());
        } else {
            self.logged("Quedan ajustes por restaurar en Perfil FPS.".into());
        }
        self.update_apps();
    }
    pub fn logged(&mut self, msg: String) {
        self.journal.add(&msg);
        self.notice = Some((msg, Instant::now()));
    }
    fn open(&mut self, shortcut: Shortcut) {
        if shortcut.open() {
            return;
        }
        let problem = "Windows no pudo abrir esta sección.".into();
        if self.page == Page::Optimize {
            self.optimizer.feedback = Some((false, problem));
        } else {
            self.logged(problem);
        }
    }
    fn scan(&mut self, saved: bool, task: Option<(Action, Vec<Item>)>) {
        if self.busy() {
            return;
        }
        self.saved = saved;
        self.report = None;
        self.selected.clear();
        self.offset = 0;
        self.mutating = task.is_some();
        self.notice = None;
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        let notify = self.notify.clone();
        thread::spawn(move || {
            let outcome = task.map(|(action, items)| cleanup::apply(&items, action));
            let report = cleanup::scan(saved);
            let _ = tx.send(Reply { report, outcome });
            if let Some(wake) = notify {
                wake();
            }
        });
    }
    fn accept(&mut self, result: Reply) {
        self.mutating = false;
        self.job = None;
        let msg = if let Some(o) = result.outcome {
            let action = match o.action {
                Action::Remove => "eliminado",
                Action::Save => "resguardado",
                Action::Restore => "restaurado",
            };
            let count = if o.success == 1 {
                format!("1 archivo {action}")
            } else {
                format!("{} archivos {action}s", o.success)
            };
            let skipped = if o.failed > 0 {
                format!(" · {} sin cambios", o.failed)
            } else {
                String::new()
            };
            format!("{count} · {}{skipped}", size(o.bytes))
        } else {
            "Análisis completado".into()
        };
        self.logged(msg);
        self.report = Some(result.report);
        self.monitor.sample();
    }
    /// Vuelve a leer el equipo cuando la sección Tu equipo está abierta.
    fn advise(&mut self) {
        if self.optimizer.section == Section::Advice {
            self.update_apps();
            self.optimizer.facts = Some(Facts::read(&self.apps));
        } else {
            self.optimizer.facts = None;
        }
    }
    fn update_apps(&mut self) {
        self.changes.retain(Change::active);
        self.apps = process::refresh(&self.apps, &self.changes);
        self.listed = Instant::now();
        self.clamp();
    }
    pub fn tick(&mut self, minimized: bool) -> bool {
        let mut paint = false;
        if self.library.poll() {
            self.answered(Part::Games);
            if self.page == Page::Graphics {
                self.clamp();
                paint = true;
            }
        }
        if let Some(event) = self.programs.poll() {
            if let Some(msg) = event {
                self.logged(msg);
                if self.page == Page::Programs {
                    self.notice = None;
                }
            }
            self.clamp();
            paint = true;
        }
        // Una pantalla sin confirmar y el cierre del juego se atienden incluso
        // cuando se ha pausado el monitor de recursos al minimizar.
        if let Some(left) = self.display_countdown() {
            if left == 0 {
                self.display_answer(false);
                self.dialog = None;
            }
            paint = true;
        }
        if self.fps.active.as_ref().is_some_and(|run| run.finished()) {
            if matches!(self.dialog, Some(Dialog::Display)) {
                self.dialog = None;
            }
            self.end_profile();
            paint = true;
        }
        if let Some(job) = &self.tuning {
            match job.try_recv() {
                Ok((optimizer, events)) => {
                    self.tuning = None;
                    self.health_due = true;
                    self.optimizer = optimizer;
                    self.advise();
                    for event in events {
                        self.logged(event);
                    }
                    if matches!(self.page, Page::Optimize | Page::Lag) {
                        // La página ya enseña el resultado.
                        self.notice = None;
                    } else if let Some((_, summary)) = self.optimizer.feedback.clone() {
                        self.logged(summary);
                    }
                    self.answered(Part::Windows);
                    self.lag.refresh(self.wake());
                    paint = true;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.tuning = None;
                    self.optimizer.refresh();
                    self.advise();
                    self.optimizer.feedback = Some((
                        false,
                        "Operación interrumpida. Revisa los valores de Windows.".into(),
                    ));
                    self.answered(Part::Windows);
                    self.lag.refresh(self.wake());
                    paint = true;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(job) = &self.job {
            match job.try_recv() {
                Ok(reply) => {
                    self.accept(reply);
                    paint = true;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.job = None;
                    self.mutating = false;
                    self.logged("No se pudo completar la tarea. Repite el análisis.".into());
                    paint = true;
                }
                _ => {}
            }
        }
        let (events, changed) = self.disk.tick();
        for event in events {
            self.logged(event);
        }
        if changed {
            if self.page == Page::Cleanup && self.disks {
                self.clamp();
            }
            paint |= self.page == Page::Cleanup && self.disks || !self.disk.busy();
        }
        paint |= self.poll_language();
        paint |= self.poll_release();
        paint |= self.poll_sweep();
        paint |= self.poll_games();
        paint |= self.poll_plan();
        paint |= self.poll_lag();
        paint |= self.poll_meter();
        paint |= self.watch_launch();
        paint |= self.watch_games();
        self.record_session();
        paint |= self.check_health(minimized);
        if minimized && self.prefs.pause {
            return paint;
        }
        if self
            .notice
            .as_ref()
            .is_some_and(|(_, t)| t.elapsed().as_secs() >= 6)
        {
            self.notice = None;
            paint = true;
        }
        paint |= self.mascot.tick() && self.page == Page::Home;
        let chart_open = matches!(self.dialog, Some(Dialog::Details(..)));
        let monitor_page =
            self.page == Page::Home || (self.page == Page::Fps && self.fps.active.is_some());
        // Mientras mide, el Medidor no gasta nada en releer la lista.
        let list_page = self.page == Page::Processes
            || (self.page == Page::Fps && self.fps.picker)
            || (self.page == Page::Meter && !self.meter.active());
        if (chart_open || (self.dialog.is_none() && (monitor_page || list_page)))
            && self.sampled.elapsed() >= Duration::from_millis(self.prefs.interval)
        {
            if monitor_page || chart_open {
                self.monitor.sample();
                paint = true;
            }
            self.sampled = Instant::now();
            if !chart_open
                && self.listed.elapsed() >= APPS_EVERY
                && (self.fps.active.is_none() || self.page != Page::Fps)
            {
                self.update_apps();
                paint = true;
            }
        }
        paint
    }
    pub fn items(&self) -> &[Item] {
        self.report
            .as_ref()
            .map(|r| r.items.as_slice())
            .unwrap_or_default()
    }
    pub fn chosen(&self) -> impl Iterator<Item = &Item> {
        self.selected.iter().filter_map(|i| self.items().get(*i))
    }
    pub fn sum(&self) -> u64 {
        self.chosen().map(Item::bytes).sum()
    }
    pub fn all_selected(&self) -> bool {
        if self.disks {
            return self.disk.view == View::Files
                && !self.disk.picked.is_empty()
                && self
                    .disk
                    .file_rows()
                    .iter()
                    .all(|i| self.disk.picked.contains(i));
        }
        !self.selected.is_empty() && self.selected.len() == self.items().len()
    }
    pub fn downloads_selected(&self) -> usize {
        self.chosen()
            .filter(|i| i.category() == Category::Download)
            .count()
    }
    pub fn total(&self) -> usize {
        match self.page {
            Page::Fps if self.fps.picker => self.apps.len(),
            Page::Fps => self.fps.active.as_ref().map_or(0, |run| run.notes.len()),
            Page::Processes => self.apps.len(),
            Page::Programs => self.programs.filtered.len(),
            Page::Graphics => self.library.games.len(),
            Page::Meter => self.apps.len(),
            Page::Turbo => match self.turbo.tab {
                Some(_) => self.turbo.visible().len(),
                None => self.plan().len(),
            },
            Page::Lag => match self.lag.tab {
                Tab::System => self.lag_items().len() + usize::from(self.lag_tip().is_some()),
                Tab::Mouse | Tab::Net => 0,
                Tab::Games => self.lag.games.len(),
            },
            Page::Library => self.installed.len(),
            Page::Cleanup if self.disks => self.disk.total(),
            Page::Cleanup => self.items().len(),
            Page::Optimize if self.optimizer.section == Section::Advice => {
                self.optimizer.facts.as_ref().map_or(0, |f| f.rows().len())
            }
            Page::Optimize => self.optimizer.startup.len(),
            Page::History => self.journal.len(),
            _ => 0,
        }
    }
    pub fn clamp(&mut self) {
        self.offset = self.offset.min(self.total().saturating_sub(self.rows));
    }
    pub fn undo_all(&mut self) -> bool {
        self.waiting = None;
        self.hd_test = None;
        self.changes.retain_mut(|c| !c.restore());
        self.fps.stop() && self.changes.is_empty()
    }
    pub fn handle(&mut self, cmd: Command) {
        self.mascot.wake();
        if let Some(Dialog::Search(finder)) = self.dialog.as_mut() {
            let route = match cmd {
                Command::Find | Command::Cancel => {
                    self.dialog = None;
                    return;
                }
                Command::Step(n) => {
                    finder.step(n);
                    return;
                }
                Command::Confirm => finder.selected(),
                Command::Route(dest) if finder.results.contains(&dest) => Some(dest),
                _ => None,
            };
            if let Some(route) = route {
                self.dialog = None;
                route.open(self);
            }
            return;
        }
        if let Some(Dialog::Details(metric, range)) = self.dialog.as_mut() {
            match cmd {
                Command::WindowSize(n @ (15 | 30 | 60)) => *range = n,
                Command::Graph(kind) => *metric = kind,
                Command::Cancel | Command::Confirm => self.dialog = None,
                _ => {}
            }
            return;
        }
        if matches!(self.dialog, Some(Dialog::Health)) {
            match cmd {
                Command::Route(route) => {
                    self.dialog = None;
                    route.open(self);
                }
                Command::Cancel | Command::Confirm => self.dialog = None,
                _ => {}
            }
            return;
        }
        if matches!(self.dialog, Some(Dialog::Languages(_))) {
            return self.language_command(cmd);
        }
        if matches!(self.dialog, Some(Dialog::Sweep(_))) {
            return self.sweep_command(cmd);
        }
        if cmd == Command::AcceptRisk {
            return self.accept_risk();
        }
        if let (Some(Dialog::Spare(picks)), Command::Program(ProgramAction::Pick(i))) =
            (&mut self.dialog, cmd)
        {
            if let Some(pick) = picks.get_mut(i) {
                pick.on = !pick.on;
            }
            return;
        }
        if self.dialog.is_some() && !matches!(cmd, Command::Confirm | Command::Cancel) {
            return;
        }
        match cmd {
            Command::Play(i) => {
                if self.page != Page::Library {
                    return;
                }
                if self.fps.active.is_some() {
                    self.logged("Finaliza el perfil FPS antes de abrir otro juego.".into());
                    return;
                }
                if i >= self.installed.len() {
                    return;
                }
                // El juego se abre ya con la resolución que va a usar.
                let screen = self.lower_screen();
                let game = &mut self.installed[i];
                if game.launch() {
                    game.played();
                    let game = game.clone();
                    self.logged(format!(
                        "Abriendo {} · El Perfil FPS se aplicará al empezar la partida",
                        game.name
                    ));
                    self.waiting = Some(Waiting {
                        game,
                        since: Instant::now(),
                        candidate: None,
                        screen,
                    });
                    self.watched = Instant::now();
                } else {
                    let name = game.name.clone();
                    self.logged(format!(
                        "No se pudo abrir {name}. Ábrelo desde su lanzador."
                    ));
                }
            }
            Command::StopWaiting => {
                self.waiting = None;
            }
            Command::ClearHistory => {
                if self.page == Page::History {
                    let done = self.journal.clear();
                    self.offset = 0;
                    self.notice = Some((
                        if done {
                            "Historial borrado."
                        } else {
                            "No se pudo borrar el historial."
                        }
                        .into(),
                        Instant::now(),
                    ));
                }
            }
            Command::CopyDiagnostic => {
                let facts = self
                    .optimizer
                    .facts
                    .clone()
                    .unwrap_or_else(|| Facts::read(&self.apps));
                let options = crate::diagnostic::Options {
                    language: i18n::current().native(),
                    dark: self.prefs.dark,
                    auto_fps: self.auto_fps,
                    autostart: self.autostart,
                };
                let text = crate::diagnostic::report(
                    &facts,
                    self.monitor.gpu_temp,
                    &options,
                    &self.journal,
                );
                self.notice = Some((
                    if crate::diagnostic::copy(&text) {
                        "Diagnóstico copiado. Pégalo donde pidas ayuda; no incluye tu nombre ni rutas."
                    } else {
                        "No se pudo copiar el diagnóstico. Inténtalo de nuevo."
                    }
                    .into(),
                    Instant::now(),
                ));
            }
            Command::Health => {
                if self.page == Page::Home && self.health.is_some() {
                    self.dialog = Some(Dialog::Health);
                }
            }
            Command::Preset(preset) => {
                if self.page == Page::Graphics {
                    self.library.preset = preset;
                    self.library.feedback = None;
                }
            }
            Command::ReviewGame(i) => {
                if self.page == Page::Graphics
                    && !self.library.busy()
                    && let Some(game) = self.library.games.get(i)
                    && game.available(self.library.preset)
                {
                    self.dialog = Some(Dialog::Graphics(Box::new(game.clone())));
                }
            }
            Command::ReviewGames => {
                if self.page == Page::Graphics && !self.library.busy() {
                    let games = self.library.ready();
                    if !games.is_empty() {
                        self.dialog = Some(Dialog::GraphicsAll(games));
                    }
                }
            }
            Command::TurboTab(_) | Command::TurboReview(_) | Command::PlayHd => {
                self.boost_command(cmd);
            }
            Command::Measure(_) | Command::StopMeter => self.meter_command(cmd),
            Command::LagTab(_)
            | Command::LagToggle(_)
            | Command::LagReview { .. }
            | Command::LagGame(_)
            | Command::MouseTest
            | Command::NetTest => self.lag_command(cmd),
            Command::Program(action) if self.page == Page::Programs => self.program_command(action),
            Command::OrderBy(order) => self.app_order = order,
            Command::Find => self.dialog = Some(Dialog::Search(Default::default())),
            Command::Route(route) => route.open(self),
            Command::Graph(value) => {
                if self.sampled.elapsed() >= Duration::from_millis(self.prefs.interval) {
                    self.monitor.sample();
                    self.sampled = Instant::now();
                }
                self.dialog = Some(Dialog::Details(value, 60));
            }
            Command::WindowSize(_) => {}
            Command::ChooseApps => {
                if self.fps.active.is_some() {
                    return;
                }
                self.offset = 0;
                self.fps.picker = !self.fps.picker;
                self.update_apps();
                self.fps.game = self
                    .fps
                    .game
                    .filter(|id| self.apps.iter().any(|a| a.normal() && a.id == *id));
                self.fps
                    .background
                    .retain(|id| self.apps.iter().any(|a| a.normal() && a.id == *id));
            }
            Command::Suggest => {
                if self.page == Page::Fps && self.fps.active.is_none() {
                    self.update_apps();
                    // Un juego ya priorizado en Modo juego no puede repetirse aquí.
                    let apps: Vec<App> = if self.game().is_some() {
                        self.apps.iter().filter(|a| !a.game).cloned().collect()
                    } else {
                        self.apps.clone()
                    };
                    self.fps.note = Some(self.fps.auto(&apps));
                }
            }
            Command::Role(id, mode) => {
                if self.fps.picker
                    && self.apps.iter().any(|a| a.id == id && a.normal())
                    && (mode != Mode::Game || self.game().is_none())
                {
                    self.fps.pick(id, mode);
                }
            }
            Command::ToggleFps(i) => {
                if let Some(card) = self.fps.cards.get_mut(i)
                    && card.enabled
                    && !card.undo
                    && self.fps.active.is_none()
                {
                    card.selected = !card.selected;
                    self.fps.note = None;
                }
            }
            Command::ToggleHd => {
                if self.fps.active.is_none()
                    && self.fps.screen.as_ref().is_some_and(|s| s.offer.is_some())
                {
                    self.fps.lower = !self.fps.lower;
                    self.fps.note = None;
                }
            }
            Command::ReviewFps => {
                if self.page != Page::Fps || self.fps.active.is_some() || self.tuning() {
                    return;
                }
                self.update_apps();
                match self.fps.request(&self.apps) {
                    Ok(request) => self.dialog = Some(Dialog::Fps(Box::new(request))),
                    Err(error) => self.fps.note = Some((false, error.into())),
                }
            }
            Command::EndFps => {
                if self.fps.active.is_some() {
                    self.end_profile();
                }
            }
            Command::ResetHd => self.fps.display_choice(false),
            Command::Go(page) => {
                self.page = page;
                self.offset = 0;
                self.notice = None;
                if page == Page::Graphics {
                    self.library.refresh(self.wake());
                }
                if page == Page::Turbo {
                    self.turbo.tab = None;
                    self.turbo.feedback = None;
                    self.refresh_plan();
                }
                if page == Page::Lag {
                    self.lag.tab = Tab::default();
                    self.lag.feedback = None;
                    self.refresh_plan();
                }
                if page == Page::Meter && !self.meter.active() {
                    self.refresh_plan();
                }
                // Estas páginas solo necesitan los nombres y los logos.
                let names = matches!(page, Page::Meter | Page::Graphics | Page::Lag);
                if page == Page::Library || (names && self.installed.is_empty()) {
                    self.scan_games();
                }
                if page == Page::Programs && !self.programs.loaded {
                    self.programs.refresh(self.wake());
                }
                if page == Page::Fps {
                    self.fps.picker = false;
                    if self.fps.cards.is_empty() {
                        self.fps.refresh();
                    }
                    self.update_apps();
                    // Primera visita sin selección: se propone una automáticamente.
                    if self.fps.active.is_none()
                        && self.fps.game.is_none()
                        && self.fps.background.is_empty()
                    {
                        self.handle(Command::Suggest);
                    }
                }
                if page == Page::Optimize && !self.tuning() {
                    self.optimizer.refresh();
                    self.advise();
                }
                if page == Page::Cleanup && !self.disk.busy() {
                    self.disk.refresh();
                }
                if page == Page::Home {
                    self.monitor.sample();
                    self.sampled = Instant::now();
                }
                if matches!(page, Page::Home | Page::Processes | Page::Meter) {
                    self.update_apps();
                }
            }
            Command::Refresh => {
                if self.page == Page::Cleanup && self.disks {
                    if !self.disk.busy() {
                        self.disk.refresh();
                        self.clamp();
                    }
                    return;
                }
                if self.page == Page::Graphics {
                    self.library.refresh(self.wake());
                    self.clamp();
                    return;
                }
                if self.page == Page::Programs {
                    self.programs.refresh(self.wake());
                    return;
                }
                if self.page == Page::Library {
                    self.scan_games();
                    return;
                }
                if matches!(self.page, Page::Turbo | Page::Lag) {
                    self.lag.feedback = None;
                    self.refresh_plan();
                    return;
                }
                if self.page == Page::Fps {
                    self.update_apps();
                    if !self.fps.picker {
                        self.fps.refresh();
                    }
                    return;
                }
                if self.page == Page::Optimize {
                    if !self.tuning() {
                        self.optimizer.refresh();
                        self.advise();
                    }
                } else {
                    self.monitor.sample();
                    self.update_apps();
                }
            }
            Command::Section(section) => {
                if self.page == Page::Optimize
                    && !self.tuning()
                    && self.optimizer.section != section
                {
                    self.optimizer.section = section;
                    self.offset = 0;
                    self.optimizer.refresh();
                    self.advise();
                    self.notice = None;
                }
            }
            Command::Startup(index) => {
                if self.page == Page::Optimize
                    && !self.tuning()
                    && let Some(entry) = self.optimizer.startup.get(index)
                    && entry.status != Status::Manual
                {
                    self.dialog = Some(Dialog::Startup(entry.clone()));
                }
            }
            Command::Pick(setting) => {
                if self.page == Page::Optimize && !self.tuning() {
                    self.optimizer.select(setting);
                }
            }
            Command::Review { undo, only } => {
                if self.fps.active.is_some() {
                    self.optimizer.feedback = Some((
                        false,
                        "Finaliza el perfil FPS antes de guardar otros cambios en Windows.".into(),
                    ));
                    return;
                }
                if self.page == Page::Optimize
                    && !self.tuning()
                    && let Some(plan) = self.optimizer.plan(undo, only)
                {
                    self.dialog = Some(Dialog::Optimize(plan));
                }
            }
            Command::Open(shortcut) => {
                if self.page == Page::Settings || self.page == Page::Optimize && !self.tuning() {
                    self.open(shortcut);
                }
            }
            Command::Advise(act) => {
                if !matches!(self.page, Page::Optimize | Page::Turbo | Page::Lag) || self.tuning() {
                    return;
                }
                match act {
                    Act::Open(shortcut) => self.open(shortcut),
                    Act::Fps => self.handle(Command::Go(Page::Fps)),
                    Act::DedicatedGpu(id) => {
                        if let Some(app) = self.apps.iter().find(|a| a.id == id) {
                            self.dialog = Some(Dialog::Gpu(Some(app.clone())));
                        }
                    }
                    Act::RestoreGpu => self.dialog = Some(Dialog::Gpu(None)),
                }
            }
            Command::QuickOptimize => self.review_everything(),
            Command::Include(_) => {}
            Command::RestoreAll => {
                if self.tuning() || self.dialog.is_some() {
                    return;
                }
                if self.library.busy() {
                    self.logged("Espera a que termine la búsqueda de juegos.".into());
                    return;
                }
                let restore = Restore {
                    games: crate::games::scan()
                        .into_iter()
                        .chain(crate::games::latency())
                        .filter(|g| g.saved())
                        .collect(),
                    plan: Optimizer::restorable(),
                    startup: startup::list()
                        .into_iter()
                        .filter(|e| e.status == Status::Managed)
                        .collect(),
                    gpus: advice::marked(),
                    apps: self.changes.len() + usize::from(self.fps.active.is_some()),
                    turbo: crate::turbo::applied(),
                };
                if restore.empty() {
                    self.logged("No hay cambios de AdolfCleanner que restaurar.".into());
                } else {
                    self.dialog = Some(Dialog::Restore(restore));
                }
            }
            Command::Scan(saved) => {
                if !self.busy() {
                    self.page = Page::Cleanup;
                    self.disks = false;
                    self.scan(saved, None);
                }
            }
            Command::Adjust(id, mode) => {
                if self.fps.active.is_some() {
                    self.logged("Finaliza el perfil FPS para ajustar otras aplicaciones.".into());
                    return;
                }
                if let Some(a) = self.apps.iter().find(|a| a.id == id && a.normal()) {
                    if mode == Mode::Game && self.game().is_some() {
                        return;
                    }
                    if self.changes.iter().any(|c| c.app.id == id) {
                        return;
                    }
                    self.dialog = Some(Dialog::Adjust(a.clone(), mode));
                }
            }
            Command::Undo(id) => {
                if self
                    .fps
                    .active
                    .as_ref()
                    .and_then(|r| r.game())
                    .is_some_and(|g| g.app.id == id)
                {
                    self.end_profile();
                    return;
                }
                if let Some(i) = self.changes.iter().position(|c| c.app.id == id) {
                    if self.changes[i].restore() {
                        let c = self.changes.remove(i);
                        self.logged(format!("Prioridad restaurada · {}", c.app.display_name()));
                    } else {
                        self.logged("Windows no permitió restaurar la prioridad.".into());
                    }
                    self.update_apps();
                }
            }
            Command::Inspect(i) => {
                if i < self.items().len() {
                    self.dialog = Some(Dialog::File(i));
                }
            }
            Command::Toggle(i) => self.toggle(i),
            Command::SelectAll if self.disks => {
                if self.disk.view == View::Files && !self.disk.busy() {
                    self.disk.select_all();
                }
            }
            Command::SelectAll => {
                if self.all_selected() {
                    self.selected.clear();
                } else {
                    self.selected = (0..self.items().len()).collect();
                }
            }
            Command::Temporaries => {
                self.selected = self
                    .items()
                    .iter()
                    .enumerate()
                    .filter_map(|(i, f)| (f.category() == Category::Temporary).then_some(i))
                    .collect();
            }
            Command::Ask(action) => {
                if self.chosen().next().is_some() && !self.busy() {
                    self.dialog = Some(Dialog::Batch(action));
                }
            }
            Command::Cancel => {
                if self.dialog.is_none() && self.page == Page::Programs {
                    self.program_command(ProgramAction::Clear);
                    return;
                }
                if matches!(self.dialog, Some(Dialog::Display)) {
                    self.display_answer(false);
                } else if self.dialog.is_none() && self.page == Page::Fps && self.fps.picker {
                    self.fps.picker = false;
                    self.offset = 0;
                }
                self.dialog = None;
            }
            Command::Confirm => self.confirm(),
            Command::Step(delta) => {
                self.offset = self.offset.saturating_add_signed(delta as isize);
                self.clamp();
            }
            Command::Interval(t) => {
                if INTERVALS.contains(&t) {
                    self.prefs.interval = t;
                }
            }
            Command::ToggleDark => self.prefs.dark = !self.prefs.dark,
            Command::Pause => self.prefs.pause = !self.prefs.pause,
            Command::ToggleMascot => self.prefs.mascot = !self.prefs.mascot,
            Command::ToggleUpdates => self.prefs.updates = !self.prefs.updates,
            Command::Poke => self.mascot.poke(self.signals()),
            Command::ToggleAutostart => {
                let on = !self.autostart;
                if crate::background::set_autostart(on) {
                    self.autostart = on;
                } else {
                    self.logged("Windows no guardó el inicio automático.".into());
                }
            }
            Command::ToggleAutoFps => self.toggle_auto(),
            Command::Languages
            | Command::Language(_)
            | Command::LanguageTemplate
            | Command::LanguageFile => self.language_command(cmd),
            disk_cmd => self.disk_command(disk_cmd),
        }
    }
    fn toggle_auto(&mut self) {
        let on = !self.auto_fps;
        if crate::background::set_auto_profile(on) {
            self.auto_fps = on;
            // Un juego que ya está abierto también cuenta.
            self.auto_seen = None;
        } else {
            self.logged("No se pudo guardar la preferencia.".into());
        }
    }
    fn program_command(&mut self, action: ProgramAction) {
        use ProgramAction::*;
        match action {
            Export => {
                if self.programs.can_export() {
                    self.dialog = Some(Dialog::ExportApps);
                }
            }
            Spare => {
                let picks = self.programs.spare();
                if !picks.is_empty() {
                    self.dialog = Some(Dialog::Spare(picks));
                }
            }
            Inspect(i) | Cleanup(i) => {
                if let Some(entry) = self.programs.visible(i)
                    && match action {
                        Cleanup(_) => entry.can_clean(),
                        _ => entry.method != programs::Method::Trace,
                    }
                {
                    self.dialog = Some(Dialog::Program(Box::new(entry.clone())));
                }
            }
            Folder(i) => {
                let folder = self.programs.visible(i).and_then(|e| e.folder.as_deref());
                if !folder.is_some_and(|path| {
                    crate::cleanup::fs_guard::directories(path, false).is_ok()
                        && disk::reveal(path, false)
                }) {
                    self.programs.note = Some(("No se pudo abrir la carpeta.", false));
                }
            }
            System => {
                if !Shortcut::Apps.open() {
                    self.programs.note = Some(("Windows no pudo abrir Configuración.", false));
                }
            }
            _ => {
                if !matches!(action, Search | DrivePage(_)) {
                    self.offset = 0;
                }
                self.programs.filter(action);
            }
        }
    }
    fn wake(&self) -> disk::explorer::Notify {
        self.notify.clone()
    }
    fn disk_command(&mut self, cmd: Command) {
        if self.page != Page::Cleanup {
            return;
        }
        let d = &mut self.disk;
        match cmd {
            Command::Disks => {
                self.disks = true;
                self.offset = 0;
                d.refresh();
            }
            Command::DiskPick(letter) => {
                d.pick_drive(letter);
                self.offset = 0;
            }
            Command::DiskScan(which) => {
                let wake = self.notify.clone();
                self.disk.scan(which, wake);
                self.offset = 0;
            }
            Command::DiskCancel => d.cancel(),
            Command::DiskView(view) => {
                if d.report().is_some() && d.view != view {
                    d.view = view;
                    self.offset = 0;
                }
            }
            Command::DiskFilter(filter) => {
                d.set_filter(filter);
                self.offset = 0;
            }
            Command::DiskOpen(id) => {
                d.open(id);
                self.offset = 0;
            }
            Command::DiskUp => {
                d.up();
                self.offset = 0;
            }
            Command::DiskReveal(file) => {
                let target = match file {
                    Some(i) => d
                        .report()
                        .and_then(|r| r.files.get(i))
                        .map(|f| (f.path.clone(), true)),
                    None => d.folder_path().map(|p| (p, false)),
                };
                if let Some((path, select)) = target
                    && !disk::reveal(&path, select)
                {
                    self.logged("Windows no pudo abrir esta ubicación.".into());
                }
            }
            Command::DiskClean(tip) => {
                if d.busy() {
                    return;
                }
                let (bytes, tips) = match tip {
                    None => d.safe_total(),
                    Some(t) if t.safety() == Safety::Safe => {
                        let bytes = d
                            .report()
                            .and_then(|r| r.groups.iter().find(|g| g.tip == t))
                            .map_or(0, |g| g.bytes);
                        (bytes, vec![t])
                    }
                    Some(_) => return,
                };
                if !tips.is_empty() {
                    self.dialog = Some(Dialog::DiskClean(tips, bytes));
                }
            }
            Command::DiskReview(tip) => match tip {
                Tip::Updates => {
                    if !disk::storage_settings() {
                        self.logged("Windows no pudo abrir el Sensor de almacenamiento.".into());
                    }
                }
                Tip::Programs => {
                    let _ = Shortcut::Apps.open();
                }
                _ => {
                    d.review(tip);
                    self.offset = 0;
                }
            },
            Command::DiskToggle(i) => {
                if !d.busy() {
                    d.toggle(i);
                }
            }
            Command::DiskRecycle if !d.busy() && !d.picked.is_empty() => {
                self.dialog = Some(Dialog::DiskRecycle(d.picked.len(), d.picked_bytes()));
            }
            _ => {}
        }
    }
    fn toggle(&mut self, i: usize) {
        if i < self.items().len() && !self.selected.remove(&i) {
            self.selected.insert(i);
        }
    }
    fn confirm(&mut self) {
        match self.dialog.take() {
            Some(Dialog::Played(_) | Dialog::Health | Dialog::Languages(_)) => {}
            Some(Dialog::ExportApps) => {
                if self.page == Page::Programs {
                    self.programs.export();
                }
            }
            Some(Dialog::Program(app)) if self.page == Page::Programs => {
                self.programs.confirmed(*app, self.wake());
            }
            Some(Dialog::Program(_)) => {}
            Some(Dialog::Spare(picks)) => {
                let chosen = picks.into_iter().filter(|pick| pick.on);
                let wake = self.wake();
                self.programs
                    .remove_all(chosen.map(|pick| pick.app).collect(), wake);
            }
            Some(Dialog::Search(_) | Dialog::Details(..)) => {}
            Some(Dialog::Display) => self.display_answer(true),
            Some(Dialog::Turbo(plan, accepted)) => self.confirm_turbo(plan, accepted),
            Some(Dialog::Lag(plan)) => self.confirm_lag(plan),
            Some(Dialog::LagGame(game)) => self.confirm_lag_game(*game),
            Some(Dialog::GraphicsAll(games)) => {
                let wake = self.wake();
                self.library.apply_all(games, wake);
            }
            Some(Dialog::Fps(request)) => match self.fps.start(*request) {
                Ok(()) => {
                    self.monitor.sample();
                    self.measure_session();
                    self.logged("Perfil FPS activado".into());
                    self.offset = 0;
                    if self.fps.trial().is_some() {
                        self.dialog = Some(Dialog::Display);
                    }
                    self.update_apps();
                }
                Err(msg) => {
                    self.fps.note = Some((false, msg.into()));
                }
            },
            Some(Dialog::Startup(entry)) => {
                self.health_due = true;
                let result = entry.apply();
                self.logged(result.1.clone());
                self.notice = None;
                self.optimizer.refresh();
                self.advise();
                self.optimizer.feedback = Some(result);
                self.offset = 0;
            }
            Some(Dialog::Optimize(plan)) => self.commit(plan),
            // Tiene sus propias órdenes: aquí nunca llega.
            Some(Dialog::Sweep(_)) => {}
            Some(Dialog::Graphics(game)) => {
                if self.page != Page::Graphics {
                    return;
                }
                let (ok, message) = match game.commit(self.library.preset, true) {
                    Ok(()) if game.saved() => (true, "Gráficos restaurados."),
                    Ok(()) => (true, "Perfil guardado. Abre el juego para probarlo."),
                    Err(msg) => (false, msg),
                };
                self.library.refresh(self.wake());
                self.library.feedback = Some((ok, message.into()));
                self.logged(message.into());
                self.notice = None;
                self.clamp();
            }
            Some(Dialog::Restore(restore)) => {
                self.health_due = true;
                // Primero el perfil y las prioridades, que bloquean los ajustes.
                if restore.apps > 0 {
                    if self.undo_all() {
                        self.logged("Prioridades y Perfil FPS restaurados".into());
                    } else {
                        self.logged("Quedan prioridades por restaurar.".into());
                    }
                    self.update_apps();
                }
                if !restore.games.is_empty() {
                    let problems = crate::games::restore(&restore.games);
                    let done = problems.is_empty();
                    for problem in problems {
                        self.logged(problem.into());
                    }
                    self.library.refresh(self.wake());
                    self.lag.refresh(self.wake());
                    let msg = if done {
                        "Perfiles de juegos restaurados."
                    } else {
                        "Quedan perfiles de juegos por restaurar."
                    };
                    self.library.feedback = Some((done, msg.into()));
                    self.logged(msg.into());
                }
                for entry in &restore.startup {
                    let (_, message) = entry.apply();
                    self.logged(message);
                }
                if restore.gpus > 0 {
                    let (n, failed) = advice::restore_gpus();
                    self.logged(if failed == 0 {
                        format!("GPU restaurada en {n} juegos")
                    } else {
                        format!("GPU restaurada en {n} juegos · {failed} sin cambios")
                    });
                }
                if !restore.turbo.is_empty() {
                    let wake = self.wake();
                    let plan = crate::turbo::Plan {
                        tweaks: restore.turbo,
                        undo: true,
                    };
                    self.turbo.commit(plan, wake);
                }
                match restore.plan {
                    Some(plan) => self.commit(plan),
                    None => {
                        self.optimizer.refresh();
                        self.advise();
                    }
                }
            }
            Some(Dialog::Gpu(game)) => {
                let result = match game {
                    Some(app) => match advice::prefer_dedicated(&app.path) {
                        Ok(()) => (true, format!("GPU dedicada · {}", app.display_name())),
                        Err(e) => (false, e.into()),
                    },
                    None => match advice::restore_gpus() {
                        (n, 0) => (true, format!("GPU restaurada en {n} juegos")),
                        (n, failed) => (
                            false,
                            format!("GPU restaurada en {n} juegos · {failed} sin cambios"),
                        ),
                    },
                };
                self.logged(result.1.clone());
                self.advise();
                self.optimizer.feedback = Some(result);
            }
            Some(Dialog::Adjust(app, mode)) => {
                match Change::apply(&app, mode) {
                    Ok(change) => {
                        self.changes.push(change);
                        self.logged(format!("{} · {}", mode.label(), app.display_name()));
                    }
                    Err(e) => self.logged(e.into()),
                }
                self.update_apps();
            }
            Some(Dialog::File(i)) => self.toggle(i),
            Some(Dialog::DiskClean(tips, _)) => {
                let wake = self.wake();
                self.disk.clean(tips, wake);
            }
            Some(Dialog::DiskRecycle(..)) => {
                let wake = self.wake();
                self.disk.recycle(wake);
            }
            Some(Dialog::Batch(action)) => {
                let items: Vec<_> = self.chosen().cloned().collect();
                if !items.is_empty() {
                    self.scan(self.saved, Some((action, items)));
                }
            }
            None => {}
        }
    }
}
