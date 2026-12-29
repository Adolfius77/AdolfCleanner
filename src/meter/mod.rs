//! Medidor de FPS reales. Cuenta los fotogramas que el juego enseña, los resume
//! en la media y el 1 % más lento, dice qué frena el juego y recuerda con qué
//! ajustes se midió, para saber qué cambió entre una medición y otra.
mod frames;
mod limit;
pub mod link;
pub mod records;
pub mod setup;
mod trace;

use crate::{monitor::Monitor, turbo::elevate};
pub use frames::Stats;
use limit::{Limit, Load};
use records::{Comparison, Game, Record};
use setup::Setup;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    time::{Duration, Instant},
};

/// Duración de una medición manual, contando solo el tiempo dentro del juego.
pub const LENGTH: Duration = Duration::from_secs(30);
/// Tras volver al juego se dejan pasar unos segundos para que se estabilice.
const SETTLE: Duration = Duration::from_secs(3);
/// Sin fotogramas durante este tiempo, el juego no se puede medir.
const SILENCE: Duration = Duration::from_secs(12);
/// Tiempo para volver al juego antes de cancelar.
const PATIENCE: Duration = Duration::from_secs(180);
/// Con menos tiempo que este, una medición interrumpida no vale.
const ENOUGH: Duration = Duration::from_secs(10);
/// Tramo que resume la cifra en directo.
const LIVE_MS: f32 = 2000.;
/// Puntos de la línea que se dibuja al terminar.
pub const POINTS: usize = 60;
/// Unas ocho horas a 240 FPS. Más datos indican un error.
const MAX_FRAMES: usize = 7_000_000;
const MAX_QUEUE: usize = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Denied,
    Cancelled,
    Unavailable,
    /// El juego se cerró antes de tener datos suficientes.
    Closed,
    /// El usuario no volvió al juego.
    Away,
    /// El juego no anuncia sus fotogramas a Windows.
    Silent,
}
impl Failure {
    pub fn text(self) -> &'static str {
        match self {
            Self::Denied => "Windows no dio permiso para medir.",
            Self::Cancelled => "Cancelaste el permiso. Sin él Windows no deja contar fotogramas.",
            Self::Unavailable => "Windows no pudo iniciar la medición. Inténtalo de nuevo.",
            Self::Closed => "El juego se cerró antes de terminar la medición.",
            Self::Away => "No volviste al juego a tiempo. Pulsa Medir cuando quieras.",
            Self::Silent => "Este juego no deja contar sus fotogramas.",
        }
    }
}

/// Duraciones de fotogramas que pasan de la escucha a la interfaz.
#[derive(Default)]
pub struct Sink {
    frames: Mutex<Vec<f32>>,
    closed: AtomicBool,
}
impl Sink {
    fn push(&self, ms: f32) {
        if let Ok(mut frames) = self.frames.lock()
            && frames.len() < MAX_QUEUE
        {
            frames.push(ms);
        }
    }
    fn take(&self) -> Vec<f32> {
        self.frames
            .lock()
            .map(|mut frames| std::mem::take(&mut *frames))
            .unwrap_or_default()
    }
    fn close(&self) {
        self.closed.store(true, Ordering::Release);
    }
    fn closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }
    /// Solo queda quien escribe: ya nadie va a leer los datos.
    fn abandoned(self: &Arc<Self>) -> bool {
        Arc::strong_count(self) == 1
    }
}

/// Escucha en marcha, propia o de la copia con permisos.
struct Feed {
    sink: Arc<Sink>,
    _own: Option<trace::Trace>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub pid: u32,
    pub name: String,
    pub exe: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    /// Medición manual de [`LENGTH`].
    Timed,
    /// Toda la partida con el Perfil FPS.
    Session,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Idle,
    /// Esperando el permiso de Windows.
    Starting,
    /// A la espera de que el juego esté delante.
    Waiting(Instant),
    Recording,
}

/// Resultado de una medición terminada.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub name: String,
    pub stats: Stats,
    /// FPS a lo largo de la medición, para la línea.
    pub line: Vec<f32>,
    pub setup: Setup,
    /// Lo que no deja pasar de esos FPS, si se pudo saber.
    pub limit: Option<Limit>,
    /// Frente a lo último que se midió con otros ajustes.
    pub compared: Option<Comparison>,
    /// App abierta que más procesador gastaba y cuánto, en porcentaje.
    pub hog: Option<(String, u32)>,
}
impl Report {
    pub fn gain(&self) -> Option<i32> {
        self.compared.as_ref().map(Comparison::gain)
    }
    /// Qué hacer para ganar FPS, en una frase.
    pub fn advice(&self) -> Option<String> {
        let limit = self.limit?;
        Some(match (&self.hog, limit) {
            (Some((name, share)), Limit::Processor) => {
                format!("{name} gasta el {share} % del procesador. Ciérralo antes de jugar.")
            }
            _ => limit.text(),
        })
    }
}

