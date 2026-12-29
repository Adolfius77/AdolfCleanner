//! Todas las mutaciones se hacen en el mismo handle que se validó. Los
//! directorios se mantienen abiertos sin compartir DELETE durante la operación.
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Error, ErrorKind},
    mem::offset_of,
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::{Component, Path, PathBuf},
};
use windows::Win32::{Foundation::HANDLE, Storage::FileSystem::*};
use windows::core::HSTRING;

const EXCLUDED: u32 = FILE_ATTRIBUTE_REPARSE_POINT.0
    | FILE_ATTRIBUTE_READONLY.0
    | FILE_ATTRIBUTE_SYSTEM.0
    | FILE_ATTRIBUTE_HIDDEN.0
    | FILE_ATTRIBUTE_OFFLINE.0;

fn handle(f: &File) -> HANDLE {
    HANDLE(f.as_raw_handle())
}
fn blocked() -> Error {
    Error::from(ErrorKind::PermissionDenied)
}
fn info(f: &File) -> io::Result<BY_HANDLE_FILE_INFORMATION> {
    let mut i = BY_HANDLE_FILE_INFORMATION::default();
    unsafe {
        GetFileInformationByHandle(handle(f), &mut i)?;
    }
    Ok(i)
}
pub(crate) fn local(path: &Path) -> bool {
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    let std::path::Prefix::Disk(drive) = prefix.kind() else {
        return false;
    };
    let root = format!("{}:\\", drive as char);
    path.is_absolute() && unsafe { GetDriveTypeW(&HSTRING::from(root)) == 3 }
}
pub(crate) fn directories(path: &Path, create: bool) -> io::Result<Vec<File>> {
    if !local(path) {
        return Err(blocked());
    }
    let mut pinned = Vec::new();
    let mut current = PathBuf::new();
    for part in path.components() {
        current.push(part);
        match part {
            Component::Prefix(_) | Component::RootDir => continue,
            Component::Normal(name) if safe_name(name) => {}
            _ => return Err(blocked()),
        }
        if create && !current.try_exists()? {
            fs::create_dir(&current)?;
        }
        pinned.push(open_directory(&current)?);
    }
    Ok(pinned)
}

// En la recursión el llamante ya mantiene abiertos todos los antecesores.
pub(crate) fn open_directory(path: &Path) -> io::Result<File> {
    let dir = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0 | FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(path)?;
    let attrs = info(&dir)?.dwFileAttributes;
    if attrs & (FILE_ATTRIBUTE_REPARSE_POINT.0 | FILE_ATTRIBUTE_DIRECTORY.0)
        != FILE_ATTRIBUTE_DIRECTORY.0
    {
        return Err(blocked());
    }
    Ok(dir)
}

pub(crate) fn safe_name(name: &std::ffi::OsStr) -> bool {
    name.to_str().is_some_and(|s| {
        !s.is_empty()
            && !s.ends_with([' ', '.'])
            && !s.contains(['/', '\\', ':'])
            && !s.chars().any(|c| {
                c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
    })
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) struct Stamp {
    volume: u32,
    index: u64,
    created: u64,
    modified: u64,
    pub size: u64,
}
pub(crate) fn checked(path: &Path, write: bool) -> io::Result<(File, Stamp)> {
    if !path.file_name().is_some_and(safe_name) {
        return Err(blocked());
    }
    let access = FILE_READ_ATTRIBUTES.0 | if write { DELETE.0 } else { 0 };
    let f = OpenOptions::new()
        .access_mode(access)
        .share_mode(if write {
            0
        } else {
            FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0
        })
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)?;
    validate(path, f, EXCLUDED)
}

/// Para inspeccionar configuraciones se admite solo lectura. Se excluyen
/// vínculos y se bloquean escrituras ajenas hasta soltar el archivo.
pub(crate) fn config(path: &Path) -> io::Result<(File, Stamp)> {
    let f = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)?;
    validate(path, f, EXCLUDED & !FILE_ATTRIBUTE_READONLY.0)
}

