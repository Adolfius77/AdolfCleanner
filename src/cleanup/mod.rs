//! Inventario local limitado. La UI solo puede operar sobre hallazgos de este
//! módulo, nunca pasa una ruta arbitraria al código de borrado.
pub(crate) mod fs_guard;
use fs_guard::{Stamp, checked, directories, safe_name};
use std::{
    fs, io,
    os::windows::{ffi::OsStringExt, fs::MetadataExt},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, SystemTime},
};
use windows::{
    Win32::{Storage::FileSystem::*, System::Com::CoTaskMemFree, UI::Shell::*},
    core::GUID,
};

const MAX_ENTRIES: usize = 60_000;
const MAX_FILES: usize = 5000;
const DAY: u64 = 86_400;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Temporary,
    Dump,
    Download,
}
impl Category {
    pub fn title(self) -> &'static str {
        match self {
            Self::Temporary => "Temporal",
            Self::Dump => "Informe de error",
            Self::Download => "Descarga grande",
        }
    }
    fn subdir(self) -> &'static str {
        match self {
            Self::Temporary => "Temp",
            Self::Dump => "CrashDumps",
            Self::Download => "Descargas",
        }
    }
    fn matches(self, path: &Path, size: u64) -> bool {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        size > 0
            && match self {
                Self::Temporary => matches!(
                    ext.as_str(),
                    "tmp" | "temp" | "log" | "dmp" | "etl" | "cache"
                ),
                Self::Dump => ext == "dmp",
                Self::Download => {
                    size >= 100 * 1024 * 1024
                        && matches!(ext.as_str(), "exe" | "msi" | "msix" | "iso")
                }
            }
    }
    fn age(self) -> u64 {
        if self == Self::Download { 30 } else { 7 }
    }
}
#[derive(Clone, Debug)]
struct Scope {
    category: Category,
    source: PathBuf,
    vault: PathBuf,
}
impl Scope {
    fn root(&self, saved: bool) -> &Path {
        if saved { &self.vault } else { &self.source }
    }
}
#[derive(Clone, Debug)]
pub struct Item {
    scope: Scope,
    saved: bool,
    relative: PathBuf,
    stamp: Stamp,
    pub days: u64,
}
impl Item {
    pub fn path(&self) -> PathBuf {
        self.scope.root(self.saved).join(&self.relative)
    }
    pub fn name(&self) -> String {
        self.relative
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
    pub fn category(&self) -> Category {
        self.scope.category
    }
    pub fn bytes(&self) -> u64 {
        self.stamp.size
    }
    fn execute(&self, action: Action, folder: &mut PinnedFolder) -> io::Result<()> {
        let deny = || io::Error::from(io::ErrorKind::PermissionDenied);
        if !self
            .relative
            .components()
            .all(|p| matches!(p,std::path::Component::Normal(s) if safe_name(s)))
            || !self.category().matches(&self.relative, self.bytes())
            || !action.valid(self.saved)
        {
            return Err(deny());
        }
        let path = self.path();
        folder.hold(path.parent().ok_or_else(deny)?)?;
        let (file, stamp) = checked(&path, true)?;
        if self.stamp != stamp {
            return Err(deny());
        }
        if action == Action::Remove {
            return fs_guard::delete(&file);
        }
        let dest = self.scope.root(!self.saved).join(&self.relative);
        let _target = directories(dest.parent().ok_or_else(deny)?, true)?;
        fs_guard::relocate(&file, &dest)
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Save,
    Restore,
    Remove,
}
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Save => "Resguardar",
            Self::Restore => "Restaurar",
            Self::Remove => "Eliminar",
        }
    }
    fn valid(self, saved: bool) -> bool {
        match self {
            Self::Save => !saved,
            Self::Restore => saved,
            Self::Remove => true,
        }
    }
}
pub(crate) fn known(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let s = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let p = PathBuf::from(std::ffi::OsString::from_wide(s.as_wide()));
        CoTaskMemFree(Some(s.0.cast()));
        Some(p)
    }
}
/// La carpeta temporal con su nombre completo. Windows abrevia la variable TEMP
/// («JUANPE~1») si el nombre de usuario es largo o lleva espacios, y las rutas
/// abreviadas no pasan las comprobaciones de `fs_guard`.
pub(crate) fn temp_dir() -> Option<PathBuf> {
    known(&FOLDERID_LocalAppData).map(|local| local.join(Category::Temporary.subdir()))
}
fn scopes() -> Vec<Scope> {
    let (Some(base), Some(home)) = (known(&FOLDERID_LocalAppData), known(&FOLDERID_Profile)) else {
        return Vec::new();
    };
    if !base.starts_with(&home) || !fs_guard::local(&base) {
        return Vec::new();
    }
    let vault = base.join("Pulso").join("Resguardo");
    let mut scopes = Vec::new();
    for category in [Category::Temporary, Category::Dump, Category::Download] {
        let source = match category {
            Category::Download => {
                let Some(downloads) = known(&FOLDERID_Downloads) else {
                    continue;
                };
                if downloads.parent() != Some(&home) || !fs_guard::local(&downloads) {
                    continue;
                }
                downloads
            }
            _ => base.join(category.subdir()),
        };
        scopes.push(Scope {
            category,
            source,
            vault: vault.join(category.subdir()),
        });
    }
    scopes
}

