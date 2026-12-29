//! Perfiles por juego: recuerda qué apps pusiste en segundo plano con cada
//! juego para proponer la misma selección la próxima vez. Solo se guardan
//! nombres de ejecutables en `HKCU\Software\Pulso\PerfilesJuego`.
use crate::process::{App, Id};
use windows::{
    Win32::{Foundation::ERROR_SUCCESS, System::Registry::*},
    core::{HSTRING, w},
};

const KEY: windows::core::PCWSTR = w!("Software\\Pulso\\PerfilesJuego");
const SEP: char = '|';
/// Igual que el máximo de apps sugeridas en segundo plano.
const MAX_APPS: usize = 10;

/// Nombre de ejecutable válido como clave o elemento: sin rutas ni separadores.
fn valid(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 80
        && name.ends_with(".exe")
        && !name.contains(['\\', '/', ':', SEP])
}

/// Valor que se guarda: los ejecutables de segundo plano, en minúsculas.
fn encode(background: &[App]) -> String {
    let mut names: Vec<String> = background
        .iter()
        .map(|a| a.name.to_lowercase())
        .filter(|n| valid(n))
        .collect();
    names.sort();
    names.dedup();
    names.truncate(MAX_APPS);
    names.join(&SEP.to_string())
}

fn decode(value: &str) -> Vec<String> {
    value
        .split(SEP)
        .filter(|n| valid(n))
        .take(MAX_APPS)
        .map(str::to_owned)
        .collect()
}

/// Guarda la selección usada con `game`. Un fallo no impide jugar.
pub fn remember(game: &App, background: &[App]) {
    let name = game.name.to_lowercase();
    // Las pruebas no escriben en el registro del usuario.
    if cfg!(test) || !valid(&name) {
        return;
    }
    let value: Vec<u16> = encode(background).encode_utf16().chain([0]).collect();
    unsafe {
        let _ = RegSetKeyValueW(
            HKEY_CURRENT_USER,
            KEY,
            &HSTRING::from(name),
            REG_SZ.0,
            Some(value.as_ptr().cast()),
            (value.len() * 2) as u32,
        );
    }
}

/// Ejecutables guardados para `game`, si ya se jugó con un perfil.
pub(crate) fn recall(game: &App) -> Option<Vec<String>> {
    let name = game.name.to_lowercase();
    if cfg!(test) || !valid(&name) {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            KEY,
            &HSTRING::from(name),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let len = (size as usize / 2).saturating_sub(1).min(buf.len());
    Some(decode(&String::from_utf16_lossy(&buf[..len])))
}

/// Apps abiertas ahora que coinciden con la selección guardada.
pub(crate) fn pick(saved: &[String], apps: &[App], game: Id) -> Vec<Id> {
    apps.iter()
        .filter(|a| a.id != game && a.normal() && saved.contains(&a.name.to_lowercase()))
        .map(|a| a.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_executable_names_are_kept() {
        assert_eq!(
            decode("chrome.exe|..\\evil.exe|c:\\x.exe|notes.txt||spotify.exe"),
            ["chrome.exe", "spotify.exe"]
        );
        assert!(decode("").is_empty());
        assert!(!valid("a|b.exe"));
    }

    #[test]
    fn saved_apps_are_matched_by_name_without_the_game() {
        let apps = [
            App::sample(1, "Game.exe", 4 << 30, true),
            App::sample(2, "Chrome.exe", 1 << 30, false),
            App::sample(3, "Notion.exe", 1 << 30, false),
        ];
        let saved = decode(&encode(&apps[..2]));
        assert_eq!(pick(&saved, &apps, apps[0].id), [apps[1].id]);
    }
}