pub struct Meter {
    pub phase: Phase,
    pub target: Option<Target>,
    pub live: Option<Stats>,
    pub report: Option<Report>,
    pub games: Vec<Game>,
    pub feedback: Option<(bool, String)>,
    length: Length,
    setup: Setup,
    load: Load,
    frames: Vec<f32>,
    recorded: f64,
    settled: Option<Instant>,
    starting: Option<Receiver<Result<Feed, Failure>>>,
    feed: Option<Feed>,
}
impl Default for Meter {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            target: None,
            live: None,
            report: None,
            games: vec![],
            feedback: None,
            length: Length::Timed,
            setup: Setup::default(),
            load: Load::default(),
            frames: vec![],
            recorded: 0.,
            settled: None,
            starting: None,
            feed: None,
        }
    }
}

impl Meter {
    /// Medidor con las mediciones guardadas en este equipo.
    pub fn load() -> Self {
        Self {
            games: records::load(),
            ..Default::default()
        }
    }
    pub fn active(&self) -> bool {
        self.phase != Phase::Idle
    }
    pub fn recording(&self) -> bool {
        self.phase == Phase::Recording
    }
    /// Se mide a la vez que el Perfil FPS.
    pub fn boosted(&self) -> bool {
        self.setup.boosted
    }
    /// Anota cómo está el equipo mientras se juega.
    pub fn observe(&mut self, monitor: &Monitor, setup: Setup) {
        if self.recording() {
            self.load.add(monitor);
            self.setup = setup;
        }
    }
    /// La medición en marcha acompaña a una partida.
    pub fn session(&self) -> bool {
        self.active() && self.length == Length::Session
    }
    /// Parte completada de una medición manual, entre 0 y 1.
    pub fn progress(&self) -> f32 {
        (self.recorded / LENGTH.as_millis() as f64).clamp(0., 1.) as f32
    }
    pub fn left(&self) -> u64 {
        (LENGTH.as_secs_f64() - self.recorded / 1000.)
            .max(0.)
            .ceil() as u64
    }
    /// Línea en directo de lo medido hasta ahora.
    pub fn line(&self) -> Vec<f32> {
        frames::series(frames::tail(&self.frames, 60_000.), POINTS)
    }

    pub fn start(
        &mut self,
        target: Target,
        length: Length,
        setup: Setup,
        notify: crate::disk::explorer::Notify,
    ) {
        if self.active() || cfg!(test) {
            return;
        }
        self.reset(target, length, setup);
        let pid = self.target.as_ref().map_or(0, |t| t.pid);
        let (tx, rx) = mpsc::channel();
        self.starting = Some(rx);
        std::thread::spawn(move || {
            let sink = Arc::new(Sink::default());
            let opened = if elevate::elevated() {
                trace::Trace::start(pid, sink.clone()).map(Some)
            } else {
                link::open(pid, &sink).map(|()| None)
            };
            let _ = tx.send(opened.map(|own| Feed { sink, _own: own }));
            if let Some(wake) = notify {
                wake();
            }
        });
    }
    fn reset(&mut self, target: Target, length: Length, setup: Setup) {
        self.stop();
        self.report = None;
        self.feedback = None;
        self.target = Some(target);
        self.length = length;
        self.setup = setup;
        self.load = Load::default();
        self.phase = Phase::Starting;
    }
    /// Termina sin guardar nada.
    pub fn stop(&mut self) {
        self.phase = Phase::Idle;
        self.starting = None;
        self.feed = None;
        self.live = None;
        self.settled = None;
        self.recorded = 0.;
        self.frames = vec![];
    }
    fn fail(&mut self, failure: Failure) {
        // Una partida sin medición sigue siendo una partida normal.
        if self.length == Length::Timed {
            self.feedback = Some((false, failure.text().into()));
        }
        self.stop();
    }

    /// Avanza la medición. `front` es el proceso de la ventana en primer plano.
    /// Devuelve si hay algo nuevo que dibujar.
    pub fn tick(&mut self, front: Option<u32>) -> bool {
        if let Some(job) = &self.starting {
            match job.try_recv() {
                Err(TryRecvError::Empty) => return false,
                Ok(Ok(feed)) => {
                    self.starting = None;
                    self.feed = Some(feed);
                    self.phase = Phase::Waiting(Instant::now());
                }
                Ok(Err(failure)) => self.fail(failure),
                Err(TryRecvError::Disconnected) => self.fail(Failure::Unavailable),
            }
            return true;
        }
        let Some(feed) = &self.feed else {
            return false;
        };
        let (fresh, closed) = (feed.sink.take(), feed.sink.closed());
        let inside = front.is_some() && front == self.target.as_ref().map(|t| t.pid);
        self.receive(&fresh, inside, Instant::now());
        if closed && self.active() {
            self.close();
        }
        !fresh.is_empty() || closed || !self.active()
    }

