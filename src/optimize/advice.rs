//! Diagnóstico del equipo para jugar. Solo lee datos y propone accesos a Windows.
//! El único cambio posible es la GPU preferida de un juego, que se guarda en el
//! perfil del usuario con su valor anterior para poder restaurarlo.
use super::{Shortcut, WINDOWS_11, graphics, hardware::Hardware, native};
use crate::{
    i18n::{Date, date},
    process::{App, Id},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dxgi::*, Gdi::*},
        System::{
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
            Registry::*,
            SystemInformation::{GetLocalTime, GetPhysicallyInstalledSystemMemory},
            Time::FileTimeToSystemTime,
        },
    },
    core::{HSTRING, PCWSTR, w},
};

const PREFS: PCWSTR = w!("Software\\Microsoft\\DirectX\\UserGpuPreferences");
/// Juegos a los que AdolfCleanner eligió la GPU, con el texto que tenían antes.
const MARKS: PCWSTR = w!("Software\\Pulso\\GpuV1");
const DISPLAY_CLASS: &str =
    "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}";
/// Por debajo de esta memoria de vídeo, la GPU es de gama de entrada para jugar.
const ENTRY_VRAM: u64 = 6 << 30;
const FULL_HD: u64 = 1920 * 1080;
pub const FINE_SEP: &str = " · ";
/// Las gráficas integradas reservan poca o ninguna memoria de vídeo propia.
const INTEGRATED_VRAM: u64 = 1 << 30;
/// Con esta memoria o menos, las apps abiertas compiten con el juego.
const LOW_RAM: u64 = 8 << 30;
/// Windows 10 2004, la primera con programación de GPU acelerada.
const HAGS_BUILD: u32 = 19041;
/// Revisión de Windows 11 24H2 y 25H2 (octubre de 2025) desde la que algunos
/// juegos pierden FPS con NVIDIA, y versión del controlador que lo corrige.
const SLOW_REVISION: u32 = 6899;
const SLOW_BUILDS: [u32; 2] = [26_100, 26_200];
const FIXED_DRIVER: u32 = 58_194;
const NVIDIA: u32 = 0x10de;
/// Windows publica actualizaciones cada mes.
const STALE_MONTHS: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Open(Shortcut),
    Fps,
    DedicatedGpu(Id),
    RestoreGpu,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Good,
    Suggest,
    Info,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Battery,
    Refresh,
    Resolution,
    Memory,
    Windows,
    /// Hace meses que no se instala una actualización de Windows.
    Updates,
    Driver,
    Scheduler,
    Quiet,
    Discord,
    Gpu,
    /// La pantalla está conectada a la gráfica integrada.
    Port,
    /// Líneas PCI Express de la gráfica.
    Lanes,
    /// La memoria va más despacio de lo que admite.
    Speed,
    /// Módulos de memoria y sus canales.
    Channel,
    Paging,
    /// Resizable BAR.
    Bar,
    /// Resumen de la pantalla con todo lo que ya está bien.
    Fine,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    pub kind: Kind,
    pub level: Level,
    pub title: &'static str,
    pub detail: String,
    pub action: Option<(&'static str, Act)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gpu {
    pub name: String,
    pub vendor: u32,
    pub vram: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub id: Id,
    pub name: String,
    /// Valor de `GpuPreference` que Windows tiene guardado para el juego.
    pub preference: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// GPU físicas, de mayor a menor memoria de vídeo.
    pub gpus: Vec<Gpu>,
    /// Ancho, alto y frecuencia de la pantalla principal.
    pub screen: Option<(u32, u32, u32)>,
    pub driver: Option<Date>,
    /// Versión del controlador de NVIDIA sin el punto: 58194 es la 581.94.
    pub nvidia: Option<u32>,
    pub today: Option<Date>,
    /// Programación de GPU acelerada, o `None` si la gráfica no la admite.
    pub hags: Option<bool>,
    /// Aceleración por hardware de Discord, si Discord está instalado.
    pub discord: Option<bool>,
    pub games: Vec<Game>,
    pub marked: usize,
    /// Número de compilación de Windows.
    pub build: u32,
    pub revision: u32,
    /// Día en que se instaló la última actualización de Windows.
    pub updated: Option<Date>,
    /// Frecuencia máxima que admite la pantalla con su resolución actual.
    pub refresh: Option<u32>,
    /// En portátiles: `true` si funciona con batería. `None` en sobremesa.
    pub battery: Option<bool>,
    /// Memoria RAM instalada en bytes.
    pub ram: Option<u64>,
    pub hardware: Hardware,
}

