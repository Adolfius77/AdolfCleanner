//! Programas de escritorio de las vistas de 32 y 64 bits. El registro se abre
//! solo para lectura. Nunca se entrega una línea de comandos a un intérprete.
use super::{Entry, Method, Status, open_settings};
use crate::cleanup::{fs_guard, known};
use std::{
    collections::HashSet,
    fs::OpenOptions,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::Command,
};
use windows::{
    Win32::{
        Foundation::*,
        System::{
            ApplicationInstallationAndServicing::MsiGetProductInfoW, Registry::*,
            SystemInformation::GetSystemDirectoryW,
        },
        UI::Shell::{FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86},
    },
    core::{HSTRING, PCWSTR, PWSTR, w},
};

const ROOT: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
/// Programas de todos los usuarios, con las vistas de 64 y 32 bits, y los que
/// solo instaló este usuario.
const VIEWS: [(&str, HKEY, REG_SAM_FLAGS); 3] = [
    ("HKLM · 64", HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
    ("HKLM · 32", HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY),
    ("HKCU", HKEY_CURRENT_USER, KEY_WOW64_64KEY),
];
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}
impl Key {
    fn open(root: HKEY, path: &str, view: REG_SAM_FLAGS) -> Result<Self, WIN32_ERROR> {
        let mut key = HKEY::default();
        let result =
            unsafe { RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_READ | view, &mut key) };
        if result == ERROR_SUCCESS {
            Ok(Self(key))
        } else {
            Err(result)
        }
    }
    fn text(&self, field: &str) -> String {
        let mut buf = [0u16; 4096];
        let mut bytes = size_of_val(&buf) as u32;
        let rc = unsafe {
            RegGetValueW(
                self.0,
                PCWSTR::null(),
                &HSTRING::from(field),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut bytes),
            )
        };
        if rc != ERROR_SUCCESS || bytes < 2 {
            return String::new();
        }
        let Ok(value) = String::from_utf16(&buf[..bytes as usize / 2 - 1]) else {
            return String::new();
        };
        if value
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        {
            return String::new();
        }
        value.trim().to_owned()
    }
    fn number(&self, field: &str) -> u32 {
        let mut value = 0u32;
        let mut len = 4;
        let rc = unsafe {
            RegGetValueW(
                self.0,
                PCWSTR::null(),
                &HSTRING::from(field),
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut value).cast()),
                Some(&mut len),
            )
        };
        if rc == ERROR_SUCCESS { value } else { 0 }
    }
    /// Nombres de las subclaves y si se pudieron leer todos.
    fn children(&self) -> (Vec<String>, bool) {
        let mut names = vec![];
        let mut complete = true;
        for i in 0.. {
            let mut buf = [0u16; 257];
            let mut len = buf.len() as u32;
            let result = unsafe {
                RegEnumKeyExW(
                    self.0,
                    i,
                    Some(PWSTR(buf.as_mut_ptr())),
                    &mut len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if result == ERROR_NO_MORE_ITEMS {
                break;
            }
            if result != ERROR_SUCCESS {
                complete = false;
                break;
            }
            match String::from_utf16(&buf[..len as usize]) {
                Ok(name) => names.push(name),
                Err(_) => complete = false,
            }
        }
        (names, complete)
    }
}
pub(super) fn guid(s: &str) -> bool {
    s.len() == 38
        && s.bytes().enumerate().all(|(i, c)| match i {
            0 => c == b'{',
            37 => c == b'}',
            9 | 14 | 19 | 24 => c == b'-',
            _ => c.is_ascii_hexdigit(),
        })
}
pub(super) fn date(s: &str) -> Option<u32> {
    if s.len() != 8 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let d = s.parse::<u32>().ok()?;
    let year = d / 10000;
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let last = match d / 100 % 100 {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => return None,
    };
    ((1980..=9999).contains(&year) && (1..=last).contains(&(d % 100))).then_some(d)
}
pub(super) fn local_path(s: &str) -> Option<PathBuf> {
    let p = s
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(s);
    if p.contains(['"', '/', '*', '?', '<', '>', '|']) || p.len() < 4 {
        return None;
    }
    let path = PathBuf::from(p);
    if !fs_guard::local(&path)
        || !p[2..]
            .split('\\')
            .filter(|t| !t.is_empty())
            .all(|t| fs_guard::safe_name(t.as_ref()))
    {
        return None;
    }
    Some(path)
}
pub(super) fn wizard(s: &str, roots: &[PathBuf]) -> Option<PathBuf> {
    let path = local_path(s)?;
    let exe = path.file_name()?.to_str()?.to_ascii_lowercase();
    let allowed = matches!(
        exe.as_str(),
        "uninstall.exe" | "uninstaller.exe" | "uninst.exe"
    ) || (exe.starts_with("unins")
        && exe.ends_with(".exe")
        && exe.len() == 12
        && exe.as_bytes()[5..8].iter().all(u8::is_ascii_digit))
        || (exe.starts_with("uninstall ") && exe.ends_with(".exe") && !exe.contains(" -"));
    if !allowed
        || !roots.iter().any(|root| {
            path.strip_prefix(root)
                .is_ok_and(|rest| rest.components().count() >= 2)
        })
    {
        return None;
    }
    Some(path)
}
/// Archivo del icono declarado. Algunos instaladores escriben la ruta con
/// `/`; una DLL solo vale con su primer icono, que es el que se dibuja.
fn icon(s: &str) -> String {
    let s = s.replace('/', "\\");
    let (file, index) = s
        .rsplit_once(',')
        .and_then(|(p, suffix)| Some((p, suffix.trim().parse::<i32>().ok()?)))
        .unwrap_or((&s, 0));
    local_path(file.trim())
        .filter(|p| {
            p.extension().is_some_and(|e| {
                e.eq_ignore_ascii_case("exe")
                    || e.eq_ignore_ascii_case("ico")
                    || (e.eq_ignore_ascii_case("dll") && index == 0)
            }) && p.is_file()
                && p.parent()
                    .is_some_and(|p| fs_guard::directories(p, false).is_ok())
        })
        .map_or_else(String::new, |p| p.to_string_lossy().into_owned())
}
/// Icono que Windows Installer guardó del programa en `Windows\Installer\{id}`.
fn msi_icon(id: &str) -> Option<String> {
    if !guid(id) {
        return None;
    }
    let windows = std::env::var_os("SystemRoot").map(PathBuf::from)?;
    let dir = windows.join("Installer").join(id);
    if !fs_guard::local(&dir) {
        return None;
    }
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .take(16)
        .map(|e| e.path())
        .find(|p| {
            let kind = p.extension().map(|e| e.to_ascii_lowercase());
            matches!(
                kind.as_ref().and_then(|e| e.to_str()),
                None | Some("ico" | "exe")
            ) && std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() < 2 << 20)
        })
        .map(|p| p.to_string_lossy().into_owned())
}
fn parse(key: &Key, id: &str, prefix: &str, roots: &[PathBuf]) -> Option<Entry> {
    let name = key.text("DisplayName");
    if name.is_empty()
        || key.number("SystemComponent") != 0
        || !key.text("ParentKeyName").is_empty()
        || matches!(
            key.text("ReleaseType").as_str(),
            "Update" | "Security Update" | "Hotfix" | "Update Rollup"
        )
    {
        return None;
    }
    let line = key.text("UninstallString");
    let msi = key.number("WindowsInstaller") == 1 && guid(id);
    if line.is_empty() && !msi && key.number("NoRemove") == 0 {
        return None;
    }
    let method = if key.number("NoRemove") != 0 {
        Method::Settings
    } else if msi {
        Method::Msi(id.into())
    } else if prefix.starts_with("HKLM")
        && let Some(path) = wizard(&line, roots)
        && path
            .parent()
            .is_some_and(|dir| fs_guard::directories(dir, false).is_ok())
        && let Ok((_, stamp)) = fs_guard::checked(&path, false)
    {
        Method::Wizard(path, Some(stamp))
    } else {
        Method::Settings
    };
    let declared = key.text("DisplayIcon");
    let icon = icon(&declared);
    let installed = local_path(&key.text("InstallLocation")).or_else(|| match &method {
        Method::Wizard(p, _) => p.parent().map(Path::to_owned),
        _ => None,
    });
    let drive = installed.as_deref().and_then(super::drive_letter);
    let folder = installed
        .or_else(|| Path::new(&icon).parent().map(Path::to_owned))
        .filter(|p| p.components().count() > 2 && fs_guard::directories(p, false).is_ok());
    // Sin icono declarado, el logo del ejecutable principal de su carpeta.
    // Sin icono válido, el logo del ejecutable principal de su carpeta (o de
    // la carpeta del icono declarado, aunque ese archivo ya no exista).
    let icon = if icon.is_empty()
        && let Some(saved) = msi_icon(id)
    {
        saved
    } else if icon.is_empty() {
        let hint = folder.clone().or_else(|| match &method {
            Method::Wizard(p, _) => p.parent().map(Path::to_owned),
            _ => local_path(declared.split(',').next().unwrap_or_default().trim())
                .and_then(|p| p.parent().map(Path::to_owned))
                .filter(|p| p.components().count() > 2 && p.is_dir()),
        });
        hint.and_then(|dir| crate::logo::main_exe(&dir, &name, 1))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
    } else {
        icon
    };
    let kb = key.number("EstimatedSize");
    Some(Entry {
        key: format!("{prefix}\\{ROOT}\\{id}"),
        name,
        publisher: key.text("Publisher"),
        version: key.text("DisplayVersion"),
        bytes: (kb > 0).then_some(u64::from(kb) * 1024),
        date: date(&key.text("InstallDate")),
        drive,
        folder,
        icon,
        method,
        cache: vec![],
    })
}
pub(super) fn list() -> (Vec<Entry>, bool, HashSet<String>) {
    let roots = [
        known(&FOLDERID_ProgramFiles),
        known(&FOLDERID_ProgramFilesX86),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    let mut items = vec![];
    let mut registered = HashSet::new();
    let mut ok = true;
    for (prefix, hive, view) in VIEWS {
        let parent = match Key::open(hive, ROOT, view) {
            Ok(p) => p,
            Err(ERROR_FILE_NOT_FOUND) => continue,
            Err(_) => {
                ok = false;
                continue;
            }
        };
        let (ids, complete) = parent.children();
        ok &= complete;
        for id in ids {
            // Una clave que sigue ahí pero ha dejado de tener DisplayName
            // no es prueba de que se haya desinstalado el programa.
            registered.insert(format!("{prefix}\\{ROOT}\\{id}").to_lowercase());
            let Ok(key) = Key::open(parent.0, &id, view) else {
                ok = false;
                continue;
            };
            if let Some(app) = parse(&key, &id, prefix, &roots) {
                items.push(app);
            }
        }
    }
    (items, ok, registered)
}
/// Lo que un lanzador apuntó en Windows de uno de sus programas.
pub struct Registered {
    pub name: String,
    pub folder: String,
    pub icon: String,
    pub uninstall: String,
}
/// Programas cuya clave empieza por `prefix`, como los juegos de un lanzador.
pub fn registered_as(prefix: &str) -> Vec<Registered> {
    let mut found = vec![];
    for (_, hive, view) in VIEWS {
        let Ok(parent) = Key::open(hive, ROOT, view) else {
            continue;
        };
        let (ids, _) = parent.children();
        for id in ids.iter().filter(|id| id.starts_with(prefix)) {
            let Ok(key) = Key::open(parent.0, id, view) else {
                continue;
            };
            found.push(Registered {
                name: key.text("DisplayName"),
                folder: key.text("InstallLocation"),
                icon: icon(&key.text("DisplayIcon")),
                uninstall: key.text("UninstallString"),
            });
        }
    }
    found
}
fn installer(code: &str, name: &str) -> Option<Command> {
    if !guid(code) {
        return None;
    }
    // El nombre real de MSI debe corresponder al nombre visto en la confirmación.
    let mut product = [0u16; 512];
    let mut n = product.len() as u32;
    let status = unsafe {
        MsiGetProductInfoW(
            &HSTRING::from(code),
            w!("InstalledProductName"),
            Some(PWSTR(product.as_mut_ptr())),
            Some(&mut n),
        )
    };
    if status != 0 || !String::from_utf16_lossy(&product[..n as usize]).eq_ignore_ascii_case(name) {
        return None;
    }
    let mut buffer = [0u16; 512];
    let len = unsafe { GetSystemDirectoryW(Some(&mut buffer)) } as usize;
    if len == 0 || len >= buffer.len() {
        return None;
    }
    let dir = PathBuf::from(String::from_utf16(&buffer[..len]).ok()?);
    let mut cmd = Command::new(dir.join("msiexec.exe"));
    cmd.current_dir(dir).args(["/x", code, "/norestart"]);
    Some(cmd)
}
pub(super) fn launch(app: &Entry) -> Status {
    // Mantener la ruta y el archivo protegidos contra sustituciones hasta
    // que Windows abra el mismo desinstalador visto en la confirmación.
    let child = match &app.method {
        Method::Msi(code) => match installer(code, &app.name) {
            Some(mut cmd) => cmd.spawn(),
            None => return open_settings(),
        },
        Method::Wizard(path, Some(expected)) => {
            let Some(dir) = path.parent() else {
                return Status::Changed;
            };
            let Ok(_pins) = fs_guard::directories(dir, false) else {
                return Status::Changed;
            };
            let Ok(_locked) = OpenOptions::new()
                .read(true)
                .share_mode(windows::Win32::Storage::FileSystem::FILE_SHARE_READ.0)
                .open(path)
            else {
                return Status::Changed;
            };
            if !fs_guard::checked(path, false).is_ok_and(|(_, stamp)| stamp == *expected) {
                return Status::Changed;
            }
            Command::new(path).current_dir(dir).spawn()
        }
        _ => return Status::Error,
    };
    match child.and_then(|mut process| process.wait()) {
        Ok(exit) if exit.success() || matches!(exit.code(), Some(1602 | 3010)) => {
            Status::StillPresent
        }
        Err(e) if e.raw_os_error() == Some(740) => open_settings(),
        _ => Status::Error,
    }
}
