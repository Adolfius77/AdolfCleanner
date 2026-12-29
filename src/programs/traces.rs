//! Los restos solo se buscan para apps cuya desaparición se ha comprobado.
//! Las carpetas se pueden inspeccionar. Una acción independiente permite
//! enviar a la Papelera solo archivos temporales directos de una caché local.
use super::{Entry, Inventory, Method, Status, Tab};
use crate::{
    cleanup::{fs_guard, known},
    disk::{self, BigFile, Kind},
};
use std::{
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, FOLDERID_RoamingAppData};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Candidate {
    path: PathBuf,
    modified: u64,
    stamp: fs_guard::Stamp,
}
fn allowed_name(name: &str) -> bool {
    name.len() >= 3
        && fs_guard::safe_name(name.as_ref())
        && !name.contains(['*', '?', '"', '<', '>', '|'])
        && !matches!(
            name.to_ascii_lowercase().as_str(),
            "microsoft"
                | "windows"
                | "packages"
                | "programs"
                | "google"
                | "temp"
                | "cache"
                | "common files"
                | "users"
                | "adobe"
                | "mozilla"
                | "nvidia"
                | "local"
                | "roaming"
                | "data"
        )
}
pub(super) fn inspect(dir: &Path) -> Vec<Candidate> {
    let Ok(_guards) = fs_guard::directories(dir, false) else {
        return vec![];
    };
    let Ok(contents) = fs::read_dir(dir) else {
        return vec![];
    };
    let mut files: Vec<_> = contents
        .take(4096)
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let ext = path.extension()?.to_str()?.to_ascii_lowercase();
            if !matches!(ext.as_str(), "tmp" | "cache") {
                return None;
            }
            let (file, stamp) = fs_guard::checked(&path, false).ok()?;
            let modified = file.metadata().ok()?.last_write_time();
            Some(Candidate {
                path,
                modified,
                stamp,
            })
        })
        .collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
}
pub(super) fn find(removed: &[Entry], data: &Inventory) -> Vec<Entry> {
    if removed.is_empty() || !data.desktop_ok || !data.store_ok {
        return vec![];
    }
    let mut out: Vec<Entry> = vec![];
    let local = known(&FOLDERID_LocalAppData);
    let roaming = known(&FOLDERID_RoamingAppData);
    for app in removed {
        if !allowed_name(&app.name)
            || data
                .entries
                .iter()
                .any(|e| e.name.eq_ignore_ascii_case(&app.name))
        {
            continue;
        }
        let mut folders = vec![];
        if app.tab() == Tab::Desktop {
            if let Some(path) = &app.folder
                && path
                    .file_name()
                    .is_some_and(|s| s.eq_ignore_ascii_case(&app.name))
            {
                folders.push((path.clone(), false));
            }
            if let Some(base) = &local {
                folders.push((base.join(&app.name), true));
            }
            if let Some(base) = &roaming {
                folders.push((base.join(&app.name), false));
            }
        } else if let Some(base) = &local
            && let Some((short, publisher)) = app.key.split_once('_')
            && let Some((_, publisher)) = publisher.rsplit_once('_')
            && allowed_name(short)
            && allowed_name(publisher)
        {
            folders.push((
                base.join("Packages").join(format!("{short}_{publisher}")),
                false,
            ));
        }
        for (folder, allow_cache) in folders {
            if out.iter().any(|e| e.folder.as_ref() == Some(&folder))
                || data
                    .entries
                    .iter()
                    .filter_map(|e| e.folder.as_ref())
                    .any(|p| p.starts_with(&folder))
                || fs_guard::directories(&folder, false).is_err()
            {
                continue;
            }
            let cache = if allow_cache {
                inspect(&folder.join("Cache"))
            } else {
                vec![]
            };
            let bytes = cache.iter().map(|f| f.stamp.size).sum::<u64>();
            out.push(Entry {
                key: app.key.clone(),
                name: app.name.clone(),
                publisher: folder.display().to_string(),
                version: String::new(),
                bytes: (bytes > 0).then_some(bytes),
                date: None,
                drive: super::drive_letter(&folder),
                folder: Some(folder),
                icon: String::new(),
                method: Method::Trace,
                cache,
            });
        }
    }
    out
}
pub(super) fn clean(entry: &Entry, removed: &[Entry], data: &Inventory) -> Status {
    if !entry.can_clean() || !find(removed, data).contains(entry) {
        return Status::Changed;
    }
    let Some(dir) = entry.folder.as_ref().map(|d| d.join("Cache")) else {
        return Status::Changed;
    };
    let Ok(_guards) = fs_guard::directories(&dir, false) else {
        return Status::Changed;
    };
    if inspect(&dir) != entry.cache {
        return Status::Changed;
    }
    let files: Vec<_> = entry
        .cache
        .iter()
        .map(|f| BigFile {
            path: f.path.clone(),
            size: f.stamp.size,
            modified: f.modified,
            kind: Kind::Other,
        })
        .collect();
    let (gone, _, skipped) = disk::recycle(&files);
    if skipped == 0 && gone.len() == files.len() {
        Status::Cleaned
    } else {
        Status::Error
    }
}
