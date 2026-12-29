//! Recomendaciones de limpieza. Las carpetas «seguras» salen de una lista fija
//! de cachés que las apps vuelven a crear solas. Pulso nunca propone borrar
//! Windows, programas instalados, juegos ni datos de apps fuera de esa lista.
use super::{BigFile, DAY_TICKS, Report, Zone, now};
use crate::cleanup::{fs_guard, known};
use std::{
    fs,
    os::windows::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
};
use windows::{
    Win32::{Storage::FileSystem::*, UI::Shell::*},
    core::{HSTRING, PCWSTR},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Safety {
    /// Se puede borrar sin perder nada importante.
    Safe,
    /// Archivos personales: decide el usuario.
    Review,
    /// Necesario para Windows, programas o juegos.
    Keep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tip {
    RecycleBin,
    Temp,
    Browsers,
    Shaders,
    Crashes,
    AppCaches,
    OldDownloads,
    Unused,
    Updates,
    Windows,
    Programs,
    Games,
    Paging,
}
pub const SAFE: [Tip; 6] = [
    Tip::RecycleBin,
    Tip::Temp,
    Tip::Browsers,
    Tip::Shaders,
    Tip::Crashes,
    Tip::AppCaches,
];
impl Tip {
    pub fn safety(self) -> Safety {
        match self {
            Self::RecycleBin
            | Self::Temp
            | Self::Browsers
            | Self::Shaders
            | Self::Crashes
            | Self::AppCaches => Safety::Safe,
            Self::OldDownloads | Self::Unused | Self::Updates => Safety::Review,
            Self::Windows | Self::Programs | Self::Games | Self::Paging => Safety::Keep,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::RecycleBin => "Papelera de reciclaje",
            Self::Temp => "Archivos temporales",
            Self::Browsers => "Caché de navegadores",
            Self::Shaders => "Caché de gráficos de juegos",
            Self::Crashes => "Informes de errores",
            Self::AppCaches => "Caché de Discord, Steam y Spotify",
            Self::OldDownloads => "Descargas antiguas",
            Self::Unused => "Archivos grandes sin usar",
            Self::Updates => "Restos de actualizaciones de Windows",
            Self::Windows => "Windows",
            Self::Programs => "Programas instalados",
            Self::Games => "Juegos instalados",
            Self::Paging => "Memoria virtual e hibernación",
        }
    }
    pub fn detail(self) -> &'static str {
        match self {
            Self::RecycleBin => "Archivos que ya borraste. Al vaciarla no se pueden recuperar.",
            Self::Temp => "Restos que dejan los programas. Se omiten los que están en uso.",
            Self::Browsers => {
                "Se vuelve a crear al navegar. Cierra el navegador para limpiar más. No borra contraseñas ni historial."
            }
            Self::Shaders => {
                "NVIDIA, AMD e Intel la regeneran. El primer inicio de cada juego puede tardar un poco más."
            }
            Self::Crashes => "Volcados e informes de cierres inesperados de apps.",
            Self::AppCaches => "Imágenes y datos temporales. No borra tus mensajes ni tu música.",
            Self::OldDownloads => {
                "Archivos de Descargas sin cambios hace más de un mes. Revisa la lista antes de borrar."
            }
            Self::Unused => {
                "Archivos de 100 MB o más que no se modifican hace más de 6 meses. Revisa la lista."
            }
            Self::Updates => {
                "Windows.old y copias de actualizaciones. Usa el liberador de Windows para borrarlos."
            }
            Self::Windows => "Necesario para que tu PC arranque y funcione. No lo borres.",
            Self::Programs => "Desinstala desde Configuración las apps que ya no uses.",
            Self::Games => {
                "Desinstala desde Steam, Epic u otra tienda los juegos que ya no juegas."
            }
            Self::Paging => "Archivos que Windows gestiona solo. No los borres a mano.",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub tip: Tip,
    pub bytes: u64,
    pub files: u64,
}

pub struct Outcome {
    pub freed: u64,
    pub files: u64,
    pub skipped: u64,
}

struct Places {
    local: PathBuf,
    roaming: Option<PathBuf>,
    low: Option<PathBuf>,
    temp: Option<PathBuf>,
}
fn places() -> Option<Places> {
    let local = known(&FOLDERID_LocalAppData)?;
    let home = known(&FOLDERID_Profile)?;
    if !local.starts_with(&home) {
        return None;
    }
    let temp = Some(std::env::temp_dir()).filter(|t| t.starts_with(&local) && t != &local);
    Some(Places {
        local,
        roaming: known(&FOLDERID_RoamingAppData).filter(|p| p.starts_with(&home)),
        low: known(&FOLDERID_LocalAppDataLow).filter(|p| p.starts_with(&home)),
        temp,
    })
}

/// Perfiles de navegadores basados en Chromium dentro de `User Data`.
fn profiles(data: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(data) else {
        return vec![];
    };
    entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name == "Default" || name.starts_with("Profile ") || name == "Guest Profile"
        })
        .map(|e| e.path())
        .collect()
}

fn roots(tip: Tip, p: &Places) -> Vec<PathBuf> {
    let l = &p.local;
    let mut out = vec![];
    match tip {
        Tip::Temp => out.extend(p.temp.clone()),
        Tip::Browsers => {
            for vendor in [
                r"Google\Chrome",
                r"Microsoft\Edge",
                r"BraveSoftware\Brave-Browser",
                "Vivaldi",
                "Chromium",
            ] {
                for profile in profiles(&l.join(vendor).join("User Data")) {
                    for cache in ["Cache", "Code Cache", "GPUCache"] {
                        out.push(profile.join(cache));
                    }
                }
            }
            out.push(l.join(r"Opera Software\Opera Stable\Cache"));
            out.push(l.join(r"Opera Software\Opera GX Stable\Cache"));
            if let Ok(entries) = fs::read_dir(l.join(r"Mozilla\Firefox\Profiles")) {
                out.extend(entries.flatten().map(|e| e.path().join("cache2")));
            }
        }
        Tip::Shaders => {
            for dir in [
                "D3DSCache",
                r"NVIDIA\DXCache",
                r"NVIDIA\GLCache",
                r"AMD\DxCache",
                r"AMD\DxcCache",
                r"AMD\GLCache",
                r"Intel\ShaderCache",
            ] {
                out.push(l.join(dir));
            }
            if let Some(low) = &p.low {
                out.push(low.join(r"NVIDIA\PerDriverVersion\DXCache"));
            }
        }
        Tip::Crashes => {
            out.push(l.join("CrashDumps"));
            out.push(l.join(r"Microsoft\Windows\WER\ReportArchive"));
            out.push(l.join(r"Microsoft\Windows\WER\ReportQueue"));
        }
        Tip::AppCaches => {
            if let Some(r) = &p.roaming {
                for cache in ["Cache", "Code Cache", "GPUCache"] {
                    out.push(r.join("discord").join(cache));
                }
            }
            out.push(l.join(r"Steam\htmlcache"));
            out.push(l.join(r"Spotify\Data"));
        }
        _ => {}
    }
    out.retain(|r| r.is_dir() && fs_guard::local(r));
    out
}

fn on_drive(path: &Path, letter: char) -> bool {
    path.to_str()
        .and_then(|s| s.chars().next())
        .is_some_and(|c| c.eq_ignore_ascii_case(&letter))
}

/// Los temporales recientes pueden pertenecer a un programa que está abierto.
pub(super) fn eligible(tip: Tip, modified: u64, now: u64) -> bool {
    tip != Tip::Temp || now.saturating_sub(modified) >= DAY_TICKS
}

fn measure_dir(dir: &Path, tip: Tip, now: u64, depth: u8, g: &mut Group) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
            continue;
        }
        if meta.is_dir() {
            if depth < 16 {
                measure_dir(&entry.path(), tip, now, depth + 1, g);
            }
        } else if eligible(tip, meta.last_write_time(), now) {
            g.bytes += meta.file_size();
            g.files += 1;
        }
    }
}

