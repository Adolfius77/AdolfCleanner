//! Escrituras preparadas en la misma carpeta, sin truncar el original.
use super::{Stamp, guard};
use std::{
    fs::{File, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use windows::{
    Win32::{Foundation::GENERIC_WRITE, Storage::FileSystem::*},
    core::{HSTRING, PCWSTR},
};

pub(super) fn read(path: &Path, limit: u64) -> io::Result<(String, Stamp, bool)> {
    let (mut file, id) = guard::config(path)?;
    if id.size > limit {
        return Err(ErrorKind::InvalidData.into());
    }
    let readonly = file.metadata()?.permissions().readonly();
    let mut text = String::new();
    file.read_to_string(&mut text)?;
    Ok((text, id, readonly))
}

fn prepare(path: &Path, data: &str) -> io::Result<(PathBuf, File)> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let tmp = path.with_file_name(format!(
        ".adolf-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = OpenOptions::new()
        .access_mode(GENERIC_WRITE.0 | DELETE.0)
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(&tmp)?;
    if let Err(err) = file
        .write_all(data.as_bytes())
        .and_then(|_| file.sync_all())
    {
        let _ = guard::delete(&file);
        return Err(err);
    }
    Ok((tmp, file))
}

pub(super) fn save(path: &Path, data: &str) -> io::Result<Stamp> {
    let (_, file) = prepare(path, data)?;
    if let Err(err) = guard::relocate(&file, path) {
        let _ = guard::delete(&file);
        return Err(err);
    }
    drop(file);
    let (written, id, _) = read(path, 2048)?;
    if written != data {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(id)
}

/// Sustituye el contenido de un archivo que sigue igual que en la revisión. Con
/// `relock` admite uno protegido, que se libera solo durante la sustitución.
pub(super) fn replace(
    path: &Path,
    expected: Stamp,
    old: &str,
    data: &str,
    relock: bool,
) -> io::Result<()> {
    let (tmp, file) = prepare(path, data)?;
    drop(file);
    let (candidate, tmp_id, locked) = read(&tmp, 256 * 1024)?;
    if candidate != data || locked {
        return Err(ErrorKind::InvalidData.into());
    }
    let result = (|| {
        let (current, id, readonly) = read(path, 256 * 1024)?;
        if (readonly && !relock) || id != expected || old != current {
            return Err(ErrorKind::InvalidData.into());
        }
        let open = readonly
            .then(|| guard::Unlocked::new(path, expected))
            .transpose()?;
        // Windows conserva los permisos del archivo de destino. No se ignoran
        // errores de permisos ni se intenta escribir como administrador.
        unsafe {
            ReplaceFileW(
                &HSTRING::from(path),
                &HSTRING::from(tmp.as_path()),
                PCWSTR::null(),
                REPLACE_FILE_FLAGS(0),
                None,
                None,
            )?;
        }
        drop(open);
        let (written, _, protected) = read(path, 256 * 1024)?;
        if written != data || protected != readonly {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(())
    })();
    if result.is_err()
        && let Ok((f, id)) = guard::checked(&tmp, true)
        && id == tmp_id
    {
        let _ = guard::delete(&f);
    }
    result
}