fn months(d: Date) -> u32 {
    d.0 * 12 + d.1
}

impl Facts {
    fn main_gpu(&self) -> Option<&Gpu> {
        self.gpus.first()
    }
    /// Gráfica de gama de entrada: a más de 1080p le cuesta mover los juegos.
    pub fn entry_level(&self) -> bool {
        self.main_gpu().is_none_or(|g| g.vram < ENTRY_VRAM)
    }
    fn integrated(&self) -> bool {
        self.main_gpu().is_some_and(|g| g.vram < INTEGRATED_VRAM)
    }
    fn vendor_page(&self) -> Option<Shortcut> {
        match self.main_gpu()?.vendor {
            NVIDIA => Some(Shortcut::NvidiaDrivers),
            0x1002 => Some(Shortcut::AmdDrivers),
            0x8086 => Some(Shortcut::IntelDrivers),
            _ => None,
        }
    }

    /// Windows trae el fallo que baja los FPS y el controlador aún no lo corrige.
    pub fn slowed(&self) -> bool {
        self.main_gpu().is_some_and(|g| g.vendor == NVIDIA)
            && SLOW_BUILDS.contains(&self.build)
            && self.revision >= SLOW_REVISION
            && self.nvidia.is_some_and(|v| v < FIXED_DRIVER)
    }

