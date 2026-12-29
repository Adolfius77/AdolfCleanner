//! Cambios de pantalla solo para una salida local. No se modifica la
//! configuración guardada del monitor ni se fuerzan modos del controlador.
use std::time::{Duration, Instant};
use windows::{
    Win32::{
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::{GetSystemMetrics, SM_CMONITORS, SM_REMOTESESSION},
    },
    core::PCWSTR,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Screen {
    device: Vec<u16>,
    pub gpu: String,
    pub mode: Mode,
    pub offer: Option<Mode>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub hz: u32,
    bits: u32,
    flags: u32,
}
impl Mode {
    fn from_native(m: &DEVMODEW) -> Self {
        Self {
            width: m.dmPelsWidth,
            height: m.dmPelsHeight,
            hz: m.dmDisplayFrequency,
            bits: m.dmBitsPerPel,
            flags: unsafe { m.Anonymous2.dmDisplayFlags },
        }
    }
    pub fn label(self) -> String {
        format!("{} × {} · {} Hz", self.width, self.height, self.hz)
    }
    fn compatible(self, other: Self) -> bool {
        self.width > 1920
            && self.height > 1080
            && self.width * 9 == self.height * 16
            && other.width == 1920
            && other.height == 1080
            && self.hz >= 50
            && self.hz == other.hz
            && self.bits == 32
            && other.bits == 32
            && self.flags == other.flags
            && self.flags & DM_INTERLACED.0 == 0
    }
    pub fn saving(self, other: Self) -> u32 {
        ((1. - (other.width as f64 * other.height as f64)
            / (self.width as f64 * self.height as f64))
            * 100.)
            .round() as u32
    }
    /// FPS que se ganan como mucho cuando la gráfica es el límite: tantos como
    /// píxeles deja de dibujar.
    pub fn boost(self, other: Self) -> u32 {
        let pixels = |m: Self| f64::from(m.width) * f64::from(m.height);
        ((pixels(self) / pixels(other) - 1.) * 100.) as u32
    }
}
fn query(device: &[u16], i: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
    let mut mode = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    unsafe {
        EnumDisplaySettingsW(PCWSTR(device.as_ptr()), i, &mut mode)
            .as_bool()
            .then_some(mode)
    }
}
fn connected() -> Option<(Vec<u16>, String)> {
    let mut display = None;
    unsafe {
        if GetSystemMetrics(SM_CMONITORS) != 1 || GetSystemMetrics(SM_REMOTESESSION) != 0 {
            return None;
        }
        for n in 0..32 {
            let mut d = DISPLAY_DEVICEW {
                cb: size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            if !EnumDisplayDevicesW(None, n, &mut d, 0).as_bool() {
                break;
            }
            if !d.StateFlags.contains(DISPLAY_DEVICE_ATTACHED_TO_DESKTOP) {
                continue;
            }
            if display.is_some() || !d.StateFlags.contains(DISPLAY_DEVICE_PRIMARY_DEVICE) {
                return None;
            }
            let gpu = String::from_utf16_lossy(&d.DeviceString)
                .trim_end_matches('\0')
                .to_string();
            let mut name = d.DeviceName.to_vec();
            name.push(0);
            display = Some((name, gpu));
        }
    }
    display
}
fn modes(device: &[u16]) -> impl Iterator<Item = DEVMODEW> + '_ {
    (0..2048).map_while(|i| query(device, ENUM_DISPLAY_SETTINGS_MODE(i)))
}
impl Screen {
    /// Pantalla 1440p de ejemplo para las capturas de la interfaz.
    #[cfg(test)]
    pub fn sample() -> Self {
        let mode = |width, height| Mode {
            width,
            height,
            hz: 144,
            bits: 32,
            flags: 0,
        };
        Self {
            device: vec![0],
            gpu: "NVIDIA GeForce GTX 1050 Ti".into(),
            mode: mode(2560, 1440),
            offer: Some(mode(1920, 1080)),
        }
    }
    pub fn read() -> Option<Self> {
        #[cfg(test)]
        if let Some(screen) = crate::example::screen() {
            return Some(screen);
        }
        let (device, gpu) = connected()?;
        let mode = Mode::from_native(&query(&device, ENUM_CURRENT_SETTINGS)?);
        let offer = if mode.width > 1920 {
            modes(&device)
                .map(|m| Mode::from_native(&m))
                .find(|&m| mode.compatible(m))
        } else {
            None
        };
        let mut screen = Self {
            device,
            gpu,
            mode,
            offer,
        };
        // Comprueba con el controlador que tanto la ida como la vuelta
        // son posibles sin cambiar la pantalla ni el registro.
        screen.offer = offer.filter(|&hd| screen.driver_test(hd) && screen.driver_test(mode));
        Some(screen)
    }
    fn driver_mode(&self, target: Mode) -> Option<DEVMODEW> {
        let mut m = modes(&self.device).find(|m| Mode::from_native(m) == target)?;
        m.dmFields =
            DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY | DM_BITSPERPEL | DM_DISPLAYFLAGS;
        m.dmDriverExtra = 0;
        Some(m)
    }
    fn driver_test(&self, target: Mode) -> bool {
        self.driver_mode(target).is_some_and(|m| unsafe {
            ChangeDisplaySettingsExW(PCWSTR(self.device.as_ptr()), Some(&m), None, CDS_TEST, None)
                == DISP_CHANGE_SUCCESSFUL
        })
    }
}
trait DisplayApi {
    fn current(&self) -> Option<Mode>;
    fn switch(&self, target: Mode) -> bool;
}
impl DisplayApi for Screen {
    fn current(&self) -> Option<Mode> {
        let (device, gpu) = connected()?;
        if device != self.device || gpu != self.gpu {
            return None;
        }
        Some(Mode::from_native(&query(
            &self.device,
            ENUM_CURRENT_SETTINGS,
        )?))
    }
    fn switch(&self, target: Mode) -> bool {
        let Some(m) = self.driver_mode(target) else {
            return false;
        };
        let apply = |flags| unsafe {
            ChangeDisplaySettingsExW(PCWSTR(self.device.as_ptr()), Some(&m), None, flags, None)
                == DISP_CHANGE_SUCCESSFUL
        };
        apply(CDS_TEST) && apply(CDS_FULLSCREEN)
    }
}
fn change(api: &impl DisplayApi, from: Mode, to: Mode) -> bool {
    if !from.compatible(to) || api.current() != Some(from) {
        return false;
    }
    if !api.switch(to) {
        return false;
    }
    if api.current() == Some(to) {
        return true;
    }
    let _ = api.switch(from);
    false
}
fn restore(api: &impl DisplayApi, original: Mode, applied: Mode) -> bool {
    match api.current() {
        Some(now) if now != applied => true, // El usuario o el juego cambió el modo después.
        Some(_) => api.switch(original) && api.current() == Some(original),
        None => false,
    }
}
pub struct Trial {
    screen: Screen,
    applied: Mode,
    until: Option<Instant>,
    active: bool,
}
impl Trial {
    pub fn start(screen: Screen) -> Option<Self> {
        let applied = screen.offer?;
        if !change(&screen, screen.mode, applied) {
            return None;
        }
        Some(Self {
            screen,
            applied,
            until: Some(Instant::now() + Duration::from_secs(15)),
            active: true,
        })
    }
    pub fn remaining(&self) -> Option<u64> {
        self.until.map(|t| {
            t.saturating_duration_since(Instant::now())
                .as_secs_f32()
                .ceil() as u64
        })
    }
    pub fn label(&self) -> String {
        format!("{} → {}", self.screen.mode.label(), self.applied.label())
    }
    pub fn accept(&mut self) {
        if self.remaining().is_some_and(|v| v > 0) {
            self.until = None;
        }
    }
    pub fn restore(&mut self) -> bool {
        self.until = None;
        self.active = self.active && !restore(&self.screen, self.screen.mode, self.applied);
        !self.active
    }
}
impl Drop for Trial {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    struct Fake(Cell<Mode>);
    impl DisplayApi for Fake {
        fn current(&self) -> Option<Mode> {
            Some(self.0.get())
        }
        fn switch(&self, to: Mode) -> bool {
            self.0.set(to);
            true
        }
    }
    const ORIGINAL: Mode = Mode {
        width: 2560,
        height: 1440,
        hz: 165,
        bits: 32,
        flags: 0,
    };
    const HD: Mode = Mode {
        width: 1920,
        height: 1080,
        ..ORIGINAL
    };
    #[test]
    fn only_matching_supported_modes() {
        assert_eq!(ORIGINAL.saving(HD), 44);
        assert_eq!(ORIGINAL.boost(HD), 77);
        let f = Fake(Cell::new(ORIGINAL));
        assert!(!change(&f, ORIGINAL, Mode { hz: 60, ..HD }));
        assert!(!change(&f, ORIGINAL, Mode { bits: 16, ..HD }));
        assert!(change(&f, ORIGINAL, HD));
        assert!(restore(&f, ORIGINAL, HD));
        assert_eq!(f.current(), Some(ORIGINAL));
    }
    #[test]
    fn external_change_wins() {
        let other = Mode { hz: 120, ..HD };
        let f = Fake(Cell::new(other));
        assert!(restore(&f, ORIGINAL, HD));
        assert_eq!(f.current(), Some(other));
    }
    #[test]
    fn read_only_display() {
        if let Some(d) = Screen::read() {
            println!(
                "Pantalla {} · {:?}",
                d.mode.label(),
                d.offer.map(Mode::label)
            );
        }
    }
}
