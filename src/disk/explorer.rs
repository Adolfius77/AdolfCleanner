//! Estado de la pestaña Discos. Los análisis y las limpiezas se ejecutan en un
//! hilo y devuelven el resultado a la interfaz por un canal.
use super::{
    Drive, Report, advice,
    advice::{Safety, Tip},
    drives, now, scan,
    scan::Progress,
};
use crate::monitor::size;
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{
        Arc,
        atomic::Ordering,
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
};

pub type Notify = Option<Arc<dyn Fn() + Send + Sync>>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum View {
    #[default]
    Advice,
    Folders,
    Files,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Downloads,
    Unused,
}
impl Filter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Todos",
            Self::Downloads => "Descargas antiguas",
            Self::Unused => "Sin usar 6 meses",
        }
    }
    fn tip(self) -> Option<Tip> {
        match self {
            Self::All => None,
            Self::Downloads => Some(Tip::OldDownloads),
            Self::Unused => Some(Tip::Unused),
        }
    }
}

enum Event {
    Scanned(Box<Report>),
    Cancelled(char),
    Cleaned {
        letter: char,
        safe: Vec<advice::Group>,
        recycled: Vec<PathBuf>,
        freed: u64,
        files: u64,
        skipped: u64,
    },
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Scanning,
    Cleaning,
}

#[derive(Default)]
pub struct Explorer {
    pub drives: Vec<Drive>,
    pub reports: Vec<Report>,
    pub selected: char,
    pub view: View,
    pub filter: Filter,
    pub folder: u32,
    /// Índices de `Report::files` elegidos para enviar a la Papelera.
    pub picked: BTreeSet<usize>,
    pub progress: Arc<Progress>,
    pub work: Option<Work>,
    job: Option<Receiver<Event>>,
}

impl Explorer {
    pub fn refresh(&mut self) {
        self.drives = drives();
        let system = crate::monitor::windows_dir()
            .and_then(|w| w.to_str()?.chars().next())
            .map(|c| c.to_ascii_uppercase());
        if !self.drives.iter().any(|d| d.letter == self.selected) {
            self.selected = system
                .filter(|c| self.drives.iter().any(|d| d.letter == *c))
                .or(self.drives.first().map(|d| d.letter))
                .unwrap_or('C');
        }
        for r in &mut self.reports {
            if let Some(d) = self.drives.iter().find(|d| d.letter == r.drive.letter) {
                r.drive = d.clone();
            }
        }
    }
    pub fn drive(&self) -> Option<&Drive> {
        self.drives.iter().find(|d| d.letter == self.selected)
    }
    pub fn report(&self) -> Option<&Report> {
        self.reports
            .iter()
            .find(|r| r.drive.letter == self.selected)
    }
    fn report_mut(&mut self, letter: char) -> Option<&mut Report> {
        self.reports.iter_mut().find(|r| r.drive.letter == letter)
    }
    pub fn analyzed(&self, letter: char) -> bool {
        self.reports.iter().any(|r| r.drive.letter == letter)
    }
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    pub fn pick_drive(&mut self, letter: char) {
        if self.drives.iter().any(|d| d.letter == letter) && self.selected != letter {
            self.selected = letter;
            self.folder = 0;
            self.picked.clear();
            self.view = View::Advice;
        }
    }

    fn spawn(
        &mut self,
        work: Work,
        notify: Notify,
        task: impl FnOnce(mpsc::Sender<Event>, &Progress) + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.work = Some(work);
        self.progress.cancel.store(false, Ordering::Relaxed);
        let progress = Arc::clone(&self.progress);
        thread::spawn(move || {
            use windows::Win32::System::Com::*;
            // La Papelera usa componentes del Explorador que necesitan COM.
            let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
            let wake = notify.clone();
            task(tx.clone(), &progress);
            if com {
                unsafe { CoUninitialize() };
            }
            let _ = tx.send(Event::Done);
            if let Some(w) = wake {
                w();
            }
        });
    }

    /// Analiza una unidad, o todas si `which` es `None`.
    pub fn scan(&mut self, which: Option<char>, notify: Notify) {
        if self.busy() {
            return;
        }
        self.refresh();
        let targets: Vec<Drive> = self
            .drives
            .iter()
            .filter(|d| which.is_none_or(|c| c == d.letter))
            .cloned()
            .collect();
        if targets.is_empty() {
            return;
        }
        if let Some(first) = targets.first() {
            self.selected = which.unwrap_or(first.letter);
        }
        let wake = notify.clone();
        self.spawn(Work::Scanning, notify, move |tx, progress| {
            for drive in targets {
                if progress.cancelled() {
                    break;
                }
                let letter = drive.letter;
                let mut report = scan::analyze(drive, progress);
                if report.cancelled {
                    let _ = tx.send(Event::Cancelled(letter));
                    break;
                }
                report.groups = advice::groups(&report);
                let _ = tx.send(Event::Scanned(Box::new(report)));
                if let Some(w) = &wake {
                    w();
                }
            }
        });
    }
    pub fn cancel(&self) {
        self.progress.cancel.store(true, Ordering::Relaxed);
    }

    pub fn safe_total(&self) -> (u64, Vec<Tip>) {
        let Some(r) = self.report() else {
            return (0, vec![]);
        };
        let safe: Vec<_> = r
            .groups
            .iter()
            .filter(|g| g.tip.safety() == Safety::Safe)
            .collect();
        (
            safe.iter().map(|g| g.bytes).sum(),
            safe.iter().map(|g| g.tip).collect(),
        )
    }