    /// Recomendaciones ordenadas por impacto en los FPS.
    pub fn hints(&self) -> Vec<Hint> {
        let gpu = self.main_gpu().map_or("tu GPU", |g| g.name.as_str());
        let mut out = Vec::new();
        match self.battery {
            Some(true) => out.push(Hint {
                kind: Kind::Battery,
                level: Level::Suggest,
                title: "Portátil con batería",
                detail: "Con batería Windows baja la potencia de la CPU y la GPU. Conecta el cargador para jugar.".into(),
                action: None,
            }),
            Some(false) => out.push(Hint {
                kind: Kind::Battery,
                level: Level::Good,
                title: "Portátil enchufado",
                detail: "Con el cargador conectado tienes toda la potencia.".into(),
                action: None,
            }),
            None => {}
        }
        out.extend(self.hardware.hints(self.battery.is_some(), self.main_gpu()));
        if let (Some((_, _, now)), Some(max)) = (self.screen, self.refresh) {
            out.push(if max > now + 4 {
                Hint {
                    kind: Kind::Refresh,
                    level: Level::Suggest,
                    title: "Frecuencia de pantalla",
                    detail: format!(
                        "Tu pantalla admite {max} Hz y está a {now} Hz. Con más Hz el juego se ve más fluido."
                    ),
                    action: Some(("Abrir", Act::Open(Shortcut::Display))),
                }
            } else {
                Hint {
                    kind: Kind::Refresh,
                    level: Level::Good,
                    title: "Frecuencia de pantalla",
                    detail: format!("{now} Hz, el máximo de tu pantalla."),
                    action: None,
                }
            });
        }
        if self.integrated() {
            out.push(Hint {
                kind: Kind::Resolution,
                level: Level::Suggest,
                title: "Gráfica integrada",
                detail: format!(
                    "{gpu} comparte la memoria con el equipo. Usa calidad baja y FSR o XeSS en el juego."
                ),
                action: Some(("Ir a Perfil FPS", Act::Fps)),
            });
        } else if let Some((w, h, _)) = self.screen {
            let heavy = u64::from(w) * u64::from(h) > FULL_HD * 11 / 10;
            out.push(if heavy && self.entry_level() {
                Hint {
                    kind: Kind::Resolution,
                    level: Level::Suggest,
                    title: "Resolución y GPU",
                    detail: format!(
                        "{gpu} con {w} × {h}. A 1080p o con FSR/NIS en el juego ganarás FPS."
                    ),
                    action: Some(("Ir a Perfil FPS", Act::Fps)),
                }
            } else {
                Hint {
                    kind: Kind::Resolution,
                    level: Level::Good,
                    title: "Resolución y GPU",
                    detail: format!("{gpu} con {w} × {h}."),
                    action: None,
                }
            });
        }
        if let Some(ram) = self.ram {
            let gb = (ram + (512 << 20)) >> 30;
            out.push(if ram <= LOW_RAM + (256 << 20) {
                Hint {
                    kind: Kind::Memory,
                    level: Level::Suggest,
                    title: "Memoria RAM",
                    detail: format!(
                        "{gb} GB de RAM. Cierra el navegador antes de jugar o usa el Perfil FPS para frenar las apps."
                    ),
                    action: Some(("Ir a Perfil FPS", Act::Fps)),
                }
            } else {
                Hint {
                    kind: Kind::Memory,
                    level: Level::Good,
                    title: "Memoria RAM",
                    detail: format!("{gb} GB de RAM, suficiente para jugar."),
                    action: None,
                }
            });
        }
        if let (Some(d), Some(today)) = (self.driver, self.today) {
            let slowed = self.slowed();
            let old = slowed || months(today).saturating_sub(months(d)) >= 6;
            let date = format!("Versión del {}.", date(d));
            out.push(Hint {
                kind: Kind::Driver,
                level: if old { Level::Suggest } else { Level::Good },
                title: "Controlador de gráficos",
                detail: if slowed {
                    format!("{date} Tu Windows baja los FPS en algunos juegos y el controlador nuevo lo corrige.")
                } else if old {
                    format!("{date} Los controladores nuevos mejoran los juegos recientes.")
                } else {
                    date
                },
                action: self
                    .vendor_page()
                    .filter(|_| old)
                    .map(|s| ("Descargar", Act::Open(s))),
            });
        }
        if let Some(on) = self
            .hags
            .filter(|_| self.build >= HAGS_BUILD || self.build == 0)
        {
            out.push(if on {
                Hint {
                    kind: Kind::Scheduler,
                    level: Level::Good,
                    title: "Programación de GPU acelerada",
                    detail: "Activada en Windows.".into(),
                    action: None,
                }
            } else {
                Hint {
                    kind: Kind::Scheduler,
                    level: Level::Info,
                    title: "Programación de GPU acelerada",
                    detail: "Puede bajar la latencia o causar tirones según el juego. Pruébala."
                        .into(),
                    action: Some(("Abrir", Act::Open(Shortcut::Graphics))),
                }
            });
        }
        let ten = self.build != 0 && self.build < WINDOWS_11;
        out.push(Hint {
            kind: Kind::Quiet,
            level: Level::Info,
            title: if ten {
                "Asistente de concentración"
            } else {
                "No molestar al jugar"
            },
            detail: "Windows puede silenciar las notificaciones mientras juegas.".into(),
            action: Some((
                "Abrir",
                Act::Open(if ten {
                    Shortcut::Focus
                } else {
                    Shortcut::Notifications
                }),
            )),
        });
        if ten {
            out.push(Hint {
                kind: Kind::Windows,
                level: Level::Info,
                title: "Windows 10",
                detail: "Dejó de recibir actualizaciones de seguridad en octubre de 2025. Windows 11 trae mejoras para juegos.".into(),
                action: Some(("Abrir", Act::Open(Shortcut::Update))),
            });
        }
        if let (Some(updated), Some(today), false) = (self.updated, self.today, ten)
            && months(today).saturating_sub(months(updated)) >= STALE_MONTHS
        {
            out.push(Hint {
                kind: Kind::Updates,
                level: Level::Suggest,
                title: "Windows sin actualizar",
                detail: format!(
                    "Última actualización: {}. Te faltan correcciones de seguridad y de rendimiento.",
                    date(updated)
                ),
                action: Some(("Abrir", Act::Open(Shortcut::Update))),
            });
        }
        match self.discord {
            Some(true) if self.entry_level() => out.push(Hint {
                kind: Kind::Discord,
                level: Level::Suggest,
                title: "Aceleración de Discord",
                detail: "Usa tu GPU mientras juegas. Quítala en Discord: Ajustes > Avanzado."
                    .into(),
                action: None,
            }),
            Some(false) => out.push(Hint {
                kind: Kind::Discord,
                level: Level::Good,
                title: "Aceleración de Discord",
                detail: "Desactivada: Discord deja la GPU para tus juegos.".into(),
                action: None,
            }),
            _ => {}
        }
        out.push(self.gpu_hint(gpu));
        out
    }

