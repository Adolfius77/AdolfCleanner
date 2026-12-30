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
mod release;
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

#[cfg(test)]
mod tests {
    /// Al publicar, la versión se lee de Cargo.toml. Si otro archivo dijera otra,
    /// la descarga mostraría un número y su página otro.
    #[test]
    fn every_file_has_the_same_version() {
        const VERSION: &str = env!("CARGO_PKG_VERSION");
        let commas = VERSION.replace('.', ",");
        for line in [
            format!("FILEVERSION {commas},0"),
            format!("PRODUCTVERSION {commas},0"),
            format!(r#""FileVersion", "{VERSION}\0""#),
            format!(r#""ProductVersion", "{VERSION}\0""#),
        ] {
            let found = include_str!("../assets/pulso.rc").contains(&line);
            assert!(found, "Falta en pulso.rc: {line}");
        }
        let identity = format!(r#"version="{VERSION}.0""#);
        assert!(include_str!("../assets/pulso.manifest").contains(&identity));

        let changes = include_str!("../CHANGELOG.md").split("\n## ").nth(1);
        let latest = changes.expect("CHANGELOG.md está vacío");
        assert!(
            latest.starts_with(VERSION),
            "Falta la {VERSION} en CHANGELOG.md"
        );
        assert!(latest.contains("**In English:**"), "Falta en inglés");
    }
}