#[derive(Default)]
pub struct Report {
    pub items: Vec<Item>,
    pub examined: usize,
    pub skipped: usize,
    pub limited: bool,
}
impl Report {
    fn visit(&mut self, scope: &Scope, saved: bool, relative: &Path, depth: u8, now: SystemTime) {
        let Ok(_guard) = directories(&scope.root(saved).join(relative), false) else {
            self.skipped += 1;
            return;
        };
        let scan = Scan {
            scope,
            saved,
            now,
            entries: AtomicUsize::new(self.examined),
            files: AtomicUsize::new(self.items.len()),
        };
        scan.walk(self, relative, depth);
    }
    fn merge(&mut self, mut part: Self) {
        self.items.append(&mut part.items);
        self.examined += part.examined;
        self.skipped += part.skipped;
        self.limited |= part.limited;
    }
}

// La raíz permanece abierta hasta que terminan todos los lectores. Se reparte
// únicamente el primer nivel y se comparte el mismo límite en todos los hilos.
struct Scan<'a> {
    scope: &'a Scope,
    saved: bool,
    now: SystemTime,
    entries: AtomicUsize,
    files: AtomicUsize,
}
impl Scan<'_> {
    fn walk(&self, out: &mut Report, relative: &Path, depth: u8) {
        let scope = self.scope;
        let saved = self.saved;
        let now = self.now;
        let dir = scope.root(saved).join(relative);
        let mut children = Vec::new();
        let Ok(entries) = fs::read_dir(&dir) else {
            out.skipped += 1;
            return;
        };
        for entry in entries {
            if self.entries.fetch_add(1, Ordering::Relaxed) >= MAX_ENTRIES
                || self.files.load(Ordering::Relaxed) >= MAX_FILES
            {
                out.limited = true;
                break;
            }
            out.examined += 1;
            let Ok(entry) = entry else {
                out.skipped += 1;
                continue;
            };
            let Ok(meta) = entry.metadata() else {
                out.skipped += 1;
                continue;
            };
            if meta.file_attributes()
                & (FILE_ATTRIBUTE_REPARSE_POINT.0
                    | FILE_ATTRIBUTE_HIDDEN.0
                    | FILE_ATTRIBUTE_SYSTEM.0
                    | FILE_ATTRIBUTE_OFFLINE.0)
                != 0
            {
                continue;
            }
            let name = entry.file_name();
            if meta.is_dir() {
                if scope.category == Category::Temporary && safe_name(&name) {
                    if depth == 0 {
                        children.push(relative.join(name));
                    } else if depth < 5 {
                        self.child(out, &relative.join(name), depth + 1);
                    } else {
                        out.limited = true;
                    }
                }
                continue;
            }
            if (!saved
                && meta
                    .modified()
                    .ok()
                    .and_then(|t| now.duration_since(t).ok())
                    .is_some_and(|age| age.as_secs() < DAY * scope.category.age()))
                || !scope.category.matches(Path::new(&name), meta.len())
                || !safe_name(&name)
            {
                continue;
            }
            let Ok((file, stamp)) = checked(&entry.path(), false) else {
                out.skipped += 1;
                continue;
            };
            let Some(age) = file
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| now.duration_since(t).ok())
            else {
                continue;
            };
            if !saved && age < Duration::from_secs(DAY * scope.category.age()) {
                continue;
            }
            if self.files.fetch_add(1, Ordering::Relaxed) >= MAX_FILES {
                out.limited = true;
                break;
            }
            out.items.push(Item {
                scope: scope.clone(),
                saved,
                relative: relative.join(name),
                stamp,
                days: age.as_secs() / DAY,
            });
        }
        if !children.is_empty() {
            self.visit_children(out, &children);
        }
    }
    fn child(&self, out: &mut Report, path: &Path, depth: u8) {
        if self.entries.load(Ordering::Relaxed) >= MAX_ENTRIES
            || self.files.load(Ordering::Relaxed) >= MAX_FILES
        {
            out.limited = true;
            return;
        }
        let dir = self.scope.root(self.saved).join(path);
        let Ok(_pinned) = fs_guard::open_directory(&dir) else {
            out.skipped += 1;
            return;
        };
        self.walk(out, path, depth);
    }
    fn visit_children(&self, out: &mut Report, children: &[PathBuf]) {
        let workers = thread::available_parallelism()
            .map_or(1, usize::from)
            .min(4)
            .min(children.len());
        let index = AtomicUsize::new(0);
        let read = || {
            let mut result = Report::default();
            while let Some(child) = children.get(index.fetch_add(1, Ordering::Relaxed)) {
                self.child(&mut result, child, 1);
            }
            result
        };
        thread::scope(|s| {
            let work: Vec<_> = (1..workers)
                .filter_map(|_| thread::Builder::new().spawn_scoped(s, read).ok())
                .collect();
            out.merge(read());
            for thread in work {
                out.merge(thread.join().expect("Lector de directorio"));
            }
        });
    }
}
pub fn scan(saved: bool) -> Report {
    let mut report = Report::default();
    let roots = scopes();
    if roots.is_empty() {
        report.skipped += 1;
    }
    for scope in roots {
        match scope.root(saved).try_exists() {
            Ok(true) => report.visit(&scope, saved, Path::new(""), 0, SystemTime::now()),
            Err(_) => report.skipped += 1,
            _ => {}
        }
    }
    report.items.sort_unstable_by(|a, b| {
        b.bytes()
            .cmp(&a.bytes())
            .then_with(|| a.relative.cmp(&b.relative))
    });
    report
}

pub struct Outcome {
    pub action: Action,
    pub success: usize,
    pub failed: usize,
    pub bytes: u64,
}
// Mantiene la cadena de directorios abierta entre archivos de una misma
// carpeta. Cada archivo se sigue abriendo en exclusiva y validando aparte.
#[derive(Default)]
struct PinnedFolder {
    path: PathBuf,
    guards: Vec<fs::File>,
}
impl PinnedFolder {
    fn hold(&mut self, path: &Path) -> io::Result<()> {
        if self.guards.is_empty() || self.path != path {
            self.guards = directories(path, false)?;
            self.path = path.to_owned();
        }
        Ok(())
    }
}
pub fn apply(items: &[Item], action: Action) -> Outcome {
    let mut out = Outcome {
        action,
        success: 0,
        failed: 0,
        bytes: 0,
    };
    let mut folder = PinnedFolder::default();
    for item in items {
        if item.execute(action, &mut folder).is_ok() {
            out.success += 1;
            out.bytes += item.bytes();
        } else {
            out.failed += 1;
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests;
