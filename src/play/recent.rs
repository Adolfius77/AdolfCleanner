//! Cuándo se jugó por última vez a cada juego abierto con «Jugar», para
//! mostrar primero los recientes. Solo se guarda la fecha, en
//! `HKCU\Software\Pulso\Jugados`.
use windows::{
    Win32::{Foundation::ERROR_SUCCESS, System::Registry::*},
    core::{HSTRING, w},
};

const KEY: windows::core::PCWSTR = w!("Software\\Pulso\\Jugados");
const DAY: u64 = 86_400;

/// Segundos desde 1970 según el reloj del equipo.
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Nombre del valor: tienda y juego, sin caracteres de control.
fn value_name(store: &str, game: &str) -> HSTRING {
    let name: String = format!("{store}:{game}")
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect();
    HSTRING::from(name)
}

pub fn record(store: &str, game: &str, when: u64) {
    // Las pruebas no escriben en el registro del usuario.
    if cfg!(test) {
        return;
    }
    unsafe {
        let _ = RegSetKeyValueW(
            HKEY_CURRENT_USER,
            KEY,
            &value_name(store, game),
            REG_QWORD.0,
            Some((&raw const when).cast()),
            8,
        );
    }
}

pub fn recall(store: &str, game: &str) -> u64 {
    if cfg!(test) {
        return 0;
    }
    let mut value = 0u64;
    let mut size = 8u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            KEY,
            &value_name(store, game),
            RRF_RT_REG_QWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
    };
    if status == ERROR_SUCCESS && size == 8 {
        value
    } else {
        0
    }
}

/// «Jugado hoy», «Jugado ayer», «Jugado hace 5 días»… o nada si no consta.
pub fn label(last: u64, now: u64) -> Option<String> {
    if last == 0 || last > now + DAY {
        return None;
    }
    let days = now.saturating_sub(last) / DAY;
    Some(match days {
        0 => "Jugado hoy".into(),
        1 => "Jugado ayer".into(),
        2..60 => format!("Jugado hace {days} días"),
        60..730 => format!("Jugado hace {} meses", days / 30),
        _ => format!("Jugado hace {} años", days / 365),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_count_whole_days() {
        let now = 1_800_000_000;
        assert_eq!(label(0, now), None);
        assert_eq!(label(now - 3600, now).as_deref(), Some("Jugado hoy"));
        assert_eq!(label(now - DAY - 5, now).as_deref(), Some("Jugado ayer"));
        assert_eq!(
            label(now - 5 * DAY, now).as_deref(),
            Some("Jugado hace 5 días")
        );
        assert_eq!(
            label(now - 95 * DAY, now).as_deref(),
            Some("Jugado hace 3 meses")
        );
        assert_eq!(
            label(now - 900 * DAY, now).as_deref(),
            Some("Jugado hace 2 años")
        );
        assert_eq!(label(now + 10 * DAY, now), None);
    }
}