    /// Filas de la pantalla: primero lo que conviene cambiar y al final una fila
    /// que reúne los títulos de lo que ya está bien, separados por [`FINE_SEP`].
    pub fn rows(&self) -> Vec<Hint> {
        let (mut rows, fine): (Vec<_>, Vec<_>) = self
            .hints()
            .into_iter()
            .partition(|h| h.level != Level::Good || h.action.is_some());
        rows.sort_by_key(|h| match h.level {
            Level::Suggest => 0,
            Level::Info => 1,
            Level::Good => 2,
        });
        if !fine.is_empty() {
            let titles: Vec<_> = fine.iter().map(|h| h.title).collect();
            rows.push(Hint {
                kind: Kind::Fine,
                level: Level::Good,
                title: "Todo correcto",
                detail: titles.join(FINE_SEP),
                action: None,
            });
        }
        rows
    }

    fn gpu_hint(&self, gpu: &str) -> Hint {
        let hint = |level, detail, action| Hint {
            kind: Kind::Gpu,
            level,
            title: "GPU para tus juegos",
            detail,
            action,
        };
        if self.gpus.len() < 2 {
            return hint(
                Level::Good,
                format!("Solo hay una GPU: {gpu} se usa en todos los juegos."),
                None,
            );
        }
        if let Some(game) = self.games.iter().find(|g| g.preference.is_none()) {
            return hint(
                Level::Suggest,
                format!("{} usará {gpu} la próxima vez que lo abras.", game.name),
                Some(("Usar GPU dedicada", Act::DedicatedGpu(game.id))),
            );
        }
        if self.marked > 0 {
            return hint(
                Level::Good,
                format!(
                    "AdolfCleanner eligió la GPU dedicada en {} juegos.",
                    self.marked
                ),
                Some(("Restaurar", Act::RestoreGpu)),
            );
        }
        hint(
            Level::Info,
            format!("Abre tu juego y vuelve aquí para que use {gpu}."),
            None,
        )
    }

    /// Lee el equipo. Las apps abiertas indican qué juegos pueden elegir GPU.
    pub fn read(apps: &[App]) -> Self {
        #[cfg(test)]
        if let Some(facts) = crate::example::facts() {
            return facts;
        }
        let gpus = adapters();
        let (driver, version) = gpus.first().map_or((None, None), |g| driver(&g.name));
        let nvidia = version.filter(|_| gpus.first().is_some_and(|g| g.vendor == NVIDIA));
        let mut games: Vec<Game> = Vec::new();
        for app in apps.iter().filter(|a| a.game && valid_exe(&a.path)) {
            if games.iter().any(|g| g.id == app.id) {
                continue;
            }
            let Ok(text) =
                native::read_string(HKEY_CURRENT_USER, PREFS, wide(&HSTRING::from(&app.path)))
            else {
                continue;
            };
            let Ok(preference) = graphics::get(text.as_deref(), graphics::GPU) else {
                continue;
            };
            games.push(Game {
                id: app.id,
                name: app.display_name(),
                preference: preference.map(str::to_owned),
            });
        }
        Self {
            hardware: Hardware::read(&gpus),
            gpus,
            screen: screen(),
            driver,
            nvidia,
            today: Some(today()),
            hags: crate::gpu::scheduler(),
            discord: discord(),
            games,
            marked: marks().len(),
            build: native::windows_build(),
            revision: revision(),
            updated: updated(),
            refresh: max_refresh(),
            battery: battery(),
            ram: ram(),
        }
    }
}

fn wide(text: &HSTRING) -> PCWSTR {
    PCWSTR(text.as_ptr())
}

fn valid_exe(path: &str) -> bool {
    let p = std::path::Path::new(path);
    p.is_absolute()
        && path.len() < 260
        && !path.chars().any(char::is_control)
        && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))
}

