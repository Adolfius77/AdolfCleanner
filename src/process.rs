//! La identidad de una aplicación incluye su hora de creación. Una vez aplicado
//! un cambio conservamos el handle, sin volver a resolver el PID para restaurar.
pub mod lane;
use crate::{
    i18n::{decimal, percent},
    monitor::{ticks, windows_dir},
};
use std::{collections::BTreeMap, path::PathBuf};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{
            Dwm::*,
            Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow},
        },
        Security::*,
        System::{ProcessStatus::*, Threading::*},
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, PWSTR},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Id {
    pub pid: u32,
    born: u64,
}
#[cfg(test)]
impl Id {
    pub fn test(pid: u32) -> Self {
        Self { pid, born: 1 }
    }
}
#[derive(Clone, Debug)]
pub struct App {
    pub id: Id,
    pub name: String,
    pub path: String,
    pub ram: u64,
    pub class: u32,
    pub cpu: Option<f32>,
    /// Instalado en una biblioteca de juegos o abierto a pantalla completa.
    pub game: bool,
    cpu_ticks: u64,
    total_ticks: Option<u64>,
}

// Carpetas de bibliotecas conocidas. Los lanzadores y los informes de errores
// que viven en ellas no cuentan como juego.
const GAME_DIRS: [&str; 12] = [
    "\\steamapps\\common\\",
    "\\epic games\\",
    "\\riot games\\",
    "\\xboxgames\\",
    "\\gog games\\",
    "\\gog galaxy\\games\\",
    "\\ea games\\",
    "\\ubisoft game launcher\\games\\",
    "\\rockstar games\\",
    "\\roblox\\versions\\",
    "\\.minecraft\\",
    "\\minecraft launcher\\runtime\\",
];
const NOT_GAMES: [&str; 11] = [
    "launcher",
    "\\riot client\\",
    // Clientes y servicios que viven junto al juego en la misma carpeta.
    "leagueclient",
    "anticheat",
    "webhelper",
    "crashhandler",
    "crashreport",
    "crashpad",
    "setup",
    "redist",
    "uninstall",
];
pub fn likely_game(path: &str) -> bool {
    GAME_DIRS.iter().any(|d| path.to_lowercase().contains(d)) && !helper(path)
}
/// Lanzadores, antitrampas, informes de errores e instaladores que viven
/// junto a los juegos.
pub fn helper(path: &str) -> bool {
    let path = path.to_lowercase();
    NOT_GAMES.iter().any(|n| path.contains(n))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Game,
    Background,
}
impl Mode {
    fn class(self) -> PROCESS_CREATION_FLAGS {
        match self {
            Self::Game => ABOVE_NORMAL_PRIORITY_CLASS,
            Self::Background => BELOW_NORMAL_PRIORITY_CLASS,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Game => "Modo juego",
            Self::Background => "Segundo plano",
        }
    }
}
impl App {
    pub fn display_name(&self) -> String {
        let name = self.name.trim_end_matches(".exe").trim_end_matches(".EXE");
        let mut chars = name.chars();
        let Some(initial) = chars.next() else {
            return self.name.clone();
        };
        format!("{}{}", initial.to_uppercase(), chars.as_str())
    }
    #[cfg(test)]
    pub fn sample(pid: u32, name: &str, ram: u64, game: bool) -> Self {
        Self {
            id: Id { pid, born: 1 },
            name: name.into(),
            path: format!(r"C:\Apps\{name}"),
            ram,
            class: NORMAL_PRIORITY_CLASS.0,
            cpu: None,
            game,
            cpu_ticks: 0,
            total_ticks: None,
        }
    }
    pub fn usage(&self) -> String {
        self.cpu
            .map(|share| percent(decimal(share, 1)))
            .unwrap_or_else(|| "—".into())
    }
    pub fn normal(&self) -> bool {
        self.class == NORMAL_PRIORITY_CLASS.0
    }
    pub fn level(&self) -> &'static str {
        match PROCESS_CREATION_FLAGS(self.class) {
            ABOVE_NORMAL_PRIORITY_CLASS => "Preferente",
            BELOW_NORMAL_PRIORITY_CLASS => "Reducida",
            NORMAL_PRIORITY_CLASS => "Normal",
            _ => "Personalizada",
        }
    }
}
struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Ventana sin barra de título que cubre todo su monitor, como un juego en
/// pantalla completa o en ventana sin bordes.
unsafe fn covers_monitor(hwnd: HWND) -> bool {
    unsafe {
        let caption = WS_CAPTION.0 as isize;
        if IsIconic(hwnd).as_bool() || GetWindowLongPtrW(hwnd, GWL_STYLE) & caption == caption {
            return false;
        }
        let mut r = RECT::default();
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if monitor.is_invalid()
            || GetWindowRect(hwnd, &mut r).is_err()
            || !GetMonitorInfoW(monitor, &mut info).as_bool()
        {
            return false;
        }
        let m = info.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

/// Procesos con ventanas visibles y si alguna ocupa toda la pantalla.
fn visible() -> BTreeMap<u32, bool> {
    unsafe extern "system" fn collect(hwnd: HWND, param: LPARAM) -> BOOL {
        // EnumWindows es síncrona. El mapa existe durante toda la llamada.
        unsafe {
            let mut cloaked = 0u32;
            if IsWindowVisible(hwnd).as_bool()
                && GetWindow(hwnd, GW_OWNER).is_err()
                && GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW.0 as isize == 0
                && GetWindowTextLengthW(hwnd) > 0
            {
                let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if cloaked == 0 && pid != 0 && pid != GetCurrentProcessId() {
                    let full = covers_monitor(hwnd);
                    *(*(param.0 as *mut BTreeMap<u32, bool>))
                        .entry(pid)
                        .or_default() |= full;
                }
            }
        }
        true.into()
    }
    let mut pids = BTreeMap::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM((&raw mut pids) as isize));
    }
    pids
}

