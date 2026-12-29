//! Adaptador Win32. Solo se permiten las opciones declaradas en Key.
//! El respaldo contiene datos de tamaño fijo por usuario, sin rutas ni comandos.
use super::{
    BEST_EFFICIENCY, BEST_PERFORMANCE, BETTER_PERFORMANCE, Failure, HIGH, Key, Result, System,
    Value, graphics,
};
use windows::{
    Win32::{
        Foundation::*,
        System::{
            LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
            Power::*,
            Registry::*,
            SystemServices::*,
            Threading::*,
        },
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::*},
    },
    core::{BOOL, GUID, HSTRING, PCWSTR, s, w},
};

pub(super) struct Windows;
const BACKUPS: PCWSTR = w!("Software\\Pulso\\OriginalesV1");
const GAME_BAR: PCWSTR = w!("Software\\Microsoft\\GameBar");
const CONTENT: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager");
const STORAGE: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\StorageSense\\Parameters\\StoragePolicy");

impl Key {
    fn path(self) -> PCWSTR {
        match self {
            Self::Game | Self::GamePermission => GAME_BAR,
            Self::HistoryCapture | Self::AppCapture => {
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR")
            }
            Self::GameDvr => w!("System\\GameConfigStore"),
            Self::RestartApps => w!("Software\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon"),
            Self::SwapEffect => w!("Software\\Microsoft\\DirectX\\UserGpuPreferences"),
            Self::BackgroundApps => {
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\BackgroundAccessApplications")
            }
            Self::Transparency => {
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
            }
            Self::SilentApps
            | Self::PaneSuggestions
            | Self::SoftLanding
            | Self::StartSuggestions
            | Self::Tips
            | Self::SettingsContent
            | Self::SettingsSuggested
            | Self::SettingsOffers => CONTENT,
            Self::BingSearch => w!("Software\\Microsoft\\Windows\\CurrentVersion\\Search"),
            Self::SearchHighlights => {
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\SearchSettings")
            }
            Self::EndTask => w!(
                "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced\\TaskbarDeveloperSettings"
            ),
            Self::SenseOn | Self::SenseTemp | Self::SenseBin | Self::SenseDownloads => STORAGE,
            Self::TaskbarMotion => {
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced")
            }
            Self::AdvertisingId => {
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo")
            }
            Self::Tailored => w!("Software\\Microsoft\\Windows\\CurrentVersion\\Privacy"),
            Self::Surveys => w!("Software\\Microsoft\\Siuf\\Rules"),
            _ => unreachable!("Esta opción se gestiona con otra API"),
        }
    }
    fn name(self) -> PCWSTR {
        match self {
            Self::HistoryCapture => w!("HistoricalCaptureEnabled"),
            Self::RestartApps => w!("RestartApps"),
            Self::Game => w!("AutoGameModeEnabled"),
            Self::GamePermission => w!("AllowAutoGameMode"),
            Self::Scheme => w!("PowerScheme"),
            Self::Minimize => w!("WindowAnimation"),
            Self::Menu => w!("MenuAnimation"),
            Self::AppCapture => w!("AppCaptureEnabled"),
            Self::GameDvr => w!("GameDVR_Enabled"),
            Self::MenuDelay => w!("MenuShowDelay"),
            Self::PointerAccel => w!("PointerAcceleration"),
            Self::StickyHotkey => w!("StickyKeysHotkey"),
            Self::FilterHotkey => w!("FilterKeysHotkey"),
            Self::ToggleHotkey => w!("ToggleKeysHotkey"),
            Self::SwapEffect => w!("DirectXUserGlobalSettings"),
            Self::BackgroundApps => w!("GlobalUserDisabled"),
            Self::Transparency => w!("EnableTransparency"),
            Self::SilentApps => w!("SilentInstalledAppsEnabled"),
            Self::PaneSuggestions => w!("SystemPaneSuggestionsEnabled"),
            Self::SoftLanding => w!("SoftLandingEnabled"),
            Self::StartSuggestions => w!("SubscribedContent-338388Enabled"),
            Self::Tips => w!("SubscribedContent-338389Enabled"),
            Self::SettingsContent => w!("SubscribedContent-338393Enabled"),
            Self::SettingsSuggested => w!("SubscribedContent-353694Enabled"),
            Self::SettingsOffers => w!("SubscribedContent-353696Enabled"),
            Self::BingSearch => w!("BingSearchEnabled"),
            Self::SearchHighlights => w!("IsDynamicSearchBoxEnabled"),
            Self::EndTask => w!("TaskbarEndTask"),
            // Sensor de almacenamiento: activo, temporales, papelera y Descargas.
            Self::SenseOn => w!("01"),
            Self::SenseTemp => w!("04"),
            Self::SenseBin => w!("08"),
            Self::SenseDownloads => w!("32"),
            Self::PowerMode => w!("PowerMode"),
            Self::RepeatDelay => w!("KeyboardDelay"),
            Self::RepeatSpeed => w!("KeyboardSpeed"),
            Self::ListAnimation => w!("ComboBoxAnimation"),
            Self::SelectionFade => w!("SelectionFade"),
            Self::TipAnimation => w!("TooltipAnimation"),
            Self::TaskbarMotion => w!("TaskbarAnimations"),
            Self::AdvertisingId => w!("Enabled"),
            Self::Tailored => w!("TailoredExperiencesWithDiagnosticDataEnabled"),
            Self::Surveys => w!("NumberOfSIUFInPeriod"),
        }
    }
    fn code(self) -> u8 {
        match self {
            Self::Game => 1,
            Self::GamePermission => 2,
            Self::Scheme => 3,
            Self::Minimize => 4,
            Self::Menu => 5,
            Self::HistoryCapture => 6,
            Self::RestartApps => 7,
            Self::AppCapture => 8,
            Self::GameDvr => 9,
            Self::MenuDelay => 10,
            Self::PointerAccel => 11,
            Self::StickyHotkey => 12,
            Self::FilterHotkey => 13,
            Self::ToggleHotkey => 14,
            Self::SwapEffect => 15,
            Self::BackgroundApps => 16,
            Self::Transparency => 17,
            Self::SilentApps => 18,
            Self::PaneSuggestions => 19,
            Self::SoftLanding => 20,
            Self::StartSuggestions => 21,
            Self::Tips => 22,
            Self::SettingsContent => 23,
            Self::SettingsSuggested => 24,
            Self::SettingsOffers => 25,
            Self::BingSearch => 26,
            Self::SearchHighlights => 27,
            Self::EndTask => 28,
            Self::SenseOn => 29,
            Self::SenseTemp => 30,
            Self::SenseBin => 31,
            Self::SenseDownloads => 32,
            Self::PowerMode => 33,
            Self::RepeatDelay => 34,
            Self::RepeatSpeed => 35,
            Self::ListAnimation => 36,
            Self::SelectionFade => 37,
            Self::TipAnimation => 38,
            Self::TaskbarMotion => 39,
            Self::AdvertisingId => 40,
            Self::Tailored => 41,
            Self::Surveys => 42,
        }
    }
    /// Efectos visuales que Windows entrega como sí o no.
    fn effect(self) -> bool {
        matches!(
            self,
            Self::Minimize
                | Self::Menu
                | Self::ListAnimation
                | Self::SelectionFade
                | Self::TipAnimation
        )
    }
    /// Ajustes de teclado, mouse y menús del Panel de control.
    fn control(self) -> bool {
        self.limit().is_some()
            || matches!(
                self,
                Self::PointerAccel | Self::StickyHotkey | Self::FilterHotkey | Self::ToggleHotkey
            )
    }
}