pub(crate) fn adapters() -> Vec<Gpu> {
    let mut out = Vec::new();
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return out;
    };
    for i in 0..16 {
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(i) }) else {
            break;
        };
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };
        // Se omiten los adaptadores por software y el de Microsoft.
        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 || desc.VendorId == 0x1414 {
            continue;
        }
        let end = desc.Description.iter().position(|c| *c == 0).unwrap_or(128);
        let name = String::from_utf16_lossy(&desc.Description[..end])
            .trim()
            .to_owned();
        if !out.iter().any(|g: &Gpu| g.name == name) {
            out.push(Gpu {
                name,
                vendor: desc.VendorId,
                vram: desc.DedicatedVideoMemory as u64,
            });
        }
    }
    out.sort_by_key(|g| std::cmp::Reverse(g.vram));
    out
}

/// Fecha y versión de NVIDIA del controlador instalado para la GPU, según el
/// registro de dispositivos.
fn driver(name: &str) -> (Option<Date>, Option<u32>) {
    for i in 0..32 {
        let path = HSTRING::from(format!("{DISPLAY_CLASS}\\{i:04}"));
        let read = |value| native::read_string(HKEY_LOCAL_MACHINE, wide(&path), value);
        let Ok(Some(desc)) = read(w!("DriverDesc")) else {
            continue;
        };
        if desc.trim() != name {
            continue;
        }
        let text = |value| read(value).ok().flatten();
        return (
            text(w!("DriverDate")).and_then(|t| parse_date(&t)),
            text(w!("DriverVersion")).and_then(|t| parse_nvidia(&t)),
        );
    }
    (None, None)
}
/// NVIDIA publica las cinco últimas cifras: `32.0.15.8194` es la 581.94.
fn parse_nvidia(text: &str) -> Option<u32> {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    let start = digits.len().checked_sub(5)?;
    digits[start..].parse().ok()
}
/// Las fechas de controlador usan el formato `M-D-AAAA`.
fn parse_date(text: &str) -> Option<Date> {
    let mut parts = text.trim().split('-').map(|p| p.parse::<u32>().ok());
    let (m, d, y) = (parts.next()??, parts.next()??, parts.next()??);
    ((1..=12).contains(&m) && (1..=31).contains(&d) && (1990..=2200).contains(&y))
        .then_some((y, m, d))
}
fn today() -> Date {
    let t = unsafe { GetLocalTime() };
    (u32::from(t.wYear), u32::from(t.wMonth), u32::from(t.wDay))
}
/// Ancho, alto y frecuencia de la pantalla principal en este momento.
pub(crate) fn screen() -> Option<(u32, u32, u32)> {
    let mut mode = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    unsafe { EnumDisplaySettingsW(PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut mode) }
        .as_bool()
        .then_some((mode.dmPelsWidth, mode.dmPelsHeight, mode.dmDisplayFrequency))
}
/// Mayor frecuencia disponible con la resolución actual de la pantalla principal.
fn max_refresh() -> Option<u32> {
    let (w, h, _) = screen()?;
    let mut best = None;
    for i in 0..4096 {
        let mut mode = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        if !unsafe {
            EnumDisplaySettingsW(PCWSTR::null(), ENUM_DISPLAY_SETTINGS_MODE(i), &mut mode)
        }
        .as_bool()
        {
            break;
        }
        if (mode.dmPelsWidth, mode.dmPelsHeight) == (w, h) && mode.dmDisplayFrequency > 1 {
            best = best.max(Some(mode.dmDisplayFrequency));
        }
    }
    best
}
/// `Some` solo en equipos con batería.
fn battery() -> Option<bool> {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status) }.ok()?;
    // 128: sin batería; 255: estado desconocido.
    if status.BatteryFlag & 128 != 0 || status.BatteryFlag == 255 {
        return None;
    }
    match status.ACLineStatus {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}