fn recycle_bin(letter: char) -> Option<(u64, u64)> {
    let mut info = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        SHQueryRecycleBinW(&HSTRING::from(format!("{letter}:\\")), &mut info).ok()?;
    }
    Some((info.i64Size.max(0) as u64, info.i64NumItems.max(0) as u64))
}

fn measure(tip: Tip, letter: char, p: &Places, now: u64) -> Group {
    let mut g = Group {
        tip,
        bytes: 0,
        files: 0,
    };
    if tip == Tip::RecycleBin {
        if let Some((bytes, files)) = recycle_bin(letter) {
            g.bytes = bytes;
            g.files = files;
        }
        return g;
    }
    for root in roots(tip, p).iter().filter(|r| on_drive(r, letter)) {
        measure_dir(root, tip, now, 0, &mut g);
    }
    g
}

/// Grupos seguros con espacio para liberar en esta unidad.
pub fn safe_groups(letter: char) -> Vec<Group> {
    let Some(p) = places() else {
        return vec![];
    };
    let now = now();
    SAFE.iter()
        .map(|&t| measure(t, letter, &p, now))
        .filter(|g| g.bytes > 0)
        .collect()
}

pub fn downloads() -> Option<PathBuf> {
    known(&FOLDERID_Downloads)
}

/// Si un archivo grande del análisis pertenece a un grupo para revisar.
pub fn matches(tip: Tip, f: &BigFile, now: u64, downloads: Option<&Path>) -> bool {
    let in_downloads = downloads.is_some_and(|d| f.path.starts_with(d));
    match tip {
        Tip::OldDownloads => in_downloads && f.days(now) >= 30,
        Tip::Unused => !in_downloads && f.size >= 100 << 20 && f.days(now) >= 180,
        _ => false,
    }
}