    pub fn clean(&mut self, tips: Vec<Tip>, notify: Notify) {
        if self.busy() || tips.is_empty() {
            return;
        }
        let letter = self.selected;
        self.spawn(Work::Cleaning, notify, move |tx, _| {
            let out = advice::clean(&tips, letter);
            let _ = tx.send(Event::Cleaned {
                letter,
                safe: advice::safe_groups(letter),
                recycled: vec![],
                freed: out.freed,
                files: out.files,
                skipped: out.skipped,
            });
        });
    }

    pub fn recycle(&mut self, notify: Notify) {
        let Some(report) = self.report() else {
            return;
        };
        if self.busy() || self.picked.is_empty() {
            return;
        }
        let files: Vec<_> = self
            .picked
            .iter()
            .filter_map(|&i| report.files.get(i).cloned())
            .collect();
        let letter = self.selected;
        self.spawn(Work::Cleaning, notify, move |tx, _| {
            let (recycled, freed, skipped) = advice::recycle(&files);
            let _ = tx.send(Event::Cleaned {
                letter,
                safe: advice::safe_groups(letter),
                files: recycled.len() as u64,
                recycled,
                freed,
                skipped,
            });
        });
    }

    /// Atiende los resultados de los hilos. Devuelve mensajes para Actividad y
    /// si hay que volver a dibujar.
    pub fn tick(&mut self) -> (Vec<String>, bool) {
        let mut log = vec![];
        let Some(job) = self.job.take() else {
            return (log, false);
        };
        loop {
            match job.try_recv() {
                Ok(Event::Scanned(report)) => {
                    let letter = report.drive.letter;
                    log.push(format!(
                        "Análisis de {} · {} en {} archivos",
                        report.drive.short(),
                        size(report.scanned),
                        report.count
                    ));
                    self.reports.retain(|r| r.drive.letter != letter);
                    self.reports.push(*report);
                    if letter == self.selected {
                        self.folder = 0;
                        self.picked.clear();
                        self.view = View::Advice;
                    }
                }
                Ok(Event::Cancelled(letter)) => {
                    log.push(format!("Análisis de {letter}: cancelado"));
                }
                Ok(Event::Cleaned {
                    letter,
                    safe,
                    recycled,
                    freed,
                    files,
                    skipped,
                }) => {
                    let mut msg = if recycled.is_empty() {
                        format!("Espacio liberado · {} · {files} elementos", size(freed))
                    } else {
                        format!(
                            "{files} archivos en la Papelera · {} · Vacíala para liberar el espacio",
                            size(freed)
                        )
                    };
                    if skipped > 0 {
                        msg.push_str(&format!(" · {skipped} en uso o cambiados se omitieron"));
                    }
                    log.push(msg);
                    if let Some(r) = self.report_mut(letter) {
                        r.files.retain(|f| !recycled.contains(&f.path));
                        r.groups = advice::compose(r, safe);
                    }
                    self.picked.clear();
                    self.refresh();
                }
                Ok(Event::Done) | Err(TryRecvError::Disconnected) => {
                    self.work = None;
                    return (log, true);
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        self.job = Some(job);
        // Mientras se analiza, el progreso cambia en cada tick.
        (log, true)
    }

    pub fn folder_rows(&self) -> Vec<u32> {
        self.report()
            .and_then(|r| r.nodes.get(self.folder as usize))
            .map(|n| n.children.clone())
            .unwrap_or_default()
    }
    pub fn file_rows(&self) -> Vec<usize> {
        let Some(r) = self.report() else {
            return vec![];
        };
        let now = now();
        let downloads = advice::downloads();
        (0..r.files.len())
            .filter(|&i| {
                self.filter
                    .tip()
                    .is_none_or(|t| advice::matches(t, &r.files[i], now, downloads.as_deref()))
            })
            .collect()
    }
    pub fn scanning(&self) -> bool {
        self.work == Some(Work::Scanning)
    }
    pub fn total(&self) -> usize {
        if self.scanning() {
            return 0;
        }
        if self.report().is_none() {
            return 0;
        }
        match self.view {
            View::Advice => self.report().map_or(0, |r| r.groups.len()),
            View::Folders => self.folder_rows().len(),
            View::Files => self.file_rows().len(),
        }
    }
    pub fn open(&mut self, id: u32) {
        if self.report().is_some_and(|r| (id as usize) < r.nodes.len()) {
            self.folder = id;
        }
    }
    pub fn up(&mut self) {
        if let Some(parent) = self
            .report()
            .and_then(|r| r.nodes.get(self.folder as usize))
            .map(|n| n.parent)
            .filter(|&p| p != u32::MAX)
        {
            self.folder = parent;
        }
    }
    pub fn folder_path(&self) -> Option<PathBuf> {
        self.report().map(|r| r.path(self.folder))
    }
    pub fn toggle(&mut self, i: usize) {
        if !self.picked.remove(&i) && self.report().is_some_and(|r| i < r.files.len()) {
            self.picked.insert(i);
        }
    }
    pub fn select_all(&mut self) {
        let rows: BTreeSet<usize> = self.file_rows().into_iter().collect();
        if !rows.is_empty() && rows.is_subset(&self.picked) {
            self.picked.retain(|i| !rows.contains(i));
        } else {
            self.picked.extend(rows);
        }
    }
    pub fn picked_bytes(&self) -> u64 {
        self.report().map_or(0, |r| {
            self.picked
                .iter()
                .filter_map(|&i| r.files.get(i))
                .map(|f| f.size)
                .sum()
        })
    }
    pub fn set_filter(&mut self, filter: Filter) {
        self.filter = filter;
        self.view = View::Files;
    }
    pub fn review(&mut self, tip: Tip) {
        match tip {
            Tip::OldDownloads => self.set_filter(Filter::Downloads),
            Tip::Unused => self.set_filter(Filter::Unused),
            _ => {}
        }
    }
}