// Una sola instancia puede confirmar cambios a la vez. Este bloqueo no se
// mantiene abierto durante la revisión ni mientras la app está inactiva.
pub(super) struct Lock(HANDLE);
impl Lock {
    pub fn acquire() -> Result<Self> {
        Self::named(w!("Local\\Pulso.Optimizer.V1"))
    }
    pub fn fps() -> Result<Self> {
        Self::named(w!("Local\\Pulso.FpsSession.V1"))
    }
    fn named(name: PCWSTR) -> Result<Self> {
        unsafe {
            let h = CreateMutexW(None, false, name).map_err(|_| Failure::Busy)?;
            match WaitForSingleObject(h, 0) {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Self(h)),
                _ => {
                    let _ = CloseHandle(h);
                    Err(Failure::Busy)
                }
            }
        }
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

fn read_reg<const N: usize>(
    path: PCWSTR,
    key: Key,
    kind: REG_ROUTINE_FLAGS,
) -> Result<Option<[u8; N]>> {
    let mut bytes = [0u8; N];
    let mut n = N as u32;
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            path,
            key.name(),
            kind,
            None,
            Some(bytes.as_mut_ptr().cast()),
            Some(&mut n),
        )
    };
    match code {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
        ERROR_SUCCESS if n == N as u32 => Ok(Some(bytes)),
        _ => Err(Failure::Read),
    }
}
fn write_reg(path: PCWSTR, key: Key, kind: REG_VALUE_TYPE, data: Option<&[u8]>) -> Result<()> {
    let code = unsafe {
        if let Some(bytes) = data {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                path,
                key.name(),
                kind.0,
                Some(bytes.as_ptr().cast()),
                bytes.len() as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, path, key.name())
        }
    };
    code.ok().map_err(|_| Failure::Write)
}
/// Lee un texto corto del registro. Un texto demasiado largo se rechaza.
pub(super) fn read_string(root: HKEY, path: PCWSTR, name: PCWSTR) -> Result<Option<String>> {
    let mut buf = [0u16; graphics::MAX_TEXT + 1];
    let mut n = size_of_val(&buf) as u32;
    let code = unsafe {
        RegGetValueW(
            root,
            path,
            name,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut n),
        )
    };
    match code {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
        ERROR_SUCCESS => {
            let len = (n as usize / 2).min(buf.len());
            let end = buf[..len].iter().position(|c| *c == 0).unwrap_or(len);
            String::from_utf16(&buf[..end])
                .map(Some)
                .map_err(|_| Failure::Read)
        }
        _ => Err(Failure::Read),
    }
}
/// Escribe o borra un texto en el perfil del usuario.
pub(super) fn write_string(path: PCWSTR, name: PCWSTR, text: Option<&str>) -> Result<()> {
    let code = unsafe {
        if let Some(t) = text {
            let wide: Vec<u16> = t.encode_utf16().chain([0]).collect();
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                path,
                name,
                REG_SZ.0,
                Some(wide.as_ptr().cast()),
                (wide.len() * 2) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, path, name)
        }
    };
    code.ok().map_err(|_| Failure::Write)
}
fn read_text(path: PCWSTR, key: Key) -> Result<Option<String>> {
    read_string(HKEY_CURRENT_USER, path, key.name())
}
fn write_text(path: PCWSTR, key: Key, text: Option<&str>) -> Result<()> {
    write_string(path, key.name(), text)
}
/// Avisa a Explorer y a las demás ventanas para que apliquen el cambio sin reiniciar.
fn announce(area: PCWSTR) {
    unsafe {
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(area.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            150,
            None,
        );
    }
}
/// Compilación de Windows, leída una vez del registro de solo lectura del sistema.
pub(super) fn windows_build() -> u32 {
    static BUILD: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *BUILD.get_or_init(|| {
        let mut buf = [0u16; 16];
        let mut n = size_of_val(&buf) as u32;
        let code = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
                w!("CurrentBuildNumber"),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut n),
            )
        };
        if code != ERROR_SUCCESS {
            return 0;
        }
        let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
            .trim()
            .parse()
            .unwrap_or(0)
    })
}
type GetMode = unsafe extern "system" fn(*mut GUID) -> u32;
type SetMode = unsafe extern "system" fn(*const GUID) -> u32;
/// Funciones del modo de energía. Se cargan al vuelo porque las versiones
/// anteriores de Windows no las tienen y la app debe seguir abriéndose.
fn power_mode_api() -> Option<(GetMode, SetMode)> {
    static API: std::sync::OnceLock<Option<(usize, usize)>> = std::sync::OnceLock::new();
    let (get, set) = (*API.get_or_init(|| unsafe {
        let lib = LoadLibraryExW(w!("powrprof.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let get = GetProcAddress(lib, s!("PowerGetUserConfiguredACPowerMode"))?;
        let set = GetProcAddress(lib, s!("PowerSetUserConfiguredACPowerMode"))?;
        Some((get as usize, set as usize))
    }))?;
    // SAFETY: firmas documentadas en powersetting.h para estas dos funciones.
    unsafe {
        Some((
            std::mem::transmute::<usize, GetMode>(get),
            std::mem::transmute::<usize, SetMode>(set),
        ))
    }
}
fn power_mode() -> Result<Value> {
    let (get, _) = power_mode_api().ok_or(Failure::Unsupported)?;
    let mut guid = GUID::zeroed();
    if unsafe { get(&mut guid) } != ERROR_SUCCESS.0 {
        return Err(Failure::Read);
    }
    Ok(Value::Scheme(guid.to_u128()))
}
fn encode(key: Key, value: Value) -> [u8; 24] {
    let mut out = [0u8; 24];
    out[0..3].copy_from_slice(b"PS1");
    out[3] = key.code();
    match value {
        Value::Default => {}
        Value::Flag(b) => out[4] = 1 + u8::from(b),
        Value::Scheme(id) => {
            out[4] = 3;
            out[8..].copy_from_slice(&id.to_le_bytes());
        }
        Value::Number(n) => {
            out[4] = 4;
            out[8..12].copy_from_slice(&n.to_le_bytes());
        }
    }
    out
}
fn decode(key: Key, buf: [u8; 24]) -> Result<Value> {
    let v = match buf[4] {
        0 => Value::Default,
        1 => Value::Flag(false),
        2 => Value::Flag(true),
        3 => Value::Scheme(u128::from_le_bytes(
            buf[8..].try_into().map_err(|_| Failure::Backup)?,
        )),
        4 => Value::Number(u32::from_le_bytes(
            buf[8..12].try_into().map_err(|_| Failure::Backup)?,
        )),
        _ => return Err(Failure::Backup),
    };
    if key.accepts(v) && buf == encode(key, v) {
        Ok(v)
    } else {
        Err(Failure::Backup)
    }
}
fn active_scheme() -> Result<Value> {
    let mut ptr = std::ptr::null_mut();
    unsafe {
        PowerGetActiveScheme(None, &mut ptr)
            .ok()
            .map_err(|_| Failure::Read)?;
        if ptr.is_null() {
            return Err(Failure::Read);
        }
        let id = (*ptr).to_u128();
        let _ = LocalFree(Some(HLOCAL(ptr.cast())));
        Ok(Value::Scheme(id))
    }
}
fn animation(key: Key, write: Option<bool>) -> Result<Value> {
    let flags = if write.is_some() {
        SPIF_UPDATEINIFILE | SPIF_SENDCHANGE
    } else {
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)
    };
    let failure = if write.is_some() {
        Failure::Write
    } else {
        Failure::Read
    };
    unsafe {
        match key {
            Key::Minimize => {
                let mut info = ANIMATIONINFO {
                    cbSize: size_of::<ANIMATIONINFO>() as u32,
                    iMinAnimate: i32::from(write.unwrap_or(false)),
                };
                let action = if write.is_some() {
                    SPI_SETANIMATION
                } else {
                    SPI_GETANIMATION
                };
                SystemParametersInfoW(action, info.cbSize, Some((&raw mut info).cast()), flags)
                    .map_err(|_| failure)?;
                Ok(Value::Flag(info.iMinAnimate != 0))
            }
            _ => {
                let (get, set) = match key {
                    Key::Menu => (SPI_GETMENUANIMATION, SPI_SETMENUANIMATION),
                    Key::ListAnimation => (SPI_GETCOMBOBOXANIMATION, SPI_SETCOMBOBOXANIMATION),
                    Key::SelectionFade => (SPI_GETSELECTIONFADE, SPI_SETSELECTIONFADE),
                    Key::TipAnimation => (SPI_GETTOOLTIPANIMATION, SPI_SETTOOLTIPANIMATION),
                    _ => return Err(failure),
                };
                let mut value = BOOL::default();
                if let Some(enabled) = write {
                    // Estas escrituras reciben el booleano por valor en pvParam.
                    let bit = std::ptr::without_provenance_mut(usize::from(enabled));
                    SystemParametersInfoW(set, 0, Some(bit), flags).map_err(|_| failure)?;
                    value = enabled.into();
                } else {
                    SystemParametersInfoW(get, 0, Some((&raw mut value).cast()), flags)
                        .map_err(|_| failure)?;
                }
                Ok(Value::Flag(value.as_bool()))
            }
        }
    }
}

/// Bit de atajo de teclado en STICKYKEYS, FILTERKEYS y TOGGLEKEYS.
const HOTKEY_ACTIVE: u32 = 4;

/// Ajustes de entrada de Windows. Se leen y escriben con SystemParametersInfoW
/// y se guardan en el perfil del usuario, igual que el Panel de control.
fn input(key: Key, write: Option<Value>) -> Result<Value> {
    let failure = if write.is_some() {
        Failure::Write
    } else {
        Failure::Read
    };
    let save = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;
    let none = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
    unsafe {
        match (key, write) {
            (Key::MenuDelay | Key::RepeatDelay | Key::RepeatSpeed, write) => {
                let (get, set) = match key {
                    Key::MenuDelay => (SPI_GETMENUSHOWDELAY, SPI_SETMENUSHOWDELAY),
                    Key::RepeatDelay => (SPI_GETKEYBOARDDELAY, SPI_SETKEYBOARDDELAY),
                    _ => (SPI_GETKEYBOARDSPEED, SPI_SETKEYBOARDSPEED),
                };
                let mut number = 0u32;
                match write {
                    None => {
                        SystemParametersInfoW(get, 0, Some((&raw mut number).cast()), none)
                            .map_err(|_| failure)?;
                    }
                    Some(Value::Number(n)) => {
                        SystemParametersInfoW(set, n, None, save).map_err(|_| failure)?;
                        number = n;
                    }
                    Some(_) => return Err(failure),
                }
                Ok(Value::Number(number))
            }
            (Key::PointerAccel, write) => {
                // Umbral 1, umbral 2 y aceleración. La aceleración 0 la desactiva.
                let mut mouse = [0i32; 3];
                SystemParametersInfoW(SPI_GETMOUSE, 0, Some(mouse.as_mut_ptr().cast()), none)
                    .map_err(|_| failure)?;
                if let Some(value) = write {
                    let Value::Flag(on) = value else {
                        return Err(failure);
                    };
                    mouse[2] = i32::from(on);
                    if on && mouse[0] == 0 && mouse[1] == 0 {
                        // Valores de Windows al activar «Mejorar precisión del puntero».
                        mouse[0] = 6;
                        mouse[1] = 10;
                    }
                    SystemParametersInfoW(SPI_SETMOUSE, 0, Some(mouse.as_mut_ptr().cast()), save)
                        .map_err(|_| failure)?;
                }
                Ok(Value::Flag(mouse[2] != 0))
            }
            (Key::StickyHotkey | Key::FilterHotkey | Key::ToggleHotkey, write) => {
                // STICKYKEYS y TOGGLEKEYS ocupan 2 enteros; FILTERKEYS, 6.
                let (get, set, len) = match key {
                    Key::StickyHotkey => (SPI_GETSTICKYKEYS, SPI_SETSTICKYKEYS, 2),
                    Key::FilterHotkey => (SPI_GETFILTERKEYS, SPI_SETFILTERKEYS, 6),
                    _ => (SPI_GETTOGGLEKEYS, SPI_SETTOGGLEKEYS, 2),
                };
                let mut data = [0u32; 6];
                data[0] = len as u32 * 4;
                SystemParametersInfoW(get, data[0], Some(data.as_mut_ptr().cast()), none)
                    .map_err(|_| failure)?;
                if let Some(value) = write {
                    let Value::Flag(on) = value else {
                        return Err(failure);
                    };
                    // Solo cambia el atajo. La función en sí sigue como estaba.
                    data[1] = if on {
                        data[1] | HOTKEY_ACTIVE
                    } else {
                        data[1] & !HOTKEY_ACTIVE
                    };
                    SystemParametersInfoW(set, data[0], Some(data.as_mut_ptr().cast()), save)
                        .map_err(|_| failure)?;
                }
                Ok(Value::Flag(data[1] & HOTKEY_ACTIVE != 0))
            }
            _ => Err(failure),
        }
    }
}

impl Windows {
    fn write(&self, key: Key, value: Value) -> Result<()> {
        match (key, value) {
            (Key::PowerMode, Value::Scheme(id)) => {
                let (_, set) = power_mode_api().ok_or(Failure::Unsupported)?;
                match unsafe { set(&GUID::from_u128(id)) } {
                    0 => Ok(()),
                    _ => Err(Failure::Write),
                }
            }
            (Key::SwapEffect, Value::Flag(_) | Value::Default) => {
                let text = read_text(key.path(), key)?;
                let next = graphics::with_windowed(text.as_deref(), value)?;
                write_text(key.path(), key, next.as_deref())
            }
            (Key::Scheme, Value::Scheme(id)) if self.available(id) => unsafe {
                PowerSetActiveScheme(None, Some(&GUID::from_u128(id)))
                    .ok()
                    .map_err(|_| Failure::Write)
            },
            (_, Value::Flag(b)) if key.effect() => animation(key, Some(b)).map(|_| ()),
            (_, v) if key.control() && key.accepts(v) => input(key, Some(v)).map(|_| ()),
            (_, Value::Flag(b)) if key.optional() => write_reg(
                key.path(),
                key,
                REG_DWORD,
                Some(&u32::from(b).to_le_bytes()),
            ),
            (_, Value::Number(n)) if key.optional() && key.accepts(value) => {
                write_reg(key.path(), key, REG_DWORD, Some(&n.to_le_bytes()))
            }
            (_, Value::Default) if key.optional() => write_reg(key.path(), key, REG_DWORD, None),
            _ => Err(Failure::Unavailable),
        }
    }
}

impl System for Windows {
    fn current(&self, key: Key) -> Result<Value> {
        match key {
            Key::Scheme => active_scheme(),
            _ if key.effect() => animation(key, None),
            _ if key.control() => input(key, None),
            Key::SwapEffect => graphics::windowed(read_text(key.path(), key)?.as_deref()),
            Key::PowerMode => power_mode(),
            _ => match read_reg(key.path(), key, RRF_RT_REG_DWORD)?.map(u32::from_le_bytes) {
                None => Ok(Value::Default),
                Some(b @ 0..=1) => Ok(Value::Flag(b == 1)),
                Some(n) if key.accepts(Value::Number(n)) => Ok(Value::Number(n)),
                _ => Err(Failure::Read),
            },
        }
    }
    fn backup(&self, key: Key) -> Result<Option<Value>> {
        read_reg(BACKUPS, key, RRF_RT_REG_BINARY)
            .map_err(|_| Failure::Backup)?
            .map(|buf| decode(key, buf))
            .transpose()
    }
    fn save(&mut self, key: Key, value: Option<Value>) -> Result<()> {
        let data = value.map(|v| encode(key, v));
        write_reg(
            BACKUPS,
            key,
            REG_BINARY,
            data.as_ref().map(|b| b.as_slice()),
        )
        .map_err(|_| Failure::Backup)
    }
    fn set(&mut self, key: Key, value: Value) -> Result<()> {
        let done = self.write(key, value);
        if done.is_ok() {
            match key {
                Key::Transparency => announce(w!("ImmersiveColorSet")),
                Key::TaskbarMotion => announce(w!("TraySettings")),
                _ => {}
            }
        }
        done
    }
    fn build(&self) -> u32 {
        windows_build()
    }
    fn available(&self, id: u128) -> bool {
        let mut guid = GUID::zeroed();
        for index in 0..256 {
            let mut len = size_of::<GUID>() as u32;
            let status = unsafe {
                PowerEnumerate(
                    None,
                    None,
                    None,
                    ACCESS_SCHEME,
                    index,
                    Some((&raw mut guid).cast()),
                    &mut len,
                )
            };
            if status != ERROR_SUCCESS || len != size_of::<GUID>() as u32 {
                return false;
            }
            if guid.to_u128() == id {
                return true;
            }
        }
        false
    }
    fn scheme_name(&self, id: u128) -> String {
        if id == HIGH {
            return "Alto rendimiento".into();
        }
        if id == GUID_TYPICAL_POWER_SAVINGS.to_u128() {
            return "Equilibrado".into();
        }
        if id == GUID_MAX_POWER_SAVINGS.to_u128() {
            return "Economizador".into();
        }
        match id {
            BEST_PERFORMANCE => return "Máximo rendimiento".into(),
            BETTER_PERFORMANCE => return "Mejor rendimiento".into(),
            BEST_EFFICIENCY => return "Máxima eficiencia".into(),
            0 => return "Equilibrado".into(),
            _ => {}
        }
        let mut buf = [0u16; 256];
        let mut n = size_of_val(&buf) as u32;
        let status = unsafe {
            PowerReadFriendlyName(
                None,
                Some(&GUID::from_u128(id)),
                None,
                None,
                Some(buf.as_mut_ptr().cast()),
                &mut n,
            )
        };
        if status != ERROR_SUCCESS {
            return "Plan personalizado".into();
        }
        let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
            .chars()
            .filter(|x| !x.is_control())
            .take(32)
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Shortcut {
    Graphics,
    Captures,
    Startup,
    Game,
    Apps,
    Notifications,
    /// Asistente de concentración de Windows 10.
    Focus,
    Display,
    Update,
    /// Opciones de rendimiento de Windows, donde está la memoria virtual.
    Memory,
    NvidiaDrivers,
    AmdDrivers,
    IntelDrivers,
    /// La última versión publicada de AdolfCleanner.
    Release,
}
/// Abre una herramienta de Windows por su ruta completa.
fn open_tool(name: &str) -> bool {
    let Some(windows) = crate::monitor::windows_dir() else {
        return false;
    };
    let tool = HSTRING::from(windows.join("System32").join(name).as_os_str());
    let h = unsafe { ShellExecuteW(None, w!("open"), &tool, None, None, SW_SHOWNORMAL) };
    (h.0 as isize) > 32
}
impl Shortcut {
    pub fn open(self) -> bool {
        let uri = match self {
            Self::Graphics => w!("ms-settings:display-advancedgraphics"),
            Self::Captures => w!("ms-settings:gaming-gamedvr"),
            Self::Startup => w!("ms-settings:startupapps"),
            Self::Game => w!("ms-settings:gaming-gamemode"),
            Self::Apps => w!("ms-settings:appsfeatures"),
            Self::Notifications => w!("ms-settings:notifications"),
            Self::Focus => w!("ms-settings:quiethours"),
            Self::Display => w!("ms-settings:display-advanced"),
            Self::Update => w!("ms-settings:windowsupdate"),
            Self::Memory => return open_tool("SystemPropertiesPerformance.exe"),
            // Páginas oficiales de controladores de cada fabricante.
            Self::NvidiaDrivers => w!("https://www.nvidia.com/drivers/"),
            Self::AmdDrivers => w!("https://www.amd.com/en/support/download/drivers.html"),
            Self::IntelDrivers => w!("https://www.intel.com/content/www/us/en/support/detect.html"),
            Self::Release => w!("https://github.com/Adolfius77/AdolfCleanner/releases/latest"),
        };
        let h = unsafe { ShellExecuteW(None, w!("open"), uri, None, None, SW_SHOWNORMAL) };
        (h.0 as isize) > 32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backup_data_is_typed() {
        for (key, v) in [
            (Key::Game, Value::Default),
            (Key::Menu, Value::Flag(true)),
            (Key::Scheme, Value::Scheme(HIGH)),
            (Key::Tailored, Value::Number(crate::optimize::UNDECIDED)),
        ] {
            let mut bytes = encode(key, v);
            assert_eq!(decode(key, bytes), Ok(v));
            assert_eq!(decode(Key::GamePermission, bytes), Err(Failure::Backup));
            bytes[2] = 0;
            assert_eq!(decode(key, bytes), Err(Failure::Backup));
        }
    }
}
