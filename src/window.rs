use crate::{
    preferences::Placement,
    state::{Command, State},
    ui::{self, Target, paint::Canvas},
};
use std::{cell::RefCell, time::Duration};
const JOB_READY: u32 = WM_APP + 1;
const FIT_PREVIEW: u32 = WM_APP + 2;
/// Clics sobre el icono de la bandeja.
const TRAY: u32 = WM_APP + 3;
/// Otra copia de la app pide mostrar esta ventana.
const SHOW: u32 = WM_APP + 4;
const MENU_OPEN: usize = 1;
const MENU_QUIT: usize = 2;
/// Cada cuánto se revisan las tareas y los contadores del sistema.
const TICK: Duration = Duration::from_millis(250);
const TICK_TIMER: usize = 1;
const FRAME_TIMER: usize = 2;
/// Transiciones de la interfaz: unos 60 fotogramas por segundo.
const SMOOTH: u32 = 15;
/// Gráficos y cifras que avanzan solos: 30 fotogramas bastan y ahorran CPU.
const CALM: u32 = 33;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Owned, PCWSTR, Result, w},
};

const APP_ICON: PCWSTR = PCWSTR(std::ptr::without_provenance(1));

/// Recurso común del ejecutable, la barra lateral y la bandeja.
/// Sin LR_SHARED, cada copia de HICON se libera al terminar de usarla.
pub(crate) fn app_icon(px: i32) -> Result<Owned<HICON>> {
    unsafe {
        let module = HINSTANCE(GetModuleHandleW(None)?.0);
        let icon = LoadImageW(Some(module), APP_ICON, IMAGE_ICON, px, px, LR_DEFAULTCOLOR)?;
        Ok(Owned::new(HICON(icon.0)))
    }
}

// El bucle y los recursos Direct2D se quedan en este hilo. try_borrow_mut
// evita aliasing si una función de Windows despacha un mensaje reentrante.
thread_local! {static WINDOW:RefCell<Option<Window>>=const { RefCell::new(None) };}
struct Window {
    state: State,
    canvas: Option<Canvas>,
    targets: Vec<Target>,
    pointer: (f32, f32),
    focus: Option<usize>,
    pressed: Option<Command>,
    /// La ventana está oculta y la app sigue en la bandeja.
    hidden: bool,
    /// El aviso de la bandeja se muestra una vez por sesión.
    told: bool,
    /// Salir desde el menú de la bandeja cierra de verdad.
    quitting: bool,
}

/// Copia un texto en un búfer UTF-16 de tamaño fijo, siempre terminado en cero.
/// DWM recibe los colores en el orden de bytes de COLORREF.
fn set_theme(hwnd: HWND, dark: bool) {
    let colors = ui::palette::for_mode(dark);
    for (attribute, value) in [
        (DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(dark)),
        (DWMWA_CAPTION_COLOR, colors.bg.swap_bytes() >> 8),
        (DWMWA_TEXT_COLOR, colors.text.swap_bytes() >> 8),
    ] {
        unsafe {
            let _ = DwmSetWindowAttribute(hwnd, attribute, (&raw const value).cast(), 4);
        }
    }
}