fn ram() -> Option<u64> {
    let mut kb = 0u64;
    unsafe { GetPhysicallyInstalledSystemMemory(&mut kb) }
        .ok()
        .map(|_| kb << 10)
        .filter(|&b| b > 0)
}
fn revision() -> u32 {
    let mut v = 0u32;
    let mut n = 4u32;
    let code = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
            w!("UBR"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut v).cast()),
            Some(&mut n),
        )
    };
    if code == ERROR_SUCCESS { v } else { 0 }
}
/// Cada actualización mensual sustituye el núcleo, así que su fecha indica
/// cuándo se instaló la última.
fn updated() -> Option<Date> {
    use std::os::windows::fs::MetadataExt;
    let root = std::env::var_os("SystemRoot")?;
    let kernel = std::path::Path::new(&root).join(r"System32\ntoskrnl.exe");
    let time = std::fs::metadata(kernel).ok()?.last_write_time();
    let time = FILETIME {
        dwLowDateTime: time as u32,
        dwHighDateTime: (time >> 32) as u32,
    };
    let mut date = SYSTEMTIME::default();
    unsafe { FileTimeToSystemTime(&time, &mut date) }.ok()?;
    Some((
        u32::from(date.wYear),
        u32::from(date.wMonth),
        u32::from(date.wDay),
    ))
}
/// Lee solo el archivo de ajustes de Discord del usuario, sin ejecutar nada.
fn discord() -> Option<bool> {
    let dir = std::env::var_os("APPDATA")?;
    let file = std::path::Path::new(&dir)
        .join("discord")
        .join("settings.json");
    if std::fs::metadata(&file).ok()?.len() > 256 << 10 {
        return None;
    }
    let text = std::fs::read_to_string(file).ok()?;
    Some(hardware_acceleration(&text))
}
/// Discord la activa por defecto si el ajuste no aparece.
fn hardware_acceleration(json: &str) -> bool {
    let Some(at) = json.find("\"enableHardwareAcceleration\"") else {
        return true;
    };
    let rest = json[at..]
        .split_once(':')
        .map_or("", |(_, r)| r.trim_start());
    !rest.starts_with("false")
}

/// Juegos a los que AdolfCleanner eligió la GPU y que se pueden restaurar.
pub fn marked() -> usize {
    marks().len()
}

/// Nombres de los juegos marcados por AdolfCleanner.
fn marks() -> Vec<String> {
    let mut key = HKEY::default();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, MARKS, None, KEY_READ, &mut key) }.is_err() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for i in 0..256 {
        let mut name = [0u16; 512];
        let mut len = name.len() as u32;
        let code = unsafe {
            RegEnumValueW(
                key,
                i,
                Some(windows::core::PWSTR(name.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            )
        };
        if code != ERROR_SUCCESS {
            break;
        }
        out.push(String::from_utf16_lossy(&name[..len as usize]));
    }
    unsafe {
        let _ = RegCloseKey(key);
    }
    out
}

/// Pide a Windows que abra el juego con la GPU de alto rendimiento.
pub fn prefer_dedicated(path: &str) -> Result<(), &'static str> {
    const FAIL: &str = "No se pudo guardar la GPU del juego";
    if !valid_exe(path) {
        return Err(FAIL);
    }
    let name = HSTRING::from(path);
    let before = native::read_string(HKEY_CURRENT_USER, PREFS, wide(&name)).map_err(|_| FAIL)?;
    match graphics::get(before.as_deref(), graphics::GPU) {
        Ok(None) => {}
        Ok(Some(_)) => return Err("Este juego ya tiene una GPU elegida en Windows"),
        Err(_) => return Err(FAIL),
    }
    let next = graphics::set(before.as_deref(), graphics::GPU, Some("2")).map_err(|_| FAIL)?;
    // Primero el respaldo; si no se puede comprobar, no se toca nada.
    let saved = before.clone().unwrap_or_default();
    native::write_string(MARKS, wide(&name), Some(&saved)).map_err(|_| FAIL)?;
    if native::read_string(HKEY_CURRENT_USER, MARKS, wide(&name)) != Ok(Some(saved)) {
        let _ = native::write_string(MARKS, wide(&name), None);
        return Err(FAIL);
    }
    let written = native::write_string(PREFS, wide(&name), next.as_deref());
    let now = native::read_string(HKEY_CURRENT_USER, PREFS, wide(&name));
    if written.is_err() || now.as_ref().ok() != Some(&next) {
        let _ = native::write_string(PREFS, wide(&name), before.as_deref());
        let _ = native::write_string(MARKS, wide(&name), None);
        return Err(FAIL);
    }
    Ok(())
}

