#![windows_subsystem = "windows"]

mod background;
mod batch;
mod boost;
mod cleanup;
mod diagnostic;
mod disk;
#[cfg(test)]
mod example;
mod fps;
mod games;
mod gpu;
mod health;
mod i18n;
mod journal;
mod lag;
mod launcher;
mod logo;
mod mascot;
mod meter;
mod monitor;
mod optimize;
mod play;
mod preferences;
mod process;
mod programs;
mod state;
mod sweep;
mod turbo;
mod ui;
mod window;

use windows::{
    Win32::UI::WindowsAndMessaging::*,
    core::{HSTRING, w},
};

fn main() {
    // Copia con permisos de administrador: hace su encargo sin abrir ventana.
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let Some(code) = turbo::elevate::serve(&args).or_else(|| meter::link::serve(&args)) {
        std::process::exit(code);
    }
    i18n::load();
    if let Err(error) = window::run() {
        let msg = HSTRING::from(
            i18n::tr(&format!("No se pudo iniciar AdolfCleanner.\n{error}")).as_ref(),
        );
        unsafe {
            MessageBoxW(None, &msg, w!("AdolfCleanner"), MB_OK | MB_ICONERROR);
        }
    }
}