fn fill<const N: usize>(text: &str) -> [u16; N] {
    let mut out = [0u16; N];
    for (slot, unit) in out.iter_mut().zip(text.encode_utf16().take(N - 1)) {
        *slot = unit;
    }
    out
}
fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}
impl Window {
    /// Oculta la ventana y deja el icono en la bandeja.
    fn hide(&mut self, hwnd: HWND) {
        let mut data = tray_data(hwnd);
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        data.uCallbackMessage = TRAY;
        let Ok(icon) = app_icon(unsafe { GetSystemMetrics(SM_CXSMICON) }) else {
            // Una ventana oculta sin icono no se podría recuperar.
            return;
        };
        data.hIcon = *icon;
        data.szTip = fill("AdolfCleanner");
        if !self.told {
            data.uFlags |= NIF_INFO;
            data.dwInfoFlags = NIIF_INFO;
            data.szInfoTitle = fill("AdolfCleanner");
            data.szInfo = fill(&crate::i18n::tr(
                "Sigue en la bandeja para activar el Perfil FPS al abrir un juego.",
            ));
            self.told = true;
        }
        unsafe {
            if !Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
                // Sin icono no hay forma de volver: la ventana sigue visible.
                return;
            }
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        self.hidden = true;
    }
    fn show(&mut self, hwnd: HWND) {
        unsafe {
            if self.hidden {
                let _ = Shell_NotifyIconW(NIM_DELETE, &tray_data(hwnd));
            }
            let _ = ShowWindow(
                hwnd,
                if IsIconic(hwnd).as_bool() {
                    SW_RESTORE
                } else {
                    SW_SHOW
                },
            );
            let _ = SetForegroundWindow(hwnd);
        }
        self.hidden = false;
    }
    fn tray_menu(&mut self, hwnd: HWND) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            for (id, text) in [(MENU_OPEN, "Abrir AdolfCleanner"), (MENU_QUIT, "Salir")] {
                let label = HSTRING::from(crate::i18n::tr(text).as_ref());
                let _ = AppendMenuW(menu, MF_STRING, id, &label);
            }
            let mut at = POINT::default();
            let _ = GetCursorPos(&mut at);
            // Necesario para que el menú se cierre al hacer clic fuera.
            let _ = SetForegroundWindow(hwnd);
            let choice = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                at.x,
                at.y,
                Some(0),
                hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            match choice.0 as usize {
                MENU_OPEN => self.show(hwnd),
                MENU_QUIT => {
                    self.quitting = true;
                    let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                _ => {}
            }
        }
    }
    fn render(&mut self, hwnd: HWND) -> Result<()> {
        let mut area = RECT::default();
        unsafe {
            GetClientRect(hwnd, &mut area)?;
        }
        if area.right < 1 || area.bottom < 1 {
            return Ok(());
        }
        let (w, h) = (area.right as u32, area.bottom as u32);
        if self.canvas.is_none() {
            self.canvas = Some(Canvas::new(hwnd, w, h)?);
        }
        let Some(c) = self.canvas.as_mut() else {
            return Ok(());
        };
        c.begin(
            w,
            h,
            unsafe { GetDpiForWindow(hwnd) },
            self.state.prefs.dark,
        )?;
        self.targets = ui::draw(c, &mut self.state, self.pointer, self.focus);
        c.end()
    }
    fn tick(&mut self, hwnd: HWND) -> bool {
        self.state
            .tick(self.hidden || unsafe { IsIconic(hwnd) }.as_bool())
    }
    /// Programa el siguiente fotograma mientras quede algo en movimiento. En
    /// reposo no hay temporizador de fotogramas y la ventana no consume nada.
    fn schedule_frame(&self, hwnd: HWND) {
        let pace = self.canvas.as_ref().and_then(|c| {
            if c.motion.moving() {
                Some(SMOOTH)
            } else if c.motion.drifting() {
                Some(CALM)
            } else {
                None
            }
        });
        unsafe {
            match pace {
                Some(ms) => {
                    SetTimer(Some(hwnd), FRAME_TIMER, ms, None);
                }
                None => {
                    let _ = KillTimer(Some(hwnd), FRAME_TIMER);
                }
            }
        }
    }
    fn hit(&self) -> Option<Command> {
        self.targets
            .iter()
            .find(|t| t.0.contains(self.pointer))
            .map(|t| t.1)
    }
    fn execute(&mut self, cmd: Command) {
        self.state.handle(cmd);
        self.pressed = None;
        self.focus = None;
        self.targets.clear();
    }
    /// Ctrl+Tab y Ctrl+Mayús+Tab recorren las pestañas de Juegos y de
    /// Optimizar PC, como en un navegador.
    fn next_tab(&self, vk: VIRTUAL_KEY) -> Option<Command> {
        use crate::state::Page;
        let s = &self.state;
        if vk != VK_TAB || s.dialog.is_some() || unsafe { GetKeyState(VK_CONTROL.0 as i32) } >= 0 {
            return None;
        }
        let back = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
        fn step<T: Copy + PartialEq>(all: &[T], now: T, back: bool) -> Option<T> {
            let i = all.iter().position(|t| *t == now)?;
            let n = all.len();
            Some(all[if back { (i + n - 1) % n } else { (i + 1) % n }])
        }
        if s.page.in_games() {
            step(&Page::GAMES, s.page, back).map(Command::Go)
        } else if s.page == Page::Optimize && !s.tuning() {
            use crate::optimize::Section;
            step(&Section::TABS, s.optimizer.section, back).map(Command::Section)
        } else if s.page == Page::Turbo && !s.turbo.busy() {
            use crate::turbo::catalog::Risk;
            step(&Risk::TABS, s.turbo.tab, back).map(Command::TurboTab)
        } else if s.page == Page::Lag {
            use crate::lag::Tab;
            step(&Tab::ALL, s.lag.tab, back).map(Command::LagTab)
        } else {
            None
        }
    }
    fn key(&mut self, vk: VIRTUAL_KEY) -> bool {
        let n = self.targets.len();
        if vk == VK_K && unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0 {
            self.execute(Command::Find);
            return true;
        }
        if let Some(cmd) = self.next_tab(vk) {
            self.execute(cmd);
            return true;
        }
        if self.state.page == crate::state::Page::Programs && self.state.dialog.is_none() {
            use crate::programs::{Action, Tab};
            let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
            if ctrl && vk == VK_TAB {
                let back = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                let tab = match (self.state.programs.tab, back) {
                    (Tab::Desktop, false) | (Tab::Traces, true) => Tab::Store,
                    (Tab::Store, false) | (Tab::Desktop, true) => Tab::Traces,
                    (Tab::Traces, false) | (Tab::Store, true) => Tab::Desktop,
                };
                self.execute(Command::Program(Action::Tab(tab)));
                return true;
            }
            if ctrl && vk == VK_F {
                self.execute(Command::Program(Action::Search));
                return true;
            }
            if vk == VK_RETURN && self.focus.is_none() {
                if let Some(&i) = self.state.programs.filtered.get(self.state.offset) {
                    let act = if self.state.programs.tab == Tab::Traces {
                        Action::Folder(i)
                    } else {
                        Action::Inspect(i)
                    };
                    self.execute(Command::Program(act));
                }
                return true;
            }
        }
        if matches!(self.state.dialog, Some(crate::state::Dialog::Search(_))) {
            let cmd = match vk {
                VK_ESCAPE => Command::Cancel,
                VK_RETURN => Command::Confirm,
                VK_UP => Command::Step(-1),
                VK_TAB if unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0 => Command::Step(-1),
                VK_DOWN | VK_TAB => Command::Step(1),
                VK_PRIOR => Command::Step(-6),
                VK_NEXT => Command::Step(6),
                _ => return false,
            };
            self.execute(cmd);
            return true;
        }
        match vk {
            VK_A if self.state.page == crate::state::Page::Cleanup
                && unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0 =>
            {
                if !self.state.all_selected() {
                    self.execute(Command::SelectAll);
                }
            }
            VK_TAB if n > 0 => {
                let back = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                self.focus = Some(if back {
                    (self.focus.unwrap_or(0) + n - 1) % n
                } else {
                    (self.focus.map(|i| i + 1).unwrap_or(0)) % n
                });
            }
            VK_ESCAPE => self.execute(Command::Cancel),
            VK_SPACE | VK_RETURN => {
                if let Some(t) = self.focus.and_then(|i| self.targets.get(i)) {
                    self.execute(t.1);
                }
            }
            VK_NEXT => self.execute(Command::Step(self.state.rows as i32)),
            VK_PRIOR => self.execute(Command::Step(-(self.state.rows as i32))),
            VK_DOWN => self.execute(Command::Step(1)),
            VK_UP => self.execute(Command::Step(-1)),
            VK_F5 => self.execute(Command::Refresh),
            _ => return false,
        }
        true
    }
    fn event(&mut self, hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let prefs = self.state.prefs;
        let was_trial = self.state.fps.trial().is_some();
        let mut repaint = true;
        match msg {
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                unsafe {
                    let _ = BeginPaint(hwnd, &mut paint);
                }
                if self.render(hwnd).is_err() {
                    self.canvas = None;
                }
                unsafe {
                    let _ = EndPaint(hwnd, &paint);
                }
                self.schedule_frame(hwnd);
                repaint = false;
            }
            WM_TIMER if wp.0 == FRAME_TIMER => {
                // El temporizador se vuelve a programar después de dibujar.
                unsafe {
                    let _ = KillTimer(Some(hwnd), FRAME_TIMER);
                }
                repaint = !unsafe { IsIconic(hwnd) }.as_bool();
            }
            WM_TIMER | JOB_READY => repaint = self.tick(hwnd),
            WM_SIZE => self.pressed = None,
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
                let old = self.hit();
                if let Some(c) = &self.canvas {
                    self.pointer = (
                        (lp.0 as i16) as f32 / c.scale - c.offset,
                        ((lp.0 >> 16) as i16) as f32 / c.scale,
                    );
                }
                let hit = self.hit();
                if msg == WM_MOUSEMOVE {
                    repaint = old != hit
                        || matches!(self.state.dialog, Some(crate::state::Dialog::Details(..)));
                    unsafe {
                        let _ = SetCursor(
                            LoadCursorW(None, if hit.is_some() { IDC_HAND } else { IDC_ARROW })
                                .ok(),
                        );
                    }
                } else if msg == WM_LBUTTONDOWN {
                    self.pressed = hit;
                    self.focus = None;
                } else if let Some(cmd) = self.pressed.take()
                    && Some(cmd) == hit
                {
                    self.execute(cmd);
                }
            }
            WM_MOUSEWHEEL => {
                let step = (wp.0 >> 16) as i16;
                if step != 0 {
                    self.execute(Command::Step(if step > 0 { -3 } else { 3 }));
                }
            }
            WM_CHAR => {
                if self.state.page == crate::state::Page::Programs
                    && self.state.dialog.is_none()
                    && let Some(ch) = char::from_u32(wp.0 as u32)
                    && (ch == '\u{8}' || !ch.is_control())
                    && (ch != ' ' || self.state.programs.typing)
                {
                    self.execute(Command::Program(crate::programs::Action::Type(ch)));
                } else if let Some(crate::state::Dialog::Search(finder)) =
                    self.state.dialog.as_mut()
                    && let Some(ch) = char::from_u32(wp.0 as u32)
                {
                    finder.type_char(ch);
                    self.focus = None;
                    self.pressed = None;
                    self.targets.clear();
                } else {
                    return None;
                }
            }
            WM_KEYDOWN => {
                if (lp.0 & (1 << 30)) != 0
                    && matches!(VIRTUAL_KEY(wp.0 as u16), VK_RETURN | VK_SPACE | VK_K)
                {
                    return Some(LRESULT(0));
                }
                if !self.key(VIRTUAL_KEY(wp.0 as u16)) {
                    return None;
                }
            }
            WM_KILLFOCUS => {
                self.pressed = None;
                self.focus = None;
                self.state.blur();
            }
            TRAY => {
                match (lp.0 & 0xffff) as u32 {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => self.show(hwnd),
                    WM_RBUTTONUP | WM_CONTEXTMENU => self.tray_menu(hwnd),
                    _ => {}
                }
                repaint = false;
            }
            SHOW => {
                self.show(hwnd);
                if wp.0 == 1 && self.state.dialog.is_none() {
                    self.state.open_fps_command();
                    self.pressed = None;
                    self.focus = None;
                    self.targets.clear();
                }
            }
            // Con el Perfil FPS automático la app sigue en la bandeja al cerrar.
            WM_CLOSE if self.state.auto_fps && !self.quitting && !self.hidden => {
                self.state.dialog = None;
                self.hide(hwnd);
                repaint = false;
            }
            WM_CLOSE => {
                self.quitting = false;
                if self.state.mutating || self.state.tuning() || self.state.programs.changing {
                    self.state.dialog = None;
                    self.state
                        .logged("Espera a que termine la operación en curso.".into());
                } else if self.state.undo_all() {
                    return None;
                } else {
                    let text = HSTRING::from(
                        crate::i18n::tr(
                            "Windows no pudo restaurar todos los ajustes. ¿Cerrar AdolfCleanner de todos modos?",
                        )
                        .as_ref(),
                    );
                    let result = unsafe {
                        MessageBoxW(
                            Some(hwnd),
                            &text,
                            w!("AdolfCleanner"),
                            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
                        )
                    };
                    if result == IDYES {
                        return None;
                    }
                }
            }
            WM_QUERYENDSESSION => {
                self.state.undo_all();
                return Some(LRESULT(1));
            }
            _ => return None,
        }
        if prefs != self.state.prefs {
            if prefs.dark != self.state.prefs.dark {
                set_theme(hwnd, self.state.prefs.dark);
            }
            if !self.state.prefs.save_changes(prefs) {
                self.state
                    .logged("No se pudo guardar la preferencia.".into());
            }
        }
        if !was_trial && self.state.fps.trial().is_some() {
            unsafe {
                let _ = PostMessageW(Some(hwnd), FIT_PREVIEW, WPARAM(0), LPARAM(0));
            }
        }
        if repaint {
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        Some(LRESULT(0))
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            FIT_PREVIEW => {
                // Reubica solo si la reducción de resolución deja parte del
                // diálogo de confirmación fuera del área visible.
                let mut work = RECT::default();
                let mut previous = RECT::default();
                if !IsZoomed(hwnd).as_bool()
                    && !IsIconic(hwnd).as_bool()
                    && GetWindowRect(hwnd, &mut previous).is_ok()
                    && SystemParametersInfoW(
                        SPI_GETWORKAREA,
                        0,
                        Some((&raw mut work).cast()),
                        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
                    )
                    .is_ok()
                    && (previous.right > work.right
                        || previous.bottom > work.bottom
                        || previous.left < work.left
                        || previous.top < work.top)
                {
                    let width = (previous.right - previous.left).min(work.right - work.left);
                    let height = (previous.bottom - previous.top).min(work.bottom - work.top);
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        (work.left + work.right - width) / 2,
                        (work.top + work.bottom - height) / 2,
                        width,
                        height,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                return LRESULT(0);
            }
            WM_DESTROY => {
                save_placement(hwnd);
                let _ = Shell_NotifyIconW(NIM_DELETE, &tray_data(hwnd));
                PostQuitMessage(0);
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_GETMINMAXINFO => {
                let info = &mut *(lp.0 as *mut MINMAXINFO);
                info.ptMinTrackSize = POINT { x: 800, y: 560 };
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                let r = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                return LRESULT(0);
            }
            _ => {}
        }
        let response = WINDOW.with(|v| v.try_borrow_mut().ok()?.as_mut()?.event(hwnd, msg, wp, lp));
        response.unwrap_or_else(|| DefWindowProcW(hwnd, msg, wp, lp))
    }
}