/// Devuelve cada juego marcado a su valor anterior. Si el usuario cambió la GPU
/// después, se respeta su elección y solo se olvida la marca.
pub fn restore_gpus() -> (usize, usize) {
    let (mut ok, mut failed) = (0, 0);
    for path in marks() {
        let name = HSTRING::from(&path);
        let Ok(Some(before)) = native::read_string(HKEY_CURRENT_USER, MARKS, wide(&name)) else {
            failed += 1;
            continue;
        };
        let now = native::read_string(HKEY_CURRENT_USER, PREFS, wide(&name));
        let ours = now
            .as_ref()
            .ok()
            .is_some_and(|t| graphics::get(t.as_deref(), graphics::GPU) == Ok(Some("2")));
        let previous = (!before.is_empty()).then_some(before.as_str());
        if ours && native::write_string(PREFS, wide(&name), previous).is_err() {
            failed += 1;
            continue;
        }
        let _ = native::write_string(MARKS, wide(&name), None);
        ok += 1;
    }
    (ok, failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts {
            gpus: vec![Gpu {
                name: "GeForce GTX 1650".into(),
                vendor: 0x10de,
                vram: 4 << 30,
            }],
            screen: Some((2560, 1440, 165)),
            driver: Some((2024, 3, 1)),
            nvidia: Some(55_176),
            today: Some((2026, 12, 15)),
            hags: Some(false),
            discord: Some(true),
            games: vec![],
            marked: 0,
            build: 26_100,
            revision: 6899,
            updated: Some((2026, 11, 11)),
            refresh: Some(165),
            battery: None,
            ram: Some(32 << 30),
            hardware: Hardware::default(),
        }
    }

    #[test]
    fn entry_gpu_on_high_resolution_gets_advice() {
        let hints = facts().hints();
        let level = |k| hints.iter().find(|h| h.kind == k).map(|h| h.level);
        assert_eq!(level(Kind::Resolution), Some(Level::Suggest));
        assert_eq!(level(Kind::Driver), Some(Level::Suggest));
        assert_eq!(level(Kind::Discord), Some(Level::Suggest));
        assert_eq!(level(Kind::Gpu), Some(Level::Good));
        let driver = hints.iter().find(|h| h.kind == Kind::Driver).unwrap();
        assert_eq!(
            driver.action,
            Some(("Descargar", Act::Open(Shortcut::NvidiaDrivers)))
        );
    }

    #[test]
    fn windows_bug_needs_the_fixed_driver() {
        let mut f = facts();
        // Un controlador reciente pero anterior a la corrección también avisa.
        f.driver = Some((2026, 11, 2));
        f.nvidia = Some(58_157);
        assert!(f.slowed());
        assert_eq!(level(&f, Kind::Driver), Some(Level::Suggest));
        f.nvidia = Some(FIXED_DRIVER);
        assert!(!f.slowed());
        assert_eq!(level(&f, Kind::Driver), Some(Level::Good));
        f.nvidia = Some(55_176);
        f.revision = 6725;
        assert!(!f.slowed());
        f.revision = 7000;
        f.gpus[0].vendor = 0x1002;
        assert!(!f.slowed());
    }

    #[test]
    fn months_without_updates_are_reported() {
        let mut f = facts();
        assert_eq!(level(&f, Kind::Updates), None);
        f.updated = Some((2025, 10, 19));
        let hints = f.hints();
        let hint = hints.iter().find(|h| h.kind == Kind::Updates).unwrap();
        assert!(hint.detail.contains("19/10/2025"));
        assert_eq!(hint.action, Some(("Abrir", Act::Open(Shortcut::Update))));
        // Windows 10 tiene su propio aviso.
        f.build = 19_045;
        assert_eq!(level(&f, Kind::Updates), None);
    }

    #[test]
    fn strong_setup_is_left_alone() {
        let mut f = facts();
        f.gpus[0].vram = 12 << 30;
        f.driver = Some((2026, 10, 2));
        f.nvidia = Some(61_010);
        f.hags = Some(true);
        let hints = f.hints();
        assert!(hints.iter().all(|h| h.level != Level::Suggest), "{hints:?}");
        // Con una GPU potente no se insiste con Discord.
        assert!(hints.iter().all(|h| h.kind != Kind::Discord));
    }

    #[test]
    fn second_gpu_offers_dedicated_choice() {
        let mut f = facts();
        f.gpus.push(Gpu {
            name: "Intel UHD".into(),
            vendor: 0x8086,
            vram: 128 << 20,
        });
        let id = Id::test(7);
        f.games = vec![Game {
            id,
            name: "Juego".into(),
            preference: None,
        }];
        let gpu = f.hints().pop().unwrap();
        assert_eq!(
            gpu.action,
            Some(("Usar GPU dedicada", Act::DedicatedGpu(id)))
        );
        f.games[0].preference = Some("2".into());
        f.marked = 1;
        assert_eq!(
            f.hints().pop().unwrap().action.map(|a| a.1),
            Some(Act::RestoreGpu)
        );
    }

    fn level(f: &Facts, kind: Kind) -> Option<Level> {
        f.hints().iter().find(|h| h.kind == kind).map(|h| h.level)
    }

    #[test]
    fn laptop_on_battery_with_integrated_graphics() {
        let mut f = facts();
        f.gpus = vec![Gpu {
            name: "Intel Iris Xe".into(),
            vendor: 0x8086,
            vram: 128 << 20,
        }];
        f.screen = Some((1920, 1080, 60));
        f.refresh = Some(60);
        f.battery = Some(true);
        f.ram = Some(8 << 30);
        let hints = f.hints();
        assert_eq!(hints[0].kind, Kind::Battery);
        assert_eq!(hints[0].level, Level::Suggest);
        let gpu = hints.iter().find(|h| h.kind == Kind::Resolution).unwrap();
        assert_eq!(gpu.title, "Gráfica integrada");
        assert_eq!(level(&f, Kind::Memory), Some(Level::Suggest));
        assert_eq!(level(&f, Kind::Refresh), Some(Level::Good));
        let driver = hints.iter().find(|h| h.kind == Kind::Driver).unwrap();
        assert_eq!(
            driver.action,
            Some(("Descargar", Act::Open(Shortcut::IntelDrivers)))
        );
        f.battery = Some(false);
        assert_eq!(level(&f, Kind::Battery), Some(Level::Good));
    }

    #[test]
    fn monitor_below_its_refresh_rate() {
        let mut f = facts();
        f.screen = Some((1920, 1080, 60));
        f.refresh = Some(144);
        let refresh = f
            .hints()
            .into_iter()
            .find(|h| h.kind == Kind::Refresh)
            .unwrap();
        assert_eq!(refresh.level, Level::Suggest);
        assert_eq!(
            refresh.action,
            Some(("Abrir", Act::Open(Shortcut::Display)))
        );
        // 59 frente a 60 Hz no merece aviso.
        f.refresh = Some(61);
        f.screen = Some((1920, 1080, 59));
        assert_eq!(level(&f, Kind::Refresh), Some(Level::Good));
        // Un sobremesa no muestra nada sobre batería.
        assert_eq!(level(&f, Kind::Battery), None);
    }

    #[test]
    fn windows_10_gets_its_own_shortcuts() {
        let mut f = facts();
        f.build = 19_045;
        let hints = f.hints();
        let quiet = hints.iter().find(|h| h.kind == Kind::Quiet).unwrap();
        assert_eq!(quiet.title, "Asistente de concentración");
        assert_eq!(quiet.action, Some(("Abrir", Act::Open(Shortcut::Focus))));
        assert!(hints.iter().any(|h| h.kind == Kind::Windows));
        // Antes de la 2004 no existe la programación de GPU acelerada.
        f.build = 18_363;
        assert_eq!(level(&f, Kind::Scheduler), None);
        // En Windows 11 no hay aviso de versión.
        assert_eq!(level(&facts(), Kind::Windows), None);
    }

    #[test]
    fn small_parsers() {
        assert_eq!(parse_date("3-1-2024"), Some((2024, 3, 1)));
        assert_eq!(parse_date("13-1-2024"), None);
        assert_eq!(parse_nvidia("31.0.15.5176"), Some(55_176));
        assert_eq!(parse_nvidia("32.0.15.8194"), Some(FIXED_DRIVER));
        assert_eq!(parse_nvidia("1.2"), None);
        assert!(hardware_acceleration("{\"BACKGROUND_COLOR\":\"#202225\"}"));
        assert!(!hardware_acceleration(
            "{ \"enableHardwareAcceleration\": false }"
        ));
        assert!(valid_exe("C:\\Juegos\\juego.exe"));
        assert!(!valid_exe("juego.exe"));
        assert!(!valid_exe("C:\\Juegos\\script.bat"));
    }
}
