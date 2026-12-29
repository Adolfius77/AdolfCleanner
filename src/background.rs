//! Preferencias de segundo plano: abrir AdolfCleanner al iniciar sesión y
//! activar el Perfil FPS al detectar un juego. Solo se escribe en el perfil del
//! usuario y cada cambio se comprueba leyéndolo de nuevo.
use windows::{
    Win32::{Foundation::*, System::Registry::*},
    core::{HSTRING, PCWSTR, w},
};

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("AdolfCleanner");
const AUTO_FPS: PCWSTR = w!("PerfilAutomatico");
/// Argumento con el que Windows abre la app al iniciar sesión.
pub const TRAY_ARG: &str = "--tray";

pub(crate) fn read_text(path: PCWSTR, name: PCWSTR) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut n = size_of_val(&buf) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            path,
            name,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut n),
        )
    };
    (rc == ERROR_SUCCESS && n >= 2).then(|| String::from_utf16_lossy(&buf[..n as usize / 2 - 1]))
}

/// Comando que se guarda en el inicio de sesión, con la ruta entre comillas.
fn command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let path = exe.to_str()?;
    (exe.is_absolute() && !path.contains('"') && path.len() < 900)
        .then(|| format!("\"{path}\" {TRAY_ARG}"))
}

/// Solo cuenta como activado si apunta a este mismo ejecutable.
pub fn autostart() -> bool {
    read_text(RUN, NAME).is_some_and(|v| Some(v) == command())
}

pub fn set_autostart(on: bool) -> bool {
    let rc = if on {
        let Some(cmd) = command() else {
            return false;
        };
        let wide: Vec<u16> = cmd.encode_utf16().chain([0]).collect();
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                NAME,
                REG_SZ.0,
                Some(wide.as_ptr().cast()),
                (wide.len() * 2) as u32,
            )
        }
    } else {
        match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME) } {
            ERROR_FILE_NOT_FOUND => ERROR_SUCCESS,
            rc => rc,
        }
    };
    rc == ERROR_SUCCESS && autostart() == on
}

pub fn auto_profile() -> bool {
    crate::preferences::read(AUTO_FPS) == Some(1)
}

pub fn set_auto_profile(on: bool) -> bool {
    crate::preferences::write(AUTO_FPS, on.into())
}

/// Nombre del objeto que impide abrir dos copias de la app a la vez.
pub fn instance_name() -> HSTRING {
    HSTRING::from("Local\\AdolfCleanner.Instance")
}
