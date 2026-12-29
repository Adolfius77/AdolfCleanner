//! Análisis de unidades completas. El análisis solo lee metadatos. Las acciones
//! trabajan sobre carpetas de caché que calcula Pulso o sobre archivos que
//! salieron del análisis, nunca sobre una ruta escrita por el usuario.
mod advice;
pub mod explorer;
mod scan;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use advice::recycle;
pub use advice::{Group, Safety, Tip};
pub use explorer::{Explorer, Filter, View};

use std::path::{Path, PathBuf};
use windows::{
    Win32::{Foundation::FILETIME, Storage::FileSystem::*, System::SystemInformation::*},
    core::HSTRING,
};

const DAY_TICKS: u64 = 864_000_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive {
    pub letter: char,
    pub label: String,
    pub total: u64,
    pub free: u64,
}
impl Drive {
    pub fn root(&self) -> PathBuf {
        PathBuf::from(format!("{}:\\", self.letter))
    }
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.free)
    }
    pub fn short(&self) -> String {
        format!("{}:", self.letter)
    }
    pub fn title(&self) -> String {
        if self.label.is_empty() {
            crate::i18n::tr(&format!("Disco local ({}:)", self.letter)).into_owned()
        } else {
            format!("{} ({}:)", self.label, self.letter)
        }
    }
    fn read(letter: char) -> Option<Self> {
        let root = HSTRING::from(format!("{letter}:\\"));
        unsafe {
            if GetDriveTypeW(&root) != 3 {
                return None;
            }
            let (mut free, mut total) = (0u64, 0u64);
            GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).ok()?;
            let mut name = [0u16; 128];
            let _ = GetVolumeInformationW(&root, Some(&mut name), None, None, None, None);
            let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
            let label = String::from_utf16_lossy(&name[..end])
                .chars()
                .filter(|c| !c.is_control())
                .take(32)
                .collect();
            Some(Self {
                letter,
                label,
                total,
                free,
            })
        }
    }
}

/// Unidades fijas del equipo (discos internos y externos fijos).
pub fn drives() -> Vec<Drive> {
    #[cfg(test)]
    if let Some(drives) = crate::example::drives() {
        return drives;
    }
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| Drive::read((b'A' + i) as char))
        .collect()
}

/// Qué tipo de contenido ocupa el espacio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Games,
    System,
    Programs,
    AppData,
    Videos,
    Images,
    Music,
    Documents,
    Archives,
    Other,
}
pub const KINDS: [Kind; 10] = [
    Kind::Games,
    Kind::Videos,
    Kind::Images,
    Kind::Music,
    Kind::Documents,
    Kind::Archives,
    Kind::Programs,
    Kind::AppData,
    Kind::System,
    Kind::Other,
];
impl Kind {
    pub fn title(self) -> &'static str {
        match self {
            Self::Games => "Juegos",
            Self::System => "Windows",
            Self::Programs => "Programas",
            Self::AppData => "Datos de apps",
            Self::Videos => "Videos",
            Self::Images => "Imágenes",
            Self::Music => "Música",
            Self::Documents => "Documentos",
            Self::Archives => "Comprimidos",
            Self::Other => "Otros",
        }
    }
    fn index(self) -> usize {
        KINDS.iter().position(|k| *k == self).unwrap_or(9)
    }
    fn of(path: &Path) -> Self {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        match ext.as_str() {
            "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "ts" | "mts" => {
                Self::Videos
            }
            "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "heic" | "raw" | "cr2" | "nef"
            | "psd" | "tif" | "tiff" | "svg" => Self::Images,
            "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "wma" | "opus" => Self::Music,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "odt" | "ods"
            | "rtf" | "csv" | "md" | "epub" => Self::Documents,
            "zip" | "rar" | "7z" | "tar" | "gz" | "iso" | "img" | "msi" | "cab" | "exe" => {
                Self::Archives
            }
            _ => Self::Other,
        }
    }
}