    fn receive(&mut self, fresh: &[f32], inside: bool, now: Instant) {
        match self.phase {
            Phase::Waiting(since) if !inside => {
                self.settled = None;
                if self.length == Length::Timed && now.duration_since(since) > PATIENCE {
                    self.fail(Failure::Away);
                }
            }
            Phase::Waiting(_) => {
                let waited = now.duration_since(*self.settled.get_or_insert(now));
                if waited >= SETTLE && !fresh.is_empty() {
                    self.phase = Phase::Recording;
                } else if waited > SILENCE {
                    self.fail(Failure::Silent);
                }
            }
            // Fuera del juego los fotogramas no representan la partida.
            Phase::Recording if inside && self.frames.len() < MAX_FRAMES => {
                self.recorded += fresh.iter().map(|&ms| f64::from(ms)).sum::<f64>();
                self.frames.extend(fresh);
                self.live = Stats::of(frames::tail(&self.frames, LIVE_MS))
                    .or_else(|| Stats::of(&self.frames));
                let done = self.recorded >= LENGTH.as_millis() as f64;
                if self.length == Length::Timed && done {
                    self.finish();
                }
            }
            _ => {}
        }
    }
    fn close(&mut self) {
        if self.recorded >= ENOUGH.as_millis() as f64 {
            self.finish();
        } else {
            self.fail(Failure::Closed);
        }
    }

    /// Cierra la medición de una partida y devuelve su resumen.
    pub fn end_session(&mut self) -> Option<Report> {
        if self.session() && self.recorded >= ENOUGH.as_millis() as f64 {
            self.finish();
        } else if self.session() {
            self.stop();
        }
        // La medición pudo terminar sola al cerrarse el juego.
        (self.length == Length::Session)
            .then(|| self.report.clone())
            .flatten()
    }

    fn finish(&mut self) {
        let result = Stats::of(&self.frames).zip(self.target.clone());
        let line = frames::series(&self.frames, POINTS);
        let steady = frames::steady(&self.frames);
        self.stop();
        let Some((stats, target)) = result else {
            return;
        };
        let setup = self.setup.clone();
        let hz = setup.screen.map(|(_, _, hz)| hz);
        let limit = self.load.limit(stats.average, stats.low, steady, hz);
        let record = Record {
            stats,
            when: crate::play::recent::now(),
            limit,
            setup: setup.clone(),
        };
        records::add(&mut self.games, &target.exe, &target.name, record);
        self.report = Some(Report {
            name: target.name,
            stats,
            line,
            setup,
            limit,
            compared: self.games.first().and_then(Game::compare),
            hog: None,
        });
    }
}

/// Proceso de la ventana que está delante.
pub fn foreground() -> Option<u32> {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0;
    unsafe {
        let window = GetForegroundWindow();
        if !window.is_invalid() {
            GetWindowThreadProcessId(window, Some(&mut pid));
        }
    }
    (pid != 0).then_some(pid)
}

