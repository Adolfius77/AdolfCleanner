//! Paso a administrador. La app abre una copia de sí misma con el aviso de
//! Windows y le pasa únicamente códigos del catálogo. Esa copia no muestra
//! ventana, no acepta rutas ni textos y termina al acabar.
use super::{Failure, Plan, Result, apply, catalog, native::Native, undo};
use windows::{
    Win32::{
        Foundation::*,
        Security::*,
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
            Threading::*,
        },
        UI::{
            Shell::{
                SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
                ShellExecuteExW,
            },
            WindowsAndMessaging::SW_HIDE,
        },
    },
    core::{HSTRING, Owned, PCWSTR, w},
};

const ARG: &str = "--turbo";
const APPLY: &str = "activar";
const UNDO: &str = "deshacer";
/// Más tiempo que esto indica que el proceso con permisos se quedó parado.
const LIMIT: u32 = 60_000;

/// La app ya tiene permisos, por ejemplo con el control de cuentas desactivado.
pub fn elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let token = Owned::new(token);
        let mut data = TOKEN_ELEVATION::default();
        let mut n = 0;
        GetTokenInformation(
            *token,
            TokenElevation,
            Some((&raw mut data).cast()),
            size_of_val(&data) as u32,
            &mut n,
        )
        .is_ok()
            && data.TokenIsElevated != 0
    }
}

fn request(plan: &Plan) -> String {
    let codes: Vec<_> = plan.tweaks.iter().map(|t| t.code).collect();
    let verb = if plan.undo { UNDO } else { APPLY };
    format!("{ARG} {verb} {}", codes.join(","))
}

/// Solo se aceptan exactamente tres argumentos y códigos del catálogo.
fn parse(args: &[String]) -> Option<Plan> {
    let [arg, verb, codes] = args else {
        return None;
    };
    let undo = match verb.as_str() {
        APPLY => false,
        UNDO => true,
        _ => return None,
    };
    let tweaks = codes
        .split(',')
        .map(catalog::find)
        .collect::<Option<Vec<_>>>()?;
    (arg == ARG).then_some(Plan { tweaks, undo })
}

/// Punto de entrada de la copia con permisos. `None` si se abrió la app normal.
pub fn serve(args: &[String]) -> Option<i32> {
    if args.first().map(String::as_str) != Some(ARG) {
        return None;
    }
    let done = parse(args).filter(|_| elevated()).map(|plan| work(&plan));
    Some(code(done.unwrap_or(Err(Failure::Denied))))
}

fn code(result: Result<()>) -> i32 {
    match result {
        Ok(()) => 0,
        Err(Failure::Denied) => 2,
        Err(Failure::Cancelled) => 3,
        Err(Failure::Read) => 4,
        Err(Failure::Write) => 5,
        Err(Failure::Verify) => 6,
        Err(Failure::Driver) => 7,
        Err(Failure::Busy) => 8,
    }
}
fn meaning(code: u32) -> Result<()> {
    Err(match code {
        0 => return Ok(()),
        2 => Failure::Denied,
        3 => Failure::Cancelled,
        4 => Failure::Read,
        6 => Failure::Verify,
        7 => Failure::Driver,
        8 => Failure::Busy,
        _ => Failure::Write,
    })
}

/// Aplica el plan en este proceso. Un fallo no impide probar los demás ajustes.
fn work(plan: &Plan) -> Result<()> {
    let _turn = Turn::take()?;
    let mut machine = Native::open();
    let mut result = Ok(());
    for tweak in &plan.tweaks {
        let step = if plan.undo {
            undo(&mut machine, tweak)
        } else {
            apply(&mut machine, tweak)
        };
        result = result.and(step);
    }
    result
}

/// Impide que dos copias escriban a la vez.
struct Turn(Owned<HANDLE>);
impl Turn {
    fn take() -> Result<Self> {
        unsafe {
            let mutex = Owned::new(
                CreateMutexW(None, false, w!("Global\\AdolfCleanner.Turbo"))
                    .map_err(|_| Failure::Busy)?,
            );
            match WaitForSingleObject(*mutex, 0) {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Self(mutex)),
                _ => Err(Failure::Busy),
            }
        }
    }
}
impl Drop for Turn {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(*self.0);
        }
    }
}

/// Aplica el plan, con el aviso de Windows si la app no tiene permisos.
pub fn run(plan: &Plan) -> Result<()> {
    if elevated() {
        return work(plan);
    }
    launch(&request(plan)).and_then(|process| unsafe {
        if WaitForSingleObject(*process, LIMIT) != WAIT_OBJECT_0 {
            return Err(Failure::Busy);
        }
        let mut exit = 1;
        GetExitCodeProcess(*process, &mut exit).map_err(|_| Failure::Read)?;
        meaning(exit)
    })
}

/// Abre esta misma app como administrador, sin ventana.
pub fn launch(args: &str) -> Result<Owned<HANDLE>> {
    let exe = std::env::current_exe().map_err(|_| Failure::Read)?;
    let (exe, args) = (HSTRING::from(exe.as_os_str()), HSTRING::from(args));
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(exe.as_ptr()),
            lpParameters: PCWSTR(args.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        let started = ShellExecuteExW(&mut info);
        if com {
            CoUninitialize();
        }
        match started {
            Ok(()) if !info.hProcess.is_invalid() => Ok(Owned::new(info.hProcess)),
            Ok(()) => Err(Failure::Denied),
            Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => Err(Failure::Cancelled),
            Err(_) => Err(Failure::Denied),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(text: &str) -> Vec<String> {
        text.split(' ').map(str::to_owned).collect()
    }

    #[test]
    fn requests_survive_the_command_line() {
        for undo in [false, true] {
            let plan = Plan {
                tweaks: vec![&catalog::TWEAKS[0], &catalog::TWEAKS[3]],
                undo,
            };
            assert_eq!(parse(&args(&request(&plan))), Some(plan));
        }
    }

    #[test]
    fn only_catalogue_codes_are_accepted() {
        for bad in [
            "--turbo",
            "--turbo activar",
            "--turbo activar inventado",
            "--turbo activar nv-power,inventado",
            "--turbo activar nv-power extra",
            "--turbo borrar nv-power",
            "--turbo activar ",
            r"--turbo activar SYSTEM\CurrentControlSet",
        ] {
            assert_eq!(parse(&args(bad)), None, "{bad}");
        }
        assert_eq!(serve(&args("--fps")), None);
        assert_eq!(serve(&[]), None);
        assert_ne!(serve(&args("--turbo activar inventado")), Some(0));
    }

    #[test]
    fn exit_codes_keep_the_reason() {
        for failure in [
            Failure::Denied,
            Failure::Cancelled,
            Failure::Read,
            Failure::Write,
            Failure::Verify,
            Failure::Driver,
            Failure::Busy,
        ] {
            assert_eq!(meaning(code(Err(failure)) as u32), Err(failure));
        }
        assert_eq!(meaning(code(Ok(())) as u32), Ok(()));
        // Un cierre inesperado no se toma por un éxito.
        assert!(meaning(0xc000_0005).is_err());
    }
}
