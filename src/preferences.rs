//! Preferencias locales de la interfaz. La ventana persiste únicamente
//! las opciones que cambió el usuario en el último evento.
use windows::{
    Win32::{Foundation::ERROR_SUCCESS, System::Registry::*},
    core::{PCWSTR, w},
};

const KEY: PCWSTR = w!("Software\\Pulso");
const DARK: PCWSTR = w!("ModoOscuro");
const PAUSE: PCWSTR = w!("PausarAlMinimizar");
const SAMPLE: PCWSTR = w!("IntervaloMs");
const MASCOT: PCWSTR = w!("Mascota");
const HD: PCWSTR = w!("JugarA1080");
const UPDATES: PCWSTR = w!("AvisarVersiones");
const PLACE: PCWSTR = w!("Ventana");
pub const INTERVALS: [u64; 3] = [500, 1000, 2000];

pub fn read(name: PCWSTR) -> Option<u32> {
    #[cfg(test)]
    if crate::example::active() {
        return None;
    }
    let mut value = 0u32;
    let mut size = 4u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            KEY,
            name,
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
    };
    (status == ERROR_SUCCESS && size == 4).then_some(value)
}

pub fn write(name: PCWSTR, value: u32) -> bool {
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            KEY,
            name,
            REG_DWORD.0,
            Some((&raw const value).cast()),
            4,
        )
    };
    status == ERROR_SUCCESS && read(name) == Some(value)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preferences {
    pub dark: bool,
    pub pause: bool,
    pub interval: u64,
    /// Adi aparece en Resumen y en las pantallas vacías.
    pub mascot: bool,
    /// Jugar baja la pantalla a 1080p antes de abrir el juego.
    pub hd: bool,
    /// Mirar una vez al día si hay una versión más nueva de la app.
    pub updates: bool,
}
impl Preferences {
    pub fn load() -> Self {
        Self::from_values([DARK, PAUSE, SAMPLE, MASCOT, HD, UPDATES].map(read))
    }
    fn from_values([dark, pause, interval, mascot, hd, updates]: [Option<u32>; 6]) -> Self {
        Self {
            dark: dark == Some(1),
            pause: pause != Some(0),
            interval: interval
                .map(u64::from)
                .filter(|n| INTERVALS.contains(n))
                .unwrap_or(1000),
            mascot: mascot != Some(0),
            hd: hd == Some(1),
            updates: updates != Some(0),
        }
    }
    pub fn save_changes(self, previous: Self) -> bool {
        let mut ok = true;
        if self.dark != previous.dark {
            ok &= write(DARK, self.dark.into());
        }
        if self.pause != previous.pause {
            ok &= write(PAUSE, self.pause.into());
        }
        if self.interval != previous.interval {
            ok &= write(SAMPLE, self.interval as u32);
        }
        if self.mascot != previous.mascot {
            ok &= write(MASCOT, self.mascot.into());
        }
        if self.hd != previous.hd {
            ok &= write(HD, self.hd.into());
        }
        if self.updates != previous.updates {
            ok &= write(UPDATES, self.updates.into());
        }
        ok
    }
}

/// Posición y tamaño de la ventana al cerrarla, en píxeles de pantalla.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub maximized: bool,
}
impl Placement {
    /// Tamaño razonable: al menos el mínimo de la ventana y sin cifras absurdas.
    fn usable(self) -> bool {
        let (w, h) = (self.right - self.left, self.bottom - self.top);
        (800..=16_000).contains(&w)
            && (560..=16_000).contains(&h)
            && self.left.abs() < 40_000
            && self.top.abs() < 40_000
    }
    fn encode(self) -> [u8; 20] {
        let mut out = [0u8; 20];
        for (i, v) in [
            self.left,
            self.top,
            self.right,
            self.bottom,
            self.maximized.into(),
        ]
        .into_iter()
        .enumerate()
        {
            out[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        out
    }
    fn decode(bytes: [u8; 20]) -> Option<Self> {
        let v =
            |i: usize| i32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap_or_default());
        Some(Self {
            left: v(0),
            top: v(1),
            right: v(2),
            bottom: v(3),
            maximized: v(4) == 1,
        })
        .filter(|p| p.usable())
    }
    pub fn load() -> Option<Self> {
        let mut bytes = [0u8; 20];
        let mut size = 20u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                KEY,
                PLACE,
                RRF_RT_REG_BINARY,
                None,
                Some(bytes.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        (status == ERROR_SUCCESS && size == 20)
            .then(|| Self::decode(bytes))
            .flatten()
    }
    pub fn save(self) {
        if !self.usable() {
            return;
        }
        let bytes = self.encode();
        unsafe {
            let _ = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                KEY,
                PLACE,
                REG_BINARY.0,
                Some(bytes.as_ptr().cast()),
                20,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_placement_round_trip() {
        let p = Placement {
            left: -1600,
            top: 40,
            right: -200,
            bottom: 1000,
            maximized: true,
        };
        assert_eq!(Placement::decode(p.encode()), Some(p));
        let tiny = Placement { right: -1500, ..p };
        assert_eq!(Placement::decode(tiny.encode()), None);
    }
    #[test]
    fn default_interface_and_saved_values() {
        let initial = Preferences::from_values([None; 6]);
        assert_eq!(
            initial,
            Preferences {
                dark: false,
                pause: true,
                interval: 1000,
                mascot: true,
                hd: false,
                updates: true
            }
        );
        assert_eq!(
            initial,
            Preferences::from_values([2, 8, 17, 9, 5, 3].map(Some))
        );
        for interval in INTERVALS {
            assert_eq!(
                Preferences::from_values([1, 0, interval as u32, 0, 1, 0].map(Some)),
                Preferences {
                    dark: true,
                    pause: false,
                    interval,
                    mascot: false,
                    hd: true,
                    updates: false
                }
            );
        }
    }
}
