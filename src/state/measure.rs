//! Órdenes del medidor de FPS: elegir qué medir, mirar el equipo mientras tanto
//! y acompañar una partida.
use super::*;
use crate::{
    meter::{Length, Target, setup},
    turbo::elevate,
};

/// Cada cuánto se mira el equipo durante una medición corta y en una partida.
const WATCH: Duration = Duration::from_secs(1);
const WATCH_SESSION: Duration = Duration::from_secs(4);
/// Parte del procesador a partir de la que una app abierta quita FPS.
const HOG: f32 = 6.;

impl State {
    /// Apps que se pueden medir, primero los juegos y las más pesadas.
    pub fn measurable(&self) -> Vec<&App> {
        let mut apps: Vec<_> = self.apps.iter().collect();
        apps.sort_by_key(|a| (!a.game, std::cmp::Reverse(a.ram)));
        apps
    }
    /// Nombre del juego en la biblioteca. Muchos ejecutables no lo dicen.
    pub fn title(&self, app: &App) -> String {
        self.installed
            .iter()
            .find(|g| app.game && g.owns(&app.path))
            .map_or_else(|| app.display_name(), |g| g.name.clone())
    }
    pub(super) fn meter_command(&mut self, cmd: Command) {
        match cmd {
            Command::Measure(id) if self.page == Page::Meter => {
                if let Some(app) = self.apps.iter().find(|a| a.id == id).cloned() {
                    let boosted = self.game().is_some_and(|g| g.app.id == id);
                    self.measure(&app, Length::Timed, boosted);
                }
            }
            Command::StopMeter => self.meter.stop(),
            _ => {}
        }
    }
    fn measure(&mut self, app: &App, length: Length, boosted: bool) {
        let target = Target {
            pid: app.id.pid,
            name: self.title(app),
            exe: app.name.clone(),
        };
        if !self.turbo.loaded() {
            self.refresh_plan();
        }
        let setup = setup::Setup {
            boosted,
            ..Default::default()
        };
        let wake = self.wake();
        self.meter.start(target, length, setup, wake);
    }
    /// Con qué ajustes se está jugando ahora mismo.
    fn setup(&self) -> setup::Setup {
        let facts = self.boost.facts.as_ref();
        let name = self.meter.target.as_ref().map_or("", |t| t.name.as_str());
        let mut games = self.library.games.iter();
        let graphics = games.any(|g| g.saved() && g.name.eq_ignore_ascii_case(name));
        let rows = &self.turbo.rows;
        setup::Setup {
            boosted: self.meter.boosted(),
            screen: advice::screen(),
            driver: facts.and_then(|f| f.nvidia),
            windows: facts.map(|f| (f.build, f.revision)),
            tweaks: (!rows.is_empty()).then(|| setup::active(rows, graphics)),
        }
    }
    /// App abierta que más procesador gastó durante la medición.
    fn hog(&self) -> Option<(String, u32)> {
        let measured = self.meter.target.as_ref().map(|t| t.pid);
        let others = self.apps.iter().filter(|a| Some(a.id.pid) != measured);
        let busy = others.filter_map(|a| Some((a, a.cpu.filter(|cpu| *cpu >= HOG)?)));
        let (app, cpu) = busy.max_by(|a, b| a.1.total_cmp(&b.1))?;
        Some((app.display_name(), cpu.round() as u32))
    }
    /// Mide la partida entera si se puede hacer sin pedir permiso a Windows.
    pub(super) fn measure_session(&mut self) {
        let game = self.fps.active.as_ref().and_then(|run| run.game());
        if let Some(app) = game.map(|c| c.app.clone())
            && !self.meter.active()
            && elevate::elevated()
        {
            self.measure(&app, Length::Session, true);
        }
    }
    pub(super) fn poll_meter(&mut self) -> bool {
        if !self.meter.active() {
            return false;
        }
        let session = self.meter.session();
        let before = self.meter.recording();
        let changed = self.meter.tick(crate::meter::foreground());
        if self.meter.recording() {
            let every = if session { WATCH_SESSION } else { WATCH };
            if !before {
                // Desde aquí se cuenta el procesador que gasta cada app.
                self.update_apps();
            }
            if !before || self.watched_game.elapsed() >= every {
                self.watched_game = Instant::now();
                self.monitor.sample();
                let setup = self.setup();
                self.meter.observe(&self.monitor, setup);
            }
        }
        if !self.meter.active() && !session && self.meter.report.is_some() {
            self.update_apps();
            let hog = self.hog();
            if let Some(report) = &mut self.meter.report {
                report.hog = hog;
                let line = format!("{} · {:.0} FPS de media", report.name, report.stats.average);
                self.logged(line);
            }
        }
        changed && matches!(self.page, Page::Meter | Page::Fps)
    }
}
