//! Lectura y escritura reales. Las rutas vienen solo del catálogo. La copia de
//! los valores originales vive en una clave que solo un administrador puede
//! modificar, para que nadie cuele valores que luego se restauren con permisos.
use super::{
    Failure, Machine, Result, Support,
    catalog::{LARGE_CACHE, Need, SHADERS, Slot, Tweak},
    nvidia::Driver,
};
use std::{os::windows::process::CommandExt, process::Command};
use windows::{
    Wdk::System::SystemInformation::{NtQuerySystemInformation, SYSTEM_INFORMATION_CLASS},
    Win32::{
        Foundation::*,
        Storage::FileSystem::GetDiskFreeSpaceExW,
        System::{
            Registry::*, SystemInformation::GetSystemDirectoryW, Threading::CREATE_NO_WINDOW,
        },
    },
    core::{HSTRING, PCWSTR},
};

const BACKUP: &str = r"SOFTWARE\AdolfCleanner\Turbo";
/// Clave volátil: Windows la borra al reiniciar, que es justo cuando los
/// cambios pendientes ya están en marcha.
const PENDING: &str = r"SOFTWARE\AdolfCleanner\Turbo\Reinicio";
const IMAGE_OPTIONS: &str = "\\Image File Execution Options\\";
/// Clases de `NtQuerySystemInformation` con el estado real de las protecciones.
const CODE_INTEGRITY: SYSTEM_INFORMATION_CLASS = SYSTEM_INFORMATION_CLASS(103);
const ISOLATED_MODE: SYSTEM_INFORMATION_CLASS = SYSTEM_INFORMATION_CLASS(165);
const HVCI_ENABLED: u32 = 0x400;
/// Espacio libre con el que una caché grande no molesta.
const ROOM: u64 = 200 << 30;

pub struct Native {
    root: HKEY,
    /// Vacío en el equipo real. Las pruebas trabajan dentro de una clave propia.
    prefix: String,
    driver: Option<Driver>,
}

fn wide(text: &str) -> HSTRING {
    HSTRING::from(text)
}
fn outcome(code: WIN32_ERROR) -> Result<()> {
    match code {
        ERROR_SUCCESS => Ok(()),
        ERROR_ACCESS_DENIED => Err(Failure::Denied),
        _ => Err(Failure::Write),
    }
}

impl Native {
    pub fn open() -> Self {
        Self {
            root: HKEY_LOCAL_MACHINE,
            prefix: String::new(),
            driver: Driver::open(),
        }
    }
    #[cfg(test)]
    pub fn sandbox(prefix: String) -> Self {
        Self {
            root: HKEY_CURRENT_USER,
            prefix,
            driver: None,
        }
    }
    fn path(&self, path: &str) -> HSTRING {
        wide(&format!("{}{path}", self.prefix))
    }
    fn dword(&self, path: &str, name: &str) -> Result<Option<u32>> {
        let mut value = 0u32;
        let mut n = size_of::<u32>() as u32;
        let code = unsafe {
            RegGetValueW(
                self.root,
                &self.path(path),
                &wide(name),
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut value).cast()),
                Some(&mut n),
            )
        };
        match code {
            ERROR_SUCCESS => Ok(Some(value)),
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
            _ => Err(Failure::Read),
        }
    }
    fn set_dword(&self, path: &str, name: &str, value: Option<u32>) -> Result<()> {
        let (path, name) = (self.path(path), wide(name));
        let code = unsafe {
            match value {
                Some(v) => RegSetKeyValueW(
                    self.root,
                    &path,
                    &name,
                    REG_DWORD.0,
                    Some((&raw const v).cast()),
                    size_of::<u32>() as u32,
                ),
                None => match RegDeleteKeyValueW(self.root, &path, &name) {
                    ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => ERROR_SUCCESS,
                    code => code,
                },
            }
        };
        outcome(code)
    }
    /// Quita las claves que la app creó para un juego si quedaron vacías.
    fn prune(&self, path: &str) {
        for path in [Some(path), path.rsplit_once('\\').map(|(parent, _)| parent)] {
            let Some(path) = path.filter(|p| p.contains(IMAGE_OPTIONS)) else {
                return;
            };
            if !self.empty(path) {
                return;
            }
            unsafe {
                let _ = RegDeleteKeyW(self.root, &self.path(path));
            }
        }
    }
    fn empty(&self, path: &str) -> bool {
        let mut key = HKEY::default();
        let (mut keys, mut values) = (1, 1);
        unsafe {
            if RegOpenKeyExW(self.root, &self.path(path), None, KEY_READ, &mut key) != ERROR_SUCCESS
            {
                return false;
            }
            let code = RegQueryInfoKeyW(
                key,
                None,
                None,
                None,
                Some(&mut keys),
                None,
                None,
                Some(&mut values),
                None,
                None,
                None,
                None,
            );
            let _ = RegCloseKey(key);
            code == ERROR_SUCCESS && keys == 0 && values == 0
        }
    }
    /// Opciones con las que arrancó Windows, sin permisos de administrador.
    fn started_with(&self, option: &str) -> Result<bool> {
        let mut text = [0u16; 4096];
        let mut n = size_of_val(&text) as u32;
        let code = unsafe {
            RegGetValueW(
                self.root,
                &self.path(r"SYSTEM\CurrentControlSet\Control"),
                &wide("SystemStartOptions"),
                RRF_RT_REG_SZ,
                None,
                Some(text.as_mut_ptr().cast()),
                Some(&mut n),
            )
        };
        if code != ERROR_SUCCESS {
            return Err(Failure::Read);
        }
        Ok(has_option(
            &String::from_utf16_lossy(&text[..n as usize / 2]),
            option,
        ))
    }
}