fn review(report: &Report) -> Vec<Group> {
    let now = now();
    let downloads = downloads();
    let mut out: Vec<Group> = [Tip::OldDownloads, Tip::Unused]
        .into_iter()
        .map(|tip| {
            let hits = report
                .files
                .iter()
                .filter(|f| matches(tip, f, now, downloads.as_deref()));
            let (bytes, files) = hits.fold((0, 0), |(b, n), f| (b + f.size, n + 1));
            Group { tip, bytes, files }
        })
        .filter(|g| g.bytes > 0)
        .collect();
    let updates: u64 = report.nodes[0]
        .children
        .iter()
        .map(|&c| &report.nodes[c as usize])
        .filter(|n| {
            ["windows.old", "$windows.~bt", "$windows.~ws"]
                .contains(&n.name.to_lowercase().as_str())
        })
        .map(|n| n.size)
        .sum();
    if updates > 0 {
        out.push(Group {
            tip: Tip::Updates,
            bytes: updates,
            files: 0,
        });
    }
    out
}

fn keep(report: &Report) -> Vec<Group> {
    let nodes = &report.nodes;
    let top = |names: &[&str]| -> u64 {
        nodes[0]
            .children
            .iter()
            .map(|&c| &nodes[c as usize])
            .filter(|n| names.contains(&n.name.to_lowercase().as_str()))
            .map(|n| n.size)
            .sum()
    };
    let games: u64 = nodes
        .iter()
        .filter(|n| {
            n.zone == Zone::Games
                && nodes
                    .get(n.parent as usize)
                    .is_none_or(|p| p.zone != Zone::Games)
        })
        .map(|n| n.size)
        .sum();
    [
        (Tip::Games, games),
        (Tip::Windows, top(&["windows"])),
        (
            Tip::Programs,
            top(&["program files", "program files (x86)", "programdata"]),
        ),
        (Tip::Paging, report.paging),
    ]
    .into_iter()
    .filter(|(_, bytes)| *bytes > 0)
    .map(|(tip, bytes)| Group {
        tip,
        bytes,
        files: 0,
    })
    .collect()
}

/// Ordena: primero lo seguro, luego lo que hay que revisar y al final lo que
/// conviene conservar. Dentro de cada bloque, de mayor a menor.
pub fn compose(report: &Report, mut safe: Vec<Group>) -> Vec<Group> {
    safe.sort_by_key(|g| std::cmp::Reverse(g.bytes));
    let mut rest = review(report);
    rest.sort_by_key(|g| std::cmp::Reverse(g.bytes));
    let mut kept = keep(report);
    kept.sort_by_key(|g| std::cmp::Reverse(g.bytes));
    safe.into_iter().chain(rest).chain(kept).collect()
}

pub fn groups(report: &Report) -> Vec<Group> {
    compose(report, safe_groups(report.drive.letter))
}

