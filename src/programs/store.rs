//! Apps de la cuenta en uso. No se quitan paquetes del sistema, marcos,
//! recursos ni paquetes aprovisionados para otros usuarios.
use super::{Entry, Method, desktop};
use windows::{
    ApplicationModel::{Package, PackageSignatureKind},
    Management::Deployment::{PackageManager, PackageTypes},
    Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::{Time::FileTimeToSystemTime, WinRT::*},
    },
    core::{HSTRING, Result},
};

struct Apartment;
impl Apartment {
    fn enter() -> Result<Self> {
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED)?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}
fn date(t: i64) -> Option<u32> {
    let time = FILETIME {
        dwLowDateTime: t as u32,
        dwHighDateTime: (t >> 32) as u32,
    };
    let mut s = SYSTEMTIME::default();
    unsafe {
        FileTimeToSystemTime(&time, &mut s).ok()?;
    }
    if s.wYear < 1980 {
        return None;
    }
    Some(u32::from(s.wYear) * 10000 + u32::from(s.wMonth) * 100 + u32::from(s.wDay))
}
/// Logo de la app tal como lo muestra la Microsoft Store, si es un archivo local.
fn logo(p: &Package) -> String {
    p.Logo()
        .and_then(|uri| uri.AbsoluteUri())
        .ok()
        .and_then(|uri| crate::logo::file_uri(&uri.to_string()))
        .filter(|path| std::path::Path::new(path).is_file())
        .unwrap_or_default()
}
fn read(p: &Package) -> Result<Option<Entry>> {
    if p.SignatureKind()? != PackageSignatureKind::Store
        || p.IsFramework()?
        || p.IsResourcePackage()?
        || p.IsBundle()?
        || p.IsOptional().unwrap_or(false)
        || p.IsStub().unwrap_or(false)
        || p.IsDevelopmentMode()?
    {
        return Ok(None);
    }
    let id = p.Id()?;
    let short = id.Name()?.to_string();
    let lower = short.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "microsoft.windowsstore"
            | "microsoft.storepurchaseapp"
            | "microsoft.desktopappinstaller"
            | "microsoft.sechealthui"
    ) || lower.starts_with("microsoft.windowsappruntime.")
        || lower.starts_with("microsoft.win32webviewhost")
    {
        return Ok(None);
    }
    let name = p.DisplayName().unwrap_or_default().to_string();
    let name = if name.trim().is_empty() || name.starts_with("ms-resource:") {
        short
    } else {
        name
    };
    let version = id.Version()?;
    let when = p.InstalledDate().ok().and_then(|d| date(d.UniversalTime));
    let folder = p
        .InstalledPath()
        .ok()
        .and_then(|path| desktop::local_path(&path.to_string()));
    Ok(Some(Entry {
        key: id.FullName()?.to_string(),
        name,
        publisher: p.PublisherDisplayName().unwrap_or_default().to_string(),
        version: format!(
            "{}.{}.{}.{}",
            version.Major, version.Minor, version.Build, version.Revision
        ),
        date: when,
        drive: folder.as_deref().and_then(super::drive_letter),
        folder,
        icon: logo(p),
        bytes: None,
        method: Method::Store,
        cache: vec![],
    }))
}
pub(super) fn list() -> Result<Vec<Entry>> {
    let _apt = Apartment::enter()?;
    let packages = PackageManager::new()?
        .FindPackagesByUserSecurityIdWithPackageTypes(&HSTRING::new(), PackageTypes::Main)?;
    let iter = packages.First()?;
    let mut apps = vec![];
    while iter.HasCurrent()? {
        let package = iter.Current()?;
        if let Some(app) = read(&package)? {
            apps.push(app);
        }
        iter.MoveNext()?;
    }
    Ok(apps)
}
pub(super) fn remove(key: &str) -> bool {
    fn execute(key: &str) -> Result<bool> {
        let _apt = Apartment::enter()?;
        let manager = PackageManager::new()?;
        let name = HSTRING::from(key);
        let current = manager.FindPackageByUserSecurityIdPackageFullName(&HSTRING::new(), &name)?;
        if read(&current)?.is_none_or(|app| app.key != key) {
            return Ok(false);
        }
        let result = manager.RemovePackageAsync(&name)?.join()?;
        Ok(result.ExtendedErrorCode()?.is_ok())
    }
    execute(key).unwrap_or(false)
}