struct User {
    data: Vec<usize>,
    elevated: bool,
}
fn user(process: HANDLE) -> Option<User> {
    let mut handle = HANDLE::default();
    unsafe {
        OpenProcessToken(process, TOKEN_QUERY, &mut handle).ok()?;
        let token = Owned(handle);
        let mut elevation = TOKEN_ELEVATION::default();
        let mut n = 0;
        GetTokenInformation(
            token.0,
            TokenElevation,
            Some((&raw mut elevation).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut n,
        )
        .ok()?;

        // TOKEN_USER contiene un puntero al SID alojado en este mismo búfer alineado.
        let mut buf = vec![0usize; 128];
        GetTokenInformation(
            token.0,
            TokenUser,
            Some(buf.as_mut_ptr().cast()),
            size_of_val(buf.as_slice()) as u32,
            &mut n,
        )
        .ok()?;
        Some(User {
            data: buf,
            elevated: elevation.TokenIsElevated != 0,
        })
    }
}
fn same_user(a: &User, b: &User) -> bool {
    if b.elevated && !a.elevated {
        return false;
    }
    unsafe {
        let sid = |v: &[usize]| (*v.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        EqualSid(sid(&a.data), sid(&b.data)).is_ok()
    }
}

fn inspect(pid: u32, mine: &User, write: bool) -> Option<(Owned, App)> {
    let mut rights = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
    if write {
        rights |= PROCESS_SET_INFORMATION;
    }
    unsafe {
        let h = Owned(OpenProcess(rights, false, pid).ok()?);
        let mut critical = BOOL::default();
        IsProcessCritical(h.0, &mut critical).ok()?;
        if critical.as_bool() || !same_user(mine, &user(h.0)?) {
            return None;
        }
        let mut path = [0u16; 2048];
        let mut n = path.len() as u32;
        QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut n)
            .ok()?;
        let path = String::from_utf16(&path[..n as usize]).ok()?;
        let lower = PathBuf::from(path.to_lowercase());
        if lower.starts_with(windows_dir()?.to_string_lossy().to_lowercase())
            || !lower.is_absolute()
        {
            return None;
        }
        let name = std::path::Path::new(&path)
            .file_name()?
            .to_str()?
            .to_owned();
        let (mut birth, mut exit, mut kernel, mut time) = Default::default();
        GetProcessTimes(h.0, &mut birth, &mut exit, &mut kernel, &mut time).ok()?;
        let id = Id {
            pid,
            born: ticks(birth),
        };
        let mut mem = PROCESS_MEMORY_COUNTERS::default();
        let _ = GetProcessMemoryInfo(h.0, &mut mem, size_of::<PROCESS_MEMORY_COUNTERS>() as u32);
        let class = GetPriorityClass(h.0);
        if class == 0 {
            return None;
        }
        let game = likely_game(&path);
        Some((
            h,
            App {
                id,
                name,
                path,
                ram: mem.WorkingSetSize as u64,
                class,
                cpu: None,
                game,
                cpu_ticks: ticks(kernel) + ticks(time),
                total_ticks: None,
            },
        ))
    }
}

/// Excluye también las distribuciones con versión en el nombre del archivo.
fn own_build(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower == "adolfcleanner.exe" {
        return true;
    }
    let Some(version) = lower
        .strip_prefix("adolfcleanner-")
        .and_then(|s| s.strip_suffix(".exe"))
    else {
        return false;
    };
    let mut parts = version.split('.');
    (0..3).all(|_| {
        parts
            .next()
            .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
    }) && parts.next().is_none()
}

/// Alguno de estos programas sigue abierto, aunque no muestre ninguna ventana.
/// Los nombres van sin extensión. Si Windows no da la lista se supone que sí.
pub fn running(names: &[&str]) -> bool {
    if names.is_empty() {
        return false;
    }
    let mut pids = vec![0u32; 8192];
    let mut bytes = 0;
    let size = size_of_val(pids.as_slice()) as u32;
    if unsafe { EnumProcesses(pids.as_mut_ptr(), size, &mut bytes) }.is_err() {
        return true;
    }
    pids.truncate(bytes as usize / size_of::<u32>());
    pids.into_iter().filter(|&pid| pid != 0).any(|pid| {
        image(pid).is_some_and(|path| {
            std::path::Path::new(&path)
                .file_stem()
                .is_some_and(|stem| names.iter().any(|n| stem.eq_ignore_ascii_case(n)))
        })
    })
}
fn image(pid: u32) -> Option<String> {
    unsafe {
        let h = Owned(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
        let mut path = [0u16; 2048];
        let mut n = path.len() as u32;
        QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut n)
            .ok()?;
        String::from_utf16(&path[..n as usize]).ok()
    }
}

pub fn list() -> Vec<App> {
    refresh(&[], &[])
}
pub fn refresh(before: &[App], changes: &[Change]) -> Vec<App> {
    #[cfg(test)]
    if let Some(apps) = crate::example::apps() {
        return apps;
    }
    let Some(me) = user(unsafe { GetCurrentProcess() }) else {
        return Vec::new();
    };
    let mut apps: Vec<_> = visible()
        .into_iter()
        .filter_map(|(pid, full)| {
            let (_, mut app) = inspect(pid, &me, false)?;
            // Otra copia de AdolfCleanner tampoco se ofrece para ajustar.
            if own_build(&app.name) {
                return None;
            }
            app.game |= full;
            Some(app)
        })
        .collect();
    // Si una app se minimiza a la bandeja, conserva la opción de restaurarla.
    for change in changes {
        let id = change.app.id;
        if !apps.iter().any(|a| a.id == id)
            && let Some((_, app)) = inspect(id.pid, &me, false)
            && app.id == id
        {
            apps.push(app);
        }
    }
    let total = crate::monitor::total_ticks();
    for app in &mut apps {
        app.total_ticks = total;
        if let Some(old) = before.iter().find(|a| a.id == app.id)
            && let Some((now, start)) = total.zip(old.total_ticks)
        {
            let elapsed = now.saturating_sub(start);
            if elapsed >= 1_000_000 {
                app.cpu = Some(
                    (100. * app.cpu_ticks.saturating_sub(old.cpu_ticks) as f32 / elapsed as f32)
                        .min(100.),
                );
            } else {
                app.cpu = old.cpu;
                app.cpu_ticks = old.cpu_ticks;
                app.total_ticks = old.total_ticks;
            }
        }
    }
    apps.sort_by_cached_key(|a| a.name.to_lowercase());
    apps
}

pub struct Change {
    handle: Owned,
    pub app: App,
    pub mode: Mode,
    pending: bool,
    performance: Option<(Policy, Policy)>,
    memory: Option<(MEMORY_PRIORITY, MEMORY_PRIORITY)>,
    /// Núcleos y turno en la gráfica de las apps en segundo plano.
    pub lane: lane::Lane,
    /// Bytes que la app dejó de ocupar en RAM al aplicar el perfil.
    pub freed: u64,
}

fn memory_priority(h: HANDLE) -> Option<MEMORY_PRIORITY> {
    let mut info = MEMORY_PRIORITY_INFORMATION::default();
    unsafe {
        GetProcessInformation(
            h,
            ProcessMemoryPriority,
            (&raw mut info).cast(),
            size_of_val(&info) as u32,
        )
        .ok()?;
    }
    Some(info.MemoryPriority)
}
fn set_memory_priority(h: HANDLE, value: MEMORY_PRIORITY) -> bool {
    let info = MEMORY_PRIORITY_INFORMATION {
        MemoryPriority: value,
    };
    unsafe {
        SetProcessInformation(
            h,
            ProcessMemoryPriority,
            (&raw const info).cast(),
            size_of_val(&info) as u32,
        )
        .is_ok()
            && memory_priority(h) == Some(value)
    }
}
fn working_set(h: HANDLE) -> Option<u64> {
    let mut mem = PROCESS_MEMORY_COUNTERS::default();
    unsafe {
        GetProcessMemoryInfo(h, &mut mem, size_of::<PROCESS_MEMORY_COUNTERS>() as u32).ok()?;
    }
    Some(mem.WorkingSetSize as u64)
}
// Conservamos todos los controles originales. Pulso cambia únicamente la
// preferencia de velocidad, sin tocar la resolución de los temporizadores.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Policy {
    control: u32,
    state: u32,
}
impl Policy {
    fn native(self) -> PROCESS_POWER_THROTTLING_STATE {
        PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: self.control,
            StateMask: self.state,
        }
    }
    fn read(h: HANDLE) -> Option<Self> {
        let mut data = Self {
            control: 0,
            state: 0,
        }
        .native();
        unsafe {
            GetProcessInformation(
                h,
                ProcessPowerThrottling,
                (&raw mut data).cast(),
                size_of_val(&data) as u32,
            )
            .ok()?;
        }
        Some(Self {
            control: data.ControlMask,
            state: data.StateMask,
        })
    }
    fn write(self, h: HANDLE) -> bool {
        let data = self.native();
        unsafe {
            SetProcessInformation(
                h,
                ProcessPowerThrottling,
                (&raw const data).cast(),
                size_of_val(&data) as u32,
            )
            .is_ok()
        }
    }
    fn for_mode(self, mode: Mode) -> Self {
        let speed = PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
        Self {
            control: self.control | speed,
            state: if mode == Mode::Game {
                self.state & !speed
            } else {
                self.state | speed
            },
        }
    }
}
impl Change {
    pub fn apply(request: &App, mode: Mode) -> Result<Self, &'static str> {
        const ERROR: &str =
            "La aplicación cambió o Windows no permite el ajuste. Actualiza la lista.";
        if !visible().contains_key(&request.id.pid) {
            return Err(ERROR);
        }
        let mine = user(unsafe { GetCurrentProcess() }).ok_or(ERROR)?;
        let (handle, app) = inspect(request.id.pid, &mine, true).ok_or(ERROR)?;
        if app.id != request.id || app.path != request.path || !app.normal() {
            return Err(ERROR);
        }
        unsafe {
            SetPriorityClass(handle.0, mode.class()).map_err(|_| ERROR)?;
        }
        Ok(Self {
            handle,
            app,
            mode,
            pending: true,
            performance: None,
            memory: None,
            lane: lane::Lane::default(),
            freed: 0,
        })
    }
    /// Juego ficticio para las pruebas de la interfaz: no toca ningún proceso.
    #[cfg(test)]
    pub fn sample(app: App) -> Self {
        Self {
            handle: Owned(HANDLE::default()),
            app,
            mode: Mode::Game,
            pending: false,
            performance: None,
            memory: None,
            lane: lane::Lane::default(),
            freed: 0,
        }
    }
    /// Sus páginas serán las primeras que Windows reutilice si el juego
    /// necesita memoria. Se restaura al terminar la sesión.
    fn lower_memory(&mut self) {
        let h = self.handle.0;
        if let Some(old) = memory_priority(h)
            && old.0 > MEMORY_PRIORITY_LOW.0
            && set_memory_priority(h, MEMORY_PRIORITY_LOW)
        {
            self.memory = Some((old, MEMORY_PRIORITY_LOW));
        }
    }
    /// Pide a Windows que retire de la RAM las páginas que la app no usa ahora.
    /// La app las recupera bajo demanda si vuelve a necesitarlas.
    fn trim(&mut self) {
        let Some(before) = working_set(self.handle.0) else {
            return;
        };
        unsafe {
            // El PID no puede reutilizarse mientras conservemos el handle abierto.
            let rights = PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION;
            let Ok(h) = OpenProcess(rights, false, self.app.id.pid) else {
                return;
            };
            let h = Owned(h);
            if EmptyWorkingSet(h.0).is_err() {
                return;
            }
        }
        if let Some(after) = working_set(self.handle.0) {
            self.freed = before.saturating_sub(after);
        }
    }
    pub fn for_session(app: &App, mode: Mode) -> Result<Self, &'static str> {
        let mut change = Self::apply(app, mode)?;
        let h = change.handle.0;
        if let Some(old) = Policy::read(h) {
            let new = old.for_mode(mode);
            if old != new && new.write(h) {
                if Policy::read(h) == Some(new) {
                    change.performance = Some((old, new));
                } else if !old.write(h) {
                    change.performance = Some((old, new));
                    return Err("No se pudo comprobar el ahorro de energía. Se canceló el ajuste.");
                }
            }
        }
        if mode == Mode::Background {
            change.lower_memory();
            change.trim();
            change.lane = lane::Lane::apply(h);
        }
        Ok(change)
    }
    pub fn has_policy(&self) -> bool {
        self.performance.is_some()
    }
    #[cfg(test)]
    pub fn has_memory(&self) -> bool {
        self.memory.is_some()
    }
    pub fn active(&self) -> bool {
        self.pending && unsafe { WaitForSingleObject(self.handle.0, 0) != WAIT_OBJECT_0 }
    }
    pub fn restore(&mut self) -> bool {
        if self.active() {
            let current = unsafe { GetPriorityClass(self.handle.0) };
            // No volver a cambiar una clase de prioridad que haya elegido otra app.
            let priority_ok = current != 0
                && (current != self.mode.class().0
                    || unsafe {
                        SetPriorityClass(self.handle.0, PROCESS_CREATION_FLAGS(self.app.class))
                    }
                    .is_ok());
            if !self.lane.restore(self.handle.0) {
                return false;
            }
            if let Some((old, applied)) = self.memory {
                let h = self.handle.0;
                // Si otra app eligió otra prioridad de memoria, se respeta.
                if memory_priority(h) == Some(applied) && !set_memory_priority(h, old) {
                    return false;
                }
                self.memory = None;
            }
            if let Some((old, applied)) = self.performance {
                let h = self.handle.0;
                let Some(now) = Policy::read(h) else {
                    return false;
                };
                let speed = PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
                if (now.control ^ applied.control) & speed == 0
                    && (now.state ^ applied.state) & speed == 0
                {
                    let desired = Policy {
                        control: (now.control & !speed) | (old.control & speed),
                        state: (now.state & !speed) | (old.state & speed),
                    };
                    if !desired.write(h) || Policy::read(h) != Some(desired) {
                        return false;
                    }
                }
                self.performance = None;
            }
            if !priority_ok {
                return false;
            }
        }
        self.pending = false;
        true
    }
}
impl Drop for Change {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exclude_versioned_app_without_hiding_other_names() {
        assert!(own_build("AdolfCleanner.exe"));
        assert!(own_build("AdolfCleanner-0.6.1.exe"));
        assert!(!own_build("AdolfCleanner-Helper.exe"));
        assert!(!own_build("AdolfCleanner-1.2.3.4.exe"));
    }
    #[test]
    fn recycled_pid_is_distinct() {
        assert_ne!(Id { pid: 600, born: 1 }, Id { pid: 600, born: 2 });
    }
    #[test]
    fn levels_are_bounded() {
        assert_eq!(Mode::Game.class(), ABOVE_NORMAL_PRIORITY_CLASS);
        assert_eq!(Mode::Background.class(), BELOW_NORMAL_PRIORITY_CLASS);
    }
    #[test]
    fn games_are_recognized_by_library() {
        for path in [
            r"D:\SteamLibrary\steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe",
            r"C:\Program Files\Epic Games\Fortnite\FortniteGame\Binaries\Win64\FortniteClient-Win64-Shipping.exe",
            r"C:\Riot Games\VALORANT\live\VALORANT.exe",
            r"C:\XboxGames\Forza Horizon 5\Content\ForzaHorizon5.exe",
            r"C:\Program Files (x86)\Steam\steamapps\common\Crash Bandicoot\Crash.exe",
        ] {
            assert!(likely_game(path), "{path}");
        }
        for path in [
            r"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
            r"C:\Riot Games\Riot Client\RiotClientServices.exe",
            r"D:\SteamLibrary\steamapps\common\Game\UnityCrashHandler64.exe",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Users\Ana\AppData\Local\Discord\app-1.0\Discord.exe",
        ] {
            assert!(!likely_game(path), "{path}");
        }
    }
    #[test]
    fn own_window_is_excluded() {
        assert!(list().iter().all(|a| a.id.pid != std::process::id()));
    }

