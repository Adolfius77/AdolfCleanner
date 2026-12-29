//! Recorrido en paralelo de una unidad completa. Cada lector toma una carpeta
//! de una cola compartida y publica sus subcarpetas. Solo se leen los datos que
//! Windows devuelve al listar la carpeta: no se abre ningún archivo.
use super::{BigFile, Drive, Kind, Node, Report, Zone};
use std::{
    ffi::{OsString, c_void},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    sync::{
        Condvar, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{Foundation::HANDLE, Storage::FileSystem::*},
    core::HSTRING,
};

/// Archivos desde este tamaño entran en la lista de archivos grandes.
pub const BIG: u64 = 20 << 20;
const KEEP_BIG: usize = 400;
/// Archivos en la nube que no ocupan espacio local.
const CLOUD: u32 = FILE_ATTRIBUTE_OFFLINE.0
    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0
    | FILE_ATTRIBUTE_RECALL_ON_OPEN.0;

#[derive(Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    pub drive: AtomicU32,
    pub cancel: AtomicBool,
}
impl Progress {
    pub fn reset(&self, letter: char) {
        self.files.store(0, Ordering::Relaxed);
        self.bytes.store(0, Ordering::Relaxed);
        self.drive.store(letter as u32, Ordering::Relaxed);
    }
    pub fn letter(&self) -> char {
        char::from_u32(self.drive.load(Ordering::Relaxed)).unwrap_or('?')
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

struct Job {
    path: PathBuf,
    node: u32,
    zone: Zone,
    depth: u16,
}
struct Queue {
    jobs: Vec<Job>,
    active: usize,
}
struct Shared<'a> {
    queue: Mutex<Queue>,
    ready: Condvar,
    nodes: Mutex<Vec<Node>>,
    progress: &'a Progress,
}
#[derive(Default)]
struct Local {
    kinds: [u64; 10],
    big: Vec<BigFile>,
    count: u64,
    bytes: u64,
    denied: u64,
    paging: u64,
}

pub fn analyze(drive: Drive, progress: &Progress) -> Report {
    let root = drive.root();
    analyze_at(drive, root, progress)
}

/// Recorre `root` como si fuera la raíz de la unidad. Las pruebas lo usan con
/// una carpeta temporal.
pub(super) fn analyze_at(drive: Drive, root: PathBuf, progress: &Progress) -> Report {
    let start = Instant::now();
    progress.reset(drive.letter);
    let shared = Shared {
        queue: Mutex::new(Queue {
            jobs: vec![Job {
                path: root.clone(),
                node: 0,
                zone: Zone::Normal,
                depth: 0,
            }],
            active: 0,
        }),
        ready: Condvar::new(),
        nodes: Mutex::new(vec![Node {
            name: root.to_string_lossy().into(),
            parent: u32::MAX,
            size: 0,
            own: 0,
            files: 0,
            children: vec![],
            zone: Zone::Normal,
            denied: false,
        }]),
        progress,
    };
    let workers = workers();
    let parts: Vec<Local> = thread::scope(|s| {
        let handles: Vec<_> = (0..workers)
            .filter_map(|_| {
                thread::Builder::new()
                    .spawn_scoped(s, || work(&shared))
                    .ok()
            })
            .collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    let mut report = Report {
        drive,
        nodes: shared.nodes.into_inner().unwrap_or_default(),
        kinds: [0; 10],
        files: vec![],
        scanned: 0,
        count: 0,
        denied: 0,
        paging: 0,
        seconds: 0.,
        cancelled: progress.cancelled(),
        groups: vec![],
    };
    for mut part in parts {
        for (total, add) in report.kinds.iter_mut().zip(part.kinds) {
            *total += add;
        }
        report.files.append(&mut part.big);
        report.scanned += part.bytes;
        report.count += part.count;
        report.denied += part.denied;
        report.paging += part.paging;
    }
    finish(&mut report);
    report.seconds = start.elapsed().as_secs_f32();
    report
}

/// Con más de cuatro lectores Windows no lista más rápido: solo aumenta la
/// espera entre ellos (medido en una unidad NVMe con 12 hilos).
fn workers() -> usize {
    thread::available_parallelism()
        .map_or(4, usize::from)
        .clamp(2, 4)
}

/// Suma los tamaños de abajo arriba y ordena por tamaño. Los hijos siempre
/// tienen un índice mayor que su carpeta padre.
fn finish(report: &mut Report) {
    let nodes = &mut report.nodes;
    for n in nodes.iter_mut() {
        n.size = n.own;
    }
    for i in (1..nodes.len()).rev() {
        let (size, parent) = (nodes[i].size, nodes[i].parent as usize);
        if parent < i {
            nodes[parent].size += size;
        }
    }
    let sizes: Vec<u64> = nodes.iter().map(|n| n.size).collect();
    for n in nodes.iter_mut() {
        n.children
            .sort_unstable_by_key(|&c| std::cmp::Reverse(sizes[c as usize]));
    }
    report
        .files
        .sort_unstable_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
    report.files.truncate(KEEP_BIG);
}

fn take(shared: &Shared) -> Option<Job> {
    let mut q = shared.queue.lock().ok()?;
    loop {
        if shared.progress.cancelled() {
            shared.ready.notify_all();
            return None;
        }
        if let Some(job) = q.jobs.pop() {
            q.active += 1;
            return Some(job);
        }
        if q.active == 0 {
            shared.ready.notify_all();
            return None;
        }
        q = shared
            .ready
            .wait_timeout(q, Duration::from_millis(100))
            .ok()?
            .0;
    }
}

fn work(shared: &Shared) -> Local {
    let mut local = Local::default();
    while let Some(job) = take(shared) {
        let children = visit(&job, shared.progress, &mut local);
        let mut jobs = Vec::with_capacity(children.dirs.len());
        if let Ok(mut nodes) = shared.nodes.lock() {
            let parent = job.node as usize;
            nodes[parent].own = children.own;
            nodes[parent].files = children.files;
            nodes[parent].denied = children.denied;
            for (name, zone) in children.dirs {
                let id = nodes.len() as u32;
                let label: Box<str> = name.to_string_lossy().into();
                jobs.push(Job {
                    path: job.path.join(&name),
                    node: id,
                    zone,
                    depth: job.depth + 1,
                });
                nodes.push(Node {
                    name: label,
                    parent: job.node,
                    size: 0,
                    own: 0,
                    files: 0,
                    children: vec![],
                    zone,
                    denied: false,
                });
                nodes[parent].children.push(id);
            }
        }
        if let Ok(mut q) = shared.queue.lock() {
            q.jobs.append(&mut jobs);
            q.active -= 1;
        }
        shared.ready.notify_all();
    }
    local
}

struct Listing {
    own: u64,
    files: u64,
    denied: bool,
    dirs: Vec<(OsString, Zone)>,
}

/// Cierra la búsqueda de Windows al salir, también si hay un error.
struct Search(HANDLE);
impl Drop for Search {
    fn drop(&mut self) {
        unsafe {
            let _ = FindClose(self.0);
        }
    }
}

/// Patrón de búsqueda con el prefijo que admite rutas largas y nombres que
/// terminan en punto o espacio.
pub(super) fn pattern(dir: &Path) -> HSTRING {
    let mut wide: Vec<u16> = vec![];
    let raw: Vec<u16> = dir.as_os_str().encode_wide().collect();
    if !raw.starts_with(&[b'\\' as u16, b'\\' as u16]) {
        wide.extend(r"\\?\".encode_utf16());
    }
    wide.extend(raw);
    if wide.last() != Some(&(b'\\' as u16)) {
        wide.push(b'\\' as u16);
    }
    wide.push(b'*' as u16);
    HSTRING::from_wide(&wide)
}

fn visit(job: &Job, progress: &Progress, local: &mut Local) -> Listing {
    let mut out = Listing {
        own: 0,
        files: 0,
        denied: false,
        dirs: vec![],
    };
    let mut data = WIN32_FIND_DATAW::default();
    // Búsqueda básica y por lotes grandes: no pide el nombre corto 8.3.
    let search = unsafe {
        FindFirstFileExW(
            &pattern(&job.path),
            FindExInfoBasic,
            &mut data as *mut _ as *mut c_void,
            FindExSearchNameMatch,
            None,
            FIND_FIRST_EX_LARGE_FETCH,
        )
    };
    let Ok(handle) = search else {
        out.denied = true;
        local.denied += 1;
        return out;
    };
    let _search = Search(handle);
    loop {
        visit_entry(job, &data, &mut out, local);
        if unsafe { FindNextFileW(handle, &mut data) }.is_err() {
            break;
        }
    }
    local.count += out.files;
    local.bytes += out.own;
    progress.files.fetch_add(out.files, Ordering::Relaxed);
    progress.bytes.fetch_add(out.own, Ordering::Relaxed);
    out
}

fn visit_entry(job: &Job, data: &WIN32_FIND_DATAW, out: &mut Listing, local: &mut Local) {
    let len = data.cFileName.iter().position(|c| *c == 0).unwrap_or(260);
    let wide = &data.cFileName[..len];
    if wide == [b'.' as u16] || wide == [b'.' as u16, b'.' as u16] || wide.is_empty() {
        return;
    }
    let name = OsString::from_wide(wide);
    let attrs = data.dwFileAttributes;
    if attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
        // Los puntos de unión llevan a carpetas que ya se cuentan en su sitio.
        if attrs & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 {
            let zone = job.zone.child(&name.to_string_lossy(), job.depth == 0);
            out.dirs.push((name, zone));
        }
        return;
    }
    if attrs & CLOUD != 0 {
        return;
    }
    let size = (u64::from(data.nFileSizeHigh) << 32) | u64::from(data.nFileSizeLow);
    out.own += size;
    out.files += 1;
    let system = attrs & FILE_ATTRIBUTE_SYSTEM.0 != 0;
    if system && job.depth == 0 {
        // pagefile.sys, hiberfil.sys y swapfile.sys.
        local.paging += size;
    }
    let kind = if system {
        Kind::System
    } else {
        job.zone
            .kind()
            .unwrap_or_else(|| Kind::of(Path::new(&name)))
    };
    local.kinds[kind.index()] += size;
    if size >= BIG
        && job.zone == Zone::Normal
        && attrs & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0) == 0
    {
        local.big.push(BigFile {
            path: job.path.join(&name),
            size,
            modified: crate::monitor::ticks(data.ftLastWriteTime),
            kind,
        });
        if local.big.len() > KEEP_BIG * 4 {
            local
                .big
                .sort_unstable_by_key(|f| std::cmp::Reverse(f.size));
            local.big.truncate(KEEP_BIG);
        }
    }
}