pub(super) fn purge_dir(dir: &Path, tip: Tip, now: u64, depth: u8, out: &mut Outcome) {
    // La carpeta queda abierta sin permitir que se renombre mientras se limpia.
    let Ok(_pin) = fs_guard::open_directory(dir) else {
        return;
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
            continue;
        }
        let path = entry.path();
        if meta.is_dir() {
            if depth < 16 && fs_guard::safe_name(&entry.file_name()) {
                purge_dir(&path, tip, now, depth + 1, out);
                // Solo se quita si quedó vacía.
                let _ = fs::remove_dir(&path);
            }
            continue;
        }
        if !eligible(tip, meta.last_write_time(), now) {
            continue;
        }
        match fs_guard::checked(&path, true) {
            Ok((file, stamp)) if fs_guard::delete(&file).is_ok() => {
                out.freed += stamp.size;
                out.files += 1;
            }
            _ => out.skipped += 1,
        }
    }
}

/// Limpia los grupos seguros elegidos en una unidad.
pub fn clean(tips: &[Tip], letter: char) -> Outcome {
    let mut out = Outcome {
        freed: 0,
        files: 0,
        skipped: 0,
    };
    let Some(p) = places() else {
        return out;
    };
    let now = now();
    for &tip in tips.iter().filter(|t| t.safety() == Safety::Safe) {
        if tip == Tip::RecycleBin {
            if let Some((bytes, files)) = recycle_bin(letter).filter(|b| b.0 > 0) {
                let flags = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
                let root = HSTRING::from(format!("{letter}:\\"));
                if unsafe { SHEmptyRecycleBinW(None, &root, flags) }.is_ok() {
                    out.freed += bytes;
                    out.files += files;
                }
            }
            continue;
        }
        for root in roots(tip, &p).iter().filter(|r| on_drive(r, letter)) {
            // Toda la cadena de carpetas hasta la caché queda fijada.
            if let Ok(_chain) = fs_guard::directories(root, false) {
                purge_dir(root, tip, now, 0, &mut out);
            }
        }
    }
    out
}

/// Comprueba que el archivo sigue siendo el mismo que se analizó.
fn unchanged(f: &BigFile) -> bool {
    let blocked = FILE_ATTRIBUTE_HIDDEN.0
        | FILE_ATTRIBUTE_SYSTEM.0
        | FILE_ATTRIBUTE_REPARSE_POINT.0
        | FILE_ATTRIBUTE_READONLY.0;
    let windows = crate::monitor::windows_dir();
    fs::symlink_metadata(&f.path).is_ok_and(|m| {
        m.is_file()
            && m.file_size() == f.size
            && m.last_write_time() == f.modified
            && m.file_attributes() & blocked == 0
    }) && f.path.is_absolute()
        && fs_guard::local(&f.path)
        && windows.is_none_or(|w| !f.path.starts_with(w))
}

/// Envía archivos a la Papelera. Si alguno no cabe, Windows pregunta antes de
/// borrarlo para siempre. Devuelve los que ya no están en su sitio.
pub fn recycle(files: &[BigFile]) -> (Vec<PathBuf>, u64, u64) {
    let ok: Vec<&BigFile> = files.iter().filter(|f| unchanged(f)).collect();
    let mut skipped = (files.len() - ok.len()) as u64;
    if ok.is_empty() {
        return (vec![], 0, skipped);
    }
    let mut list: Vec<u16> = vec![];
    for f in &ok {
        list.extend(f.path.as_os_str().encode_wide());
        list.push(0);
    }
    list.push(0);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(list.as_ptr()),
        fFlags: (FOF_ALLOWUNDO.0
            | FOF_NOCONFIRMATION.0
            | FOF_WANTNUKEWARNING.0
            | FOF_SILENT.0
            | FOF_NOERRORUI.0) as u16,
        ..Default::default()
    };
    unsafe {
        let _ = SHFileOperationW(&mut op);
    }
    let mut gone = vec![];
    let mut bytes = 0;
    for f in ok {
        if f.path.try_exists().is_ok_and(|e| !e) {
            bytes += f.size;
            gone.push(f.path.clone());
        } else {
            skipped += 1;
        }
    }
    (gone, bytes, skipped)
}