/// Guarda dónde estaba la ventana para abrirla igual la próxima vez.
fn save_placement(hwnd: HWND) {
    let mut wp = WINDOWPLACEMENT {
        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    if unsafe { GetWindowPlacement(hwnd, &mut wp) }.is_err() {
        return;
    }
    let r = wp.rcNormalPosition;
    let cmd = wp.showCmd as i32;
    Placement {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
        maximized: cmd == SW_SHOWMAXIMIZED.0
            || (cmd == SW_SHOWMINIMIZED.0 && (wp.flags.0 & WPF_RESTORETOMAXIMIZED.0) != 0),
    }
    .save();
}
/// Recupera la posición guardada si sigue cayendo en un monitor conectado.
/// Devuelve si la ventana estaba maximizada.
fn restore_placement(hwnd: HWND) -> bool {
    let Some(p) = Placement::load() else {
        return false;
    };
    let rect = RECT {
        left: p.left,
        top: p.top,
        right: p.right,
        bottom: p.bottom,
    };
    if unsafe { MonitorFromRect(&rect, MONITOR_DEFAULTTONULL) }.is_invalid() {
        return false;
    }
    let wp = WINDOWPLACEMENT {
        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
        showCmd: SW_HIDE.0 as u32,
        rcNormalPosition: rect,
        ..Default::default()
    };
    unsafe { SetWindowPlacement(hwnd, &wp) }.is_ok() && p.maximized
}

pub fn run() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let name = w!("PulsoMainWindow");
        let arg = std::env::args_os().nth(1);
        let fps_requested = arg.as_deref() == Some(std::ffi::OsStr::new("--fps"));
        // Una sola copia: si ya hay otra abierta, se muestra esa y se sale.
        let _single = CreateMutexW(None, true, &crate::background::instance_name())?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(other) = FindWindowW(name, None) {
                let _ = PostMessageW(
                    Some(other),
                    SHOW,
                    WPARAM(usize::from(fps_requested)),
                    LPARAM(0),
                );
            }
            return Ok(());
        }
        let wc = WNDCLASSW {
            hInstance: instance,
            lpszClassName: name,
            lpfnWndProc: Some(wndproc),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: LoadIconW(Some(instance), APP_ICON).unwrap_or_default(),
            style: CS_HREDRAW | CS_VREDRAW,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(windows::core::Error::from_thread());
        }
        let mut work = RECT::default();
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&raw mut work).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )?;
        let scale = GetDpiForSystem() as f32 / 96.;
        let w = ((1160. * scale) as i32).min(work.right - work.left - 24);
        let h = ((800. * scale) as i32).min(work.bottom - work.top - 18);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            name,
            w!("AdolfCleanner"),
            WS_OVERLAPPEDWINDOW,
            (work.left + work.right - w) / 2,
            (work.top + work.bottom - h) / 2,
            w,
            h,
            None,
            None,
            Some(instance),
            None,
        )?;
        let maximized = restore_placement(hwnd);
        let mut state = State::new();
        set_theme(hwnd, state.prefs.dark);
        if fps_requested {
            state.open_fps_command();
        }
        // Al iniciar sesión se abre en la bandeja, sin mostrar la ventana.
        let tray = arg.as_deref() == Some(std::ffi::OsStr::new(crate::background::TRAY_ARG));
        let target = hwnd.0 as usize;
        // Los datos viajan exclusivamente por los canales de Rust. El mensaje
        // solo despierta la interfaz sin esperar al siguiente sondeo.
        state.notify = Some(std::sync::Arc::new(move || {
            let _ = PostMessageW(
                Some(HWND(target as *mut _)),
                JOB_READY,
                WPARAM(0),
                LPARAM(0),
            );
        }));
        let canvas = Canvas::new(hwnd, w as u32, h as u32)?;
        WINDOW.with(|v| {
            *v.borrow_mut() = Some(Window {
                state,
                canvas: Some(canvas),
                targets: vec![],
                pointer: (-1., -1.),
                focus: None,
                pressed: None,
                hidden: false,
                told: true,
                quitting: false,
            })
        });
        SetTimer(Some(hwnd), TICK_TIMER, TICK.as_millis() as u32, None);
        let hidden = tray
            && WINDOW.with(|v| {
                let mut slot = v.borrow_mut();
                let window = slot.as_mut()?;
                window.hide(hwnd);
                // Después del inicio silencioso, el primer cierre sí avisa.
                window.told = false;
                Some(window.hidden)
            }) == Some(true);
        if !hidden {
            let _ = ShowWindow(hwnd, if maximized { SW_SHOWMAXIMIZED } else { SW_SHOW });
            WINDOW.with(|v| {
                if let Some(w) = v.borrow_mut().as_mut() {
                    w.told = false;
                }
            });
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        WINDOW.with(|v| {
            v.borrow_mut().take();
        });
        CoUninitialize();
        Ok(())
    }
}