/// Archivo de configuración con la protección contra escritura quitada un
/// momento. Vuelve a quedar protegido al soltarse, aunque algo falle a medias.
pub(crate) struct Unlocked(PathBuf);
impl Unlocked {
    pub fn new(path: &Path, expected: Stamp) -> io::Result<Self> {
        let (file, stamp) = attributes(path)?;
        if stamp != expected {
            return Err(blocked());
        }
        protect(&file, false)?;
        Ok(Self(path.into()))
    }
}
impl Drop for Unlocked {
    fn drop(&mut self) {
        // Un antivirus puede tener abierto un instante el archivo recién escrito.
        for _ in 0..10 {
            let done = attributes(&self.0).and_then(|(file, _)| protect(&file, true));
            if done.is_ok() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
}
/// Abre un archivo solo para cambiar sus atributos, con las mismas exclusiones
/// que `config`.
fn attributes(path: &Path) -> io::Result<(File, Stamp)> {
    let f = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0 | FILE_WRITE_ATTRIBUTES.0)
        .share_mode(FILE_SHARE_READ.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)?;
    validate(path, f, EXCLUDED & !FILE_ATTRIBUTE_READONLY.0)
}
fn protect(f: &File, on: bool) -> io::Result<()> {
    let now = info(f)?.dwFileAttributes;
    let next = if on {
        now | FILE_ATTRIBUTE_READONLY.0
    } else {
        now & !FILE_ATTRIBUTE_READONLY.0
    };
    // Las fechas a cero se conservan. Sin ningún atributo hay que pedir NORMAL,
    // porque un cero significa «no cambiar».
    let data = FILE_BASIC_INFO {
        FileAttributes: if next == 0 {
            FILE_ATTRIBUTE_NORMAL.0
        } else {
            next
        },
        ..Default::default()
    };
    unsafe {
        SetFileInformationByHandle(
            handle(f),
            FileBasicInfo,
            (&raw const data).cast(),
            size_of_val(&data) as u32,
        )?;
    }
    Ok(())
}

fn validate(path: &Path, f: File, excluded: u32) -> io::Result<(File, Stamp)> {
    let i = info(&f)?;
    if i.dwFileAttributes & (excluded | FILE_ATTRIBUTE_DIRECTORY.0) != 0 || i.nNumberOfLinks != 1 {
        return Err(blocked());
    }
    let mut real = [0; 4096];
    let n =
        unsafe { GetFinalPathNameByHandleW(handle(&f), &mut real, FILE_NAME_NORMALIZED) } as usize;
    if n == 0 || n >= real.len() {
        return Err(blocked());
    }
    let resolved = String::from_utf16(&real[..n]).map_err(|_| blocked())?;
    let actual = resolved.strip_prefix(r"\\?\").ok_or_else(blocked)?;
    if !actual.eq_ignore_ascii_case(path.to_str().ok_or_else(blocked)?) {
        return Err(blocked());
    }
    let pair = |hi: u32, lo: u32| (u64::from(hi) << 32) | u64::from(lo);
    let stamp = Stamp {
        volume: i.dwVolumeSerialNumber,
        index: pair(i.nFileIndexHigh, i.nFileIndexLow),
        created: crate::monitor::ticks(i.ftCreationTime),
        modified: crate::monitor::ticks(i.ftLastWriteTime),
        size: pair(i.nFileSizeHigh, i.nFileSizeLow),
    };
    Ok((f, stamp))
}

pub(crate) fn delete(f: &File) -> io::Result<()> {
    let data = FILE_DISPOSITION_INFO { DeleteFile: true };
    unsafe {
        SetFileInformationByHandle(
            handle(f),
            FileDispositionInfo,
            (&raw const data).cast(),
            size_of_val(&data) as u32,
        )?;
    }
    Ok(())
}
pub(crate) fn relocate(f: &File, dest: &Path) -> io::Result<()> {
    if !dest.file_name().is_some_and(safe_name) || dest.try_exists()? {
        return Err(blocked());
    }
    let name: Vec<u16> = dest.as_os_str().encode_wide().collect();
    let n = size_of_val(name.as_slice());
    if n > 65534 {
        return Err(blocked());
    }
    // FILE_RENAME_INFO termina en un array flexible. La memoria inicializada a
    // cero deja ReplaceIfExists desactivado incluso ante una creación concurrente.
    let len = size_of::<FILE_RENAME_INFO>() + n;
    let mut memory = vec![0usize; len.div_ceil(size_of::<usize>())];
    let raw = memory.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    unsafe {
        (*raw).FileNameLength = n as u32;
        let dst = raw
            .cast::<u8>()
            .add(offset_of!(FILE_RENAME_INFO, FileName))
            .cast::<u16>();
        std::ptr::copy_nonoverlapping(name.as_ptr(), dst, name.len());
        SetFileInformationByHandle(handle(f), FileRenameInfo, raw.cast(), len as u32)?;
    }
    Ok(())
}
