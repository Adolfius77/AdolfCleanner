//! Equipo de ejemplo para las pruebas que dibujan la app. Con él, las pantallas
//! salen iguales en cualquier PC y las capturas no enseñan nada de quien las hace.
use crate::{
    boost,
    disk::Drive,
    fps::Screen,
    monitor::{Capacity, HISTORY, Monitor},
    optimize::{
        advice::Facts,
        startup::{self, Entry},
        tests::Simulated,
    },
    process::App,
};
use std::cell::Cell;

thread_local! {
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
}

/// Mientras existe, las lecturas del equipo en este hilo salen del ejemplo.
pub struct Example;
impl Example {
    pub fn start() -> Self {
        ACTIVE.set(true);
        Self
    }
}
impl Drop for Example {
    fn drop(&mut self) {
        ACTIVE.set(false);
    }
}
pub fn active() -> bool {
    ACTIVE.get()
}

/// Una partida con las apps que suelen estar abiertas a la vez.
pub fn apps() -> Option<Vec<App>> {
    let app = |pid, name, megabytes: u64, cpu, game| {
        let mut app = App::sample(pid, name, megabytes << 20, game);
        app.cpu = Some(cpu);
        app
    };
    active().then(|| {
        vec![
            app(11, "chrome.exe", 1330, 2.6, false),
            app(12, "Code.exe", 760, 0.9, false),
            app(13, "Discord.exe", 410, 1.2, false),
            app(14, "EpicGamesLauncher.exe", 260, 0.1, false),
            app(15, "League of Legends.exe", 2150, 18.4, true),
            app(16, "Spotify.exe", 380, 0.6, false),
            app(17, "Steam.exe", 290, 0.2, false),
            app(18, "Telegram.exe", 210, 0.3, false),
        ]
    })
}

pub fn monitor() -> Option<Monitor> {
    let capacity = |used, total| Some(Capacity { used, total });
    active().then(|| {
        let mut monitor = Monitor::default();
        monitor.samples = HISTORY as u64;
        monitor.cpu = Some(27.);
        monitor.memory = capacity(9 << 30, 16 << 30);
        monitor.gpu = Some(46.);
        monitor.gpu_temp = Some(61.);
        monitor.vram = capacity(2600 << 20, 4 << 30);
        monitor.disk = capacity(540 << 30, 931 << 30);
        monitor.drive = "C:".into();
        monitor.cpu_line.extend(minute(27., 9.));
        monitor.mem_line.extend(minute(56.25, 1.5));
        monitor.gpu_line.extend(minute(46., 13.));
        monitor
    })
}
/// Un minuto de lecturas que oscilan y terminan en la actual.
fn minute(now: f32, swing: f32) -> impl Iterator<Item = f32> {
    (0..HISTORY).rev().map(move |ago| {
        let t = ago as f32;
        now + swing * ((t / 5.).sin() + (t / 1.9).sin()) / 2.
    })
}

/// Un Windows recién instalado.
pub fn windows() -> Option<Simulated> {
    active().then(Simulated::default)
}
pub fn startup() -> Option<Vec<Entry>> {
    active().then(startup::tests::sample)
}
pub fn facts() -> Option<Facts> {
    active().then(|| Facts {
        hags: Some(false),
        discord: Some(true),
        ram: Some(16 << 30),
        ..boost::tests::sample().facts.unwrap()
    })
}
pub fn screen() -> Option<Screen> {
    active().then(Screen::sample)
}
pub fn drives() -> Option<Vec<Drive>> {
    let drive = |letter, label: &str, total, free| Drive {
        letter,
        label: label.into(),
        total,
        free,
    };
    active().then(|| {
        vec![
            drive('C', "", 931 << 30, 391 << 30),
            drive('D', "HDD", 1863 << 30, 640 << 30),
        ]
    })
}