#[cfg(test)]
impl Meter {
    /// Medición de ejemplo para las capturas de la interfaz.
    pub fn sample(phase: Phase) -> Self {
        let wave = |base: f32| -> Vec<f32> {
            (0..3000)
                .map(|i| {
                    base * (1. + 0.22 * (i as f32 / 90.).sin())
                        + f32::from(u8::from(i % 97 == 0)) * 9.
                })
                .collect()
        };
        let mut meter = Self::default();
        let target = |name: &str, exe: &str| Target {
            pid: 1,
            name: name.into(),
            exe: exe.into(),
        };
        let setup = |boosted: bool, height: u32, tweaks: &[&'static str]| Setup {
            boosted,
            screen: Some((height * 16 / 9, height, 144)),
            driver: Some(59_186),
            windows: Some((26_100, 7462)),
            tweaks: Some(tweaks.to_vec()),
        };
        let league = setup(true, 1080, &["nv-power", "nv-queue"]);
        for (name, exe, ms, setup, limit) in [
            ("Minecraft", "javaw.exe", 14., setup(false, 1440, &[]), None),
            (
                "Minecraft",
                "javaw.exe",
                13.8,
                setup(false, 1440, &["nv-queue"]),
                Some(Limit::Processor),
            ),
            (
                "Deadlock",
                "deadlock.exe",
                17.5,
                setup(false, 1440, &[]),
                Some(Limit::Graphics),
            ),
            (
                "Deadlock",
                "deadlock.exe",
                18.9,
                setup(false, 1440, &["gpu-hags"]),
                None,
            ),
            (
                "League of Legends",
                "league of legends.exe",
                9.4,
                setup(false, 1440, &[]),
                None,
            ),
            (
                "League of Legends",
                "league of legends.exe",
                6.9,
                league.clone(),
                Some(Limit::Graphics),
            ),
        ] {
            meter.reset(target(name, exe), Length::Timed, setup);
            meter.frames = wave(ms);
            meter.finish();
            if let Some(report) = &mut meter.report {
                report.limit = limit;
            }
        }
        if phase != Phase::Idle {
            meter.reset(
                target("League of Legends", "league of legends.exe"),
                Length::Timed,
                league,
            );
            meter.phase = phase;
            if phase == Phase::Recording {
                meter.receive(&wave(6.9)[..2600], true, Instant::now());
            }
        }
        meter
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waiting(length: Length) -> (Meter, Instant) {
        let now = Instant::now();
        let mut m = Meter::default();
        m.reset(
            Target {
                pid: 7,
                name: "Juego".into(),
                exe: "Juego.exe".into(),
            },
            length,
            Setup::default(),
        );
        m.phase = Phase::Waiting(now);
        (m, now)
    }

    #[test]
    fn records_only_inside_the_game() {
        let (mut m, now) = waiting(Length::Timed);
        let second = Duration::from_secs(1);
        let frames = [10.; 100];
        m.receive(&frames, false, now);
        assert!(matches!(m.phase, Phase::Waiting(_)));
        // Al volver se descartan los primeros segundos.
        m.receive(&frames, true, now + second);
        assert!(matches!(m.phase, Phase::Waiting(_)));
        m.receive(&frames, true, now + second * 5);
        assert_eq!(m.phase, Phase::Recording);
        for i in 0..29 {
            m.receive(&frames, true, now + second * (6 + i));
            m.receive(&[200.; 50], false, now + second * (6 + i));
        }
        assert!(m.active() && m.left() == 1);
        assert!((m.live.unwrap().average - 100.).abs() < 0.1);
        m.receive(&frames, true, now + second * 40);
        assert!(!m.active());
        let report = m.report.clone().unwrap();
        assert!((report.stats.average - 100.).abs() < 0.1 && report.gain().is_none());
        assert_eq!(m.games[0].records.len(), 1);
    }

    #[test]
    fn gives_up_with_a_reason() {
        let (mut m, now) = waiting(Length::Timed);
        m.receive(&[], false, now + PATIENCE + SETTLE);
        assert_eq!(m.feedback.as_ref().unwrap().1, Failure::Away.text());
        let (mut m, now) = waiting(Length::Timed);
        m.receive(&[], true, now);
        m.receive(&[], true, now + SILENCE + SETTLE);
        assert_eq!(m.feedback.as_ref().unwrap().1, Failure::Silent.text());
        assert!(!m.active());
        // En una partida no se molesta con un aviso.
        let (mut m, now) = waiting(Length::Session);
        m.receive(&[], false, now + PATIENCE * 9);
        assert!(m.active());
        m.close();
        assert!(!m.active() && m.feedback.is_none() && m.end_session().is_none());
    }

    #[test]
    fn a_closed_game_keeps_a_long_measure() {
        let (mut m, now) = waiting(Length::Session);
        m.phase = Phase::Recording;
        m.receive(&[8.; 2000], true, now);
        assert!(m.session());
        // El juego se cierra antes de que termine el perfil.
        m.close();
        assert!(!m.active());
        assert!((m.end_session().unwrap().stats.average - 125.).abs() < 0.1);
    }

    #[test]
    fn the_report_tells_what_changed() {
        let mut m = Meter::sample(Phase::Idle);
        let report = m.report.as_mut().unwrap();
        assert!(report.setup.boosted);
        assert!(report.gain().is_some_and(|g| (30..45).contains(&g)));
        assert_eq!(report.compared.as_ref().unwrap().changes.len(), 4);
        assert_eq!(m.games.len(), 3);
        // Si frena el procesador, se nombra a la app que más gasta.
        report.hog = Some(("Chrome".into(), 18));
        assert!(!report.advice().unwrap().contains("Chrome"));
        report.limit = Some(Limit::Processor);
        assert!(report.advice().unwrap().contains("Chrome"));
        report.limit = None;
        assert_eq!(report.advice(), None);
    }

    #[test]
    fn the_pc_is_only_watched_while_recording() {
        let (mut m, now) = waiting(Length::Timed);
        let setup = Setup {
            screen: Some((1920, 1080, 60)),
            ..Default::default()
        };
        m.observe(&Monitor::default(), setup.clone());
        assert_eq!(m.setup, Setup::default());
        m.phase = Phase::Recording;
        m.receive(&[8.; 100], true, now);
        m.observe(&Monitor::default(), setup.clone());
        assert_eq!(m.setup, setup);
    }
}