    #[test]
    fn restore_test_process_priority() {
        use std::{os::windows::process::CommandExt, process::Command, time::Duration};
        use windows::core::w;
        const CHILD: &str = "PULSO_TEST_CHILD";
        if std::env::var_os(CHILD).is_some() {
            // Ventana no activada, fuera del escritorio, de este proceso de prueba.
            unsafe {
                let hwnd = CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    w!("STATIC"),
                    w!("Pulso QA"),
                    WS_POPUP,
                    -16000,
                    -16000,
                    20,
                    20,
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap();
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                SetTimer(Some(hwnd), 1, 10000, None);
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).0 > 0
                    && msg.message != WM_TIMER
                    && msg.message != WM_CLOSE
                {
                    DispatchMessageW(&msg);
                }
                DestroyWindow(hwnd).unwrap();
            }
            return;
        }
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "process::tests::restore_test_process_priority"])
            .env(CHILD, "1")
            .creation_flags(CREATE_NO_WINDOW.0 | NORMAL_PRIORITY_CLASS.0)
            .spawn()
            .unwrap();
        let find = || list().into_iter().find(|a| a.id.pid == child.id());
        let app = (0..50)
            .find_map(|_| {
                std::thread::sleep(Duration::from_millis(40));
                find()
            })
            .expect("El proceso de prueba debe ser visible");
        let mut wrong = app.clone();
        wrong.id.born += 1;
        assert!(Change::apply(&wrong, Mode::Game).is_err());
        {
            let mut adjustment = Change::apply(&app, Mode::Game).unwrap();
            assert_eq!(find().unwrap().class, ABOVE_NORMAL_PRIORITY_CLASS.0);
            assert!(adjustment.restore());
            assert!(find().unwrap().normal());
        }
        {
            let mine = user(unsafe { GetCurrentProcess() }).unwrap();
            let (h, _) = inspect(app.id.pid, &mine, false).unwrap();
            let before = Policy::read(h.0);
            let memory = memory_priority(h.0);
            let mut adjustment = Change::for_session(&app, Mode::Background).unwrap();
            assert_eq!(find().unwrap().class, BELOW_NORMAL_PRIORITY_CLASS.0);
            println!(
                "Política temporal verificada en proceso de prueba: {} · memoria: {} · liberado: {} B",
                adjustment.has_policy(),
                adjustment.has_memory(),
                adjustment.freed
            );
            if adjustment.has_memory() {
                assert_eq!(memory_priority(h.0), Some(MEMORY_PRIORITY_LOW));
            }
            // El carril del juego también llega a otro proceso y se deshace.
            assert_eq!(
                adjustment.lane.cores,
                lane::plan().reserved > 0,
                "{:?}",
                adjustment.lane
            );
            assert!(adjustment.restore());
            assert!(!adjustment.lane.cores && !adjustment.lane.gpu);
            assert_eq!(Policy::read(h.0), before);
            assert_eq!(memory_priority(h.0), memory);
        }
        assert!(find().unwrap().normal());
        // Perfil completo con un único proceso creado por esta prueba. No
        // aplica preferencias persistentes ni toca la pantalla del usuario.
        let mut state = crate::state::State::new();
        state.fps.pick(app.id, Mode::Background);
        state.fps.pick(app.id, Mode::Game);
        assert!(state.fps.background.is_empty());
        let request = state.fps.request(&state.apps).unwrap();
        assert!(request.screen.is_none() && request.cards.is_empty());
        state.fps.start(request).unwrap();
        assert!(state.fps.active.is_some());
        assert_eq!(find().unwrap().class, ABOVE_NORMAL_PRIORITY_CLASS.0);
        child.kill().unwrap();
        let _ = child.wait();
        state.tick(true);
        assert!(state.fps.active.is_none());
    }
}