/// Zona de una carpeta. Decide qué se puede proponer para borrar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Normal,
    Games,
    System,
    Programs,
    AppData,
}
impl Zone {
    pub fn label(self) -> Option<&'static str> {
        match self {
            Self::Normal => None,
            Self::Games => Some("Juegos"),
            Self::System => Some("Sistema"),
            Self::Programs => Some("Programas"),
            Self::AppData => Some("Datos de apps"),
        }
    }
    fn kind(self) -> Option<Kind> {
        match self {
            Self::Normal => None,
            Self::Games => Some(Kind::Games),
            Self::System => Some(Kind::System),
            Self::Programs => Some(Kind::Programs),
            Self::AppData => Some(Kind::AppData),
        }
    }
    /// Zona de una subcarpeta según su nombre y la zona de la carpeta padre.
    pub fn child(self, name: &str, top: bool) -> Self {
        if self == Self::System {
            return self;
        }
        let lower = name.to_lowercase();
        const GAMES: [&str; 10] = [
            "steamapps",
            "steamlibrary",
            "epic games",
            "riot games",
            "xboxgames",
            "gog games",
            "ea games",
            "rockstar games",
            "ubisoft game launcher",
            "battle.net",
        ];
        if GAMES.contains(&lower.as_str()) {
            return Self::Games;
        }
        if self == Self::Games {
            return self;
        }
        if top {
            match lower.as_str() {
                "windows"
                | "$recycle.bin"
                | "system volume information"
                | "recovery"
                | "$winreagent"
                | "config.msi"
                | "$windows.~bt"
                | "$windows.~ws"
                | "windows.old" => {
                    return Self::System;
                }
                "program files" | "program files (x86)" | "programdata" => {
                    return Self::Programs;
                }
                _ => {}
            }
        }
        if self == Self::Normal && lower == "appdata" {
            return Self::AppData;
        }
        self
    }
}

pub struct Node {
    pub name: Box<str>,
    pub parent: u32,
    /// Tamaño total, incluidas las subcarpetas.
    pub size: u64,
    /// Tamaño de los archivos que están directamente en esta carpeta.
    pub own: u64,
    pub files: u64,
    pub children: Vec<u32>,
    pub zone: Zone,
    pub denied: bool,
}

#[derive(Clone, Debug)]
pub struct BigFile {
    pub path: PathBuf,
    pub size: u64,
    pub modified: u64,
    pub kind: Kind,
}
impl BigFile {
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
    pub fn folder(&self) -> String {
        self.path
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    }
    pub fn days(&self, now: u64) -> u64 {
        now.saturating_sub(self.modified) / DAY_TICKS
    }
}

/// Abre una carpeta en el Explorador, o la carpeta de un archivo con el
/// archivo marcado. Nunca ejecuta lo que hay en la ruta.
pub fn reveal(path: &Path, select: bool) -> bool {
    use windows::{
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
        core::w,
    };
    let Some(explorer) = crate::monitor::windows_dir().map(|w| w.join("explorer.exe")) else {
        return false;
    };
    if !path.is_absolute() || path.to_string_lossy().contains('"') {
        return false;
    }
    let args = if select {
        format!("/select,\"{}\"", path.display())
    } else if path.is_dir() {
        format!("\"{}\"", path.display())
    } else {
        return false;
    };
    let h = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(explorer.as_os_str()),
            &HSTRING::from(args),
            None,
            SW_SHOWNORMAL,
        )
    };
    (h.0 as isize) > 32
}

/// Abre el Sensor de almacenamiento de Windows para borrar restos de
/// actualizaciones, que necesitan permisos de administrador.
pub fn storage_settings() -> bool {
    use windows::{
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
        core::w,
    };
    let h = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            w!("ms-settings:storagesense"),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    (h.0 as isize) > 32
}

pub fn now() -> u64 {
    let t: FILETIME = unsafe { GetSystemTimeAsFileTime() };
    crate::monitor::ticks(t)
}

pub struct Report {
    pub drive: Drive,
    pub nodes: Vec<Node>,
    pub kinds: [u64; 10],
    pub files: Vec<BigFile>,
    pub scanned: u64,
    pub count: u64,
    pub denied: u64,
    pub paging: u64,
    pub seconds: f32,
    pub cancelled: bool,
    pub groups: Vec<Group>,
}
impl Report {
    pub fn path(&self, mut id: u32) -> PathBuf {
        let mut parts = vec![];
        while let Some(n) = self.nodes.get(id as usize) {
            parts.push(&*n.name);
            id = n.parent;
        }
        let mut path = self.drive.root();
        for p in parts.iter().rev().skip(1) {
            path.push(p);
        }
        path
    }
    /// Carpetas desde la raíz hasta `id`, para la ruta de navegación.
    #[cfg(test)]
    pub fn trail(&self, mut id: u32) -> Vec<u32> {
        let mut out = vec![];
        while (id as usize) < self.nodes.len() {
            out.push(id);
            id = self.nodes[id as usize].parent;
        }
        out.reverse();
        out
    }
    #[cfg(test)]
    pub fn find(&self, path: &Path) -> Option<u32> {
        let rest = path.strip_prefix(self.drive.root()).ok()?;
        let mut id = 0u32;
        for part in rest.components() {
            let name = part.as_os_str().to_string_lossy();
            id = *self.nodes[id as usize]
                .children
                .iter()
                .find(|&&c| self.nodes[c as usize].name.eq_ignore_ascii_case(&name))?;
        }
        Some(id)
    }
    /// Espacio ocupado que Windows no deja leer sin permisos de administrador.
    pub fn hidden(&self) -> u64 {
        self.drive.used().saturating_sub(self.scanned)
    }
}