fn has_option(started_with: &str, option: &str) -> bool {
    started_with
        .trim_end_matches('\0')
        .split_whitespace()
        .any(|part| part.eq_ignore_ascii_case(option))
}

/// Quita una opción del arranque con la herramienta de Windows, llamada por su
/// ruta completa y con argumentos fijos.
fn forget_boot(option: &str) -> Result<()> {
    let mut buffer = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(Some(&mut buffer)) } as usize;
    let system =
        String::from_utf16(buffer.get(..n).ok_or(Failure::Write)?).map_err(|_| Failure::Write)?;
    let status = Command::new(format!(r"{system}\bcdedit.exe"))
        .args(["/deletevalue", "{current}", option])
        .creation_flags(CREATE_NO_WINDOW.0)
        .status()
        .map_err(|_| Failure::Write)?;
    status.success().then_some(()).ok_or(Failure::Write)
}

fn system_information<const N: usize>(
    class: SYSTEM_INFORMATION_CLASS,
    mut data: [u32; N],
) -> Option<[u32; N]> {
    let mut n = 0;
    unsafe {
        NtQuerySystemInformation(
            class,
            data.as_mut_ptr().cast(),
            size_of_val(&data) as u32,
            &mut n,
        )
    }
    .is_ok()
    .then_some(data)
}
fn integrity_running() -> bool {
    system_information(CODE_INTEGRITY, [8, 0]).is_some_and(|[_, flags]| flags & HVCI_ENABLED != 0)
}
fn isolation_running() -> bool {
    // El primer bit indica que el núcleo seguro está en marcha.
    system_information(ISOLATED_MODE, [0; 4]).is_some_and(|data| data[0] & 1 != 0)
}

/// Espacio libre del disco de Windows, donde el controlador guarda su caché.
fn free_space() -> u64 {
    let mut free = 0;
    if let Some(dir) = crate::monitor::windows_dir() {
        let _ = unsafe {
            GetDiskFreeSpaceExW(&HSTRING::from(dir.as_os_str()), Some(&mut free), None, None)
        };
    }
    free
}

impl Machine for Native {
    fn read(&mut self, slot: Slot) -> Result<Option<u32>> {
        match slot {
            Slot::Registry(_, path, name) => self.dword(path, name),
            Slot::Nvidia(_, id) => self.driver.as_ref().ok_or(Failure::Driver)?.read(id),
            // El arranque solo se lee: tras quitar la opción cambia al reiniciar.
            Slot::Boot(code, option) => {
                let done = self.dword(PENDING, code)?.is_some();
                Ok((!done && self.started_with(option)?).then_some(1))
            }
        }
    }
    fn write(&mut self, slot: Slot, value: Option<u32>) -> Result<()> {
        match slot {
            Slot::Registry(_, path, name) => {
                self.set_dword(path, name, value)?;
                if value.is_none() {
                    self.prune(path);
                }
                Ok(())
            }
            Slot::Nvidia(_, id) => {
                let driver = self.driver.as_mut().ok_or(Failure::Driver)?;
                driver.write(id, value)?;
                driver.save()
            }
            Slot::Boot(code, option) => {
                if value.is_none() {
                    forget_boot(option)?;
                    self.mark(code, true);
                }
                Ok(())
            }
        }
    }
    fn original(&mut self, slot: Slot) -> Result<Option<Option<u32>>> {
        if let Some(value) = self.dword(BACKUP, slot.code())? {
            return Ok(Some(Some(value)));
        }
        let absent = self.dword(BACKUP, &absent(slot))?.is_some();
        Ok(absent.then_some(None))
    }
    fn keep(&mut self, slot: Slot, value: Option<u32>) -> Result<()> {
        match value {
            Some(v) => self.set_dword(BACKUP, slot.code(), Some(v)),
            None => self.set_dword(BACKUP, &absent(slot), Some(1)),
        }
    }
    fn forget(&mut self, slot: Slot) -> Result<()> {
        self.set_dword(BACKUP, slot.code(), None)?;
        self.set_dword(BACKUP, &absent(slot), None)
    }
    fn pending(&mut self, tweak: &Tweak) -> bool {
        matches!(self.dword(PENDING, tweak.code), Ok(Some(_)))
    }
    fn set_pending(&mut self, tweak: &Tweak, on: bool) {
        self.mark(tweak.code, on);
    }
    fn supports(&mut self, need: Need) -> Support {
        let when = |on, off| if on { Support::Yes } else { off };
        match need {
            Need::Nothing => Support::Yes,
            Need::Nvidia => when(self.driver.is_some(), Support::No),
            Need::Scheduler => match crate::gpu::scheduler() {
                Some(true) => Support::Done,
                Some(false) => Support::Yes,
                None => Support::No,
            },
            // Una protección que no está en marcha no hace falta quitarla.
            Need::MemoryIntegrity => when(integrity_running(), Support::Done),
            Need::Virtualization => when(isolation_running(), Support::Done),
            Need::Room => match self.read(SHADERS) {
                // Ya es igual de grande o no tiene límite.
                Ok(Some(size)) if size >= LARGE_CACHE => Support::Done,
                Ok(_) => when(free_space() >= ROOM, Support::No),
                Err(_) => Support::No,
            },
            Need::Eleven => when(crate::optimize::windows_11(), Support::No),
        }
    }
}

/// Nombre de la marca «este valor no existía».
fn absent(slot: Slot) -> String {
    format!("{}-sin-valor", slot.code())
}

impl Native {
    fn mark(&self, code: &str, on: bool) {
        if !on {
            let _ = self.set_dword(PENDING, code, None);
            return;
        }
        let mut key = HKEY::default();
        let value = 1u32.to_le_bytes();
        unsafe {
            let created = RegCreateKeyExW(
                self.root,
                &self.path(PENDING),
                None,
                PCWSTR::null(),
                REG_OPTION_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut key,
                None,
            );
            if created == ERROR_SUCCESS {
                let _ = RegSetValueExW(key, &wide(code), None, REG_DWORD, Some(&value));
                let _ = RegCloseKey(key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::*, *};

    /// Clave propia dentro del perfil del usuario, borrada al terminar.
    struct Sandbox(String);
    impl Sandbox {
        fn new() -> Self {
            Self(format!(
                r"Software\Pulso\PruebaTurbo-{}\",
                std::process::id()
            ))
        }
        fn machine(&self) -> Native {
            Native::sandbox(self.0.clone())
        }
    }
    impl Drop for Sandbox {
        fn drop(&mut self) {
            let path = wide(self.0.trim_end_matches('\\'));
            unsafe {
                let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &path);
            }
        }
    }

    #[test]
    fn registry_round_trip_in_a_private_key() {
        let place = Sandbox::new();
        let mut m = place.machine();
        for code in ["cpu-reserve", "game-priority", "sec-integrity"] {
            let tweak = catalog::find(code).unwrap();
            let (first, _) = tweak.writes[0];
            // Un caso con valor previo y otro sin él.
            for before in [Some(20), None] {
                m.write(first, before).unwrap();
                apply(&mut m, tweak).unwrap();
                for &(slot, goal) in tweak.writes {
                    assert_eq!(m.read(slot), Ok(goal));
                }
                assert_eq!(m.original(first), Ok(Some(before)));
                assert_eq!(m.pending(tweak), tweak.restart);
                undo(&mut m, tweak).unwrap();
                assert_eq!(m.read(first), Ok(before));
                assert_eq!(m.original(first), Ok(None));
                assert!(!m.pending(tweak));
            }
        }
        // Las claves de juegos no dejan rastro.
        let options = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options";
        assert!(m.empty(options));
    }

    #[test]
    fn keys_with_other_values_are_kept() {
        let place = Sandbox(format!(
            r"Software\Pulso\PruebaTurboOtras-{}\",
            std::process::id()
        ));
        let mut m = place.machine();
        let tweak = catalog::find("game-priority").unwrap();
        let (Slot::Registry(_, path, _), _) = tweak.writes[0] else {
            panic!()
        };
        m.set_dword(path, "IoPriority", Some(3)).unwrap();
        apply(&mut m, tweak).unwrap();
        undo(&mut m, tweak).unwrap();
        assert_eq!(m.dword(path, "IoPriority"), Ok(Some(3)));
    }

    #[test]
    fn boot_options_are_whole_words() {
        let options = " NOEXECUTE=OPTIN  HYPERVISORLAUNCHTYPE=AUTO  USEPLATFORMTICK  NOVGA\0";
        assert!(has_option(options, "useplatformtick"));
        assert!(!has_option(options, "useplatformclock"));
        assert!(!has_option(options, "platformtick"));
    }

    /// Solo lee: `cargo test -- --ignored turbo_of_this_pc`.
    #[test]
    #[ignore]
    fn turbo_of_this_pc() {
        println!(
            "integridad {} · aislamiento {} · administrador {} · programación {:?}",
            integrity_running(),
            isolation_running(),
            elevate::elevated(),
            crate::gpu::scheduler()
        );
        for row in inspect(&mut Native::open()) {
            println!(
                "{:?} · {} · {:?} · reinicio {}",
                row.tweak.risk, row.tweak.code, row.state, row.restart
            );
        }
    }
}
