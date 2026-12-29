//! Inventario del usuario. Las operaciones largas y la verificación se realizan
//! en otro hilo. La interfaz solo puede pedir acciones sobre entradas del inventario.
mod desktop;
mod export;
mod spare;
mod store;
#[cfg(test)]
pub(crate) mod tests;
mod traces;

pub use desktop::{Registered, registered_as};
pub use spare::Pick;

use crate::{
    disk::{self, explorer::Notify},
    launcher::fold,
    optimize::Shortcut,
};
use std::{
    cmp::Ordering,
    collections::BTreeMap,
    path::{Component, Path, PathBuf, Prefix},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};

/// Letra de la ruta registrada. No depende del disco que contiene Windows
/// ni de la carpeta en la que se guarda el icono de la aplicación.
fn drive_letter(path: &Path) -> Option<char> {
    let Component::Prefix(p) = path.components().next()? else {
        return None;
    };
    let Prefix::Disk(letter) = p.kind() else {
        return None;
    };
    path.has_root()
        .then_some(char::from(letter).to_ascii_uppercase())
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Volume {
    #[default]
    All,
    Drive(char),
    Unknown,
}
impl Volume {
    pub fn description(self) -> String {
        match self {
            Self::All => "Todos los discos".into(),
            Self::Unknown => "Sin ubicación".into(),
            Self::Drive(letter) => format!("Disco {letter}:"),
        }
    }
    pub fn label(self) -> String {
        match self {
            Self::All | Self::Unknown => crate::i18n::tr(&self.description()).into_owned(),
            Self::Drive(letter) => format!("{letter}:"),
        }
    }
    fn matches(self, letter: Option<char>) -> bool {
        match self {
            Self::All => true,
            Self::Unknown => letter.is_none(),
            Self::Drive(d) => letter == Some(d),
        }
    }
}
pub const DRIVES_PER_PAGE: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Tab {
    #[default]
    Desktop,
    Store,
    Traces,
}
impl Tab {
    pub fn label(self) -> &'static str {
        match self {
            Self::Desktop => "Escritorio",
            Self::Store => "Microsoft Store",
            Self::Traces => "Restos",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    #[default]
    Name,
    Size,
    Date,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Volume(Volume),
    DrivePage(bool),
    Tab(Tab),
    Sort(Sort),
    Search,
    Clear,
    Type(char),
    Inspect(usize),
    Folder(usize),
    System,
    Cleanup(usize),
    Export,
    /// Abre la lista de apps de Windows que sobran.
    Spare,
    /// Marca o desmarca una de esa lista.
    Pick(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Method {
    Msi(String),
    Wizard(PathBuf, Option<crate::cleanup::fs_guard::Stamp>),
    Store,
    Settings,
    Trace,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub key: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub bytes: Option<u64>,
    pub date: Option<u32>,
    pub drive: Option<char>,
    pub folder: Option<PathBuf>,
    pub icon: String,
    pub method: Method,
    cache: Vec<traces::Candidate>,
}
impl Entry {
    pub fn volume_name(&self) -> String {
        self.drive.map_or_else(|| "—".into(), |d| format!("{d}:"))
    }
    pub fn tab(&self) -> Tab {
        match self.method {
            Method::Store => Tab::Store,
            Method::Trace => Tab::Traces,
            _ => Tab::Desktop,
        }
    }
    pub fn when(&self) -> String {
        self.date
            .map(|d| crate::i18n::date((d / 10000, d / 100 % 100, d % 100)))
            .unwrap_or_else(|| "—".into())
    }
    pub fn source(&self) -> &'static str {
        match self.method {
            Method::Msi(_) => "Windows Installer",
            Method::Wizard(..) => "Asistente del programa",
            Method::Settings => "Configuración de Windows",
            Method::Store => "Microsoft Store",
            Method::Trace => "Carpeta encontrada",
        }
    }
    pub fn can_clean(&self) -> bool {
        self.method == Method::Trace && self.bytes.is_some_and(|v| v > 0)
    }
}

#[derive(Default)]
struct Inventory {
    entries: Vec<Entry>,
    drives: Vec<char>,
    registered: std::collections::HashSet<String>,
    desktop_ok: bool,
    store_ok: bool,
}
impl Inventory {
    fn load() -> Self {
        let (mut entries, desktop_ok, registered) = desktop::list();
        let packages = store::list();
        let store_ok = packages.is_ok();
        entries.extend(packages.unwrap_or_default());
        let drives = disk::drives().into_iter().map(|d| d.letter).collect();
        Self {
            entries,
            drives,
            registered,
            desktop_ok,
            store_ok,
        }
    }
    fn reliable(&self, tab: Tab) -> bool {
        match tab {
            Tab::Desktop => self.desktop_ok,
            Tab::Store => self.store_ok,
            Tab::Traces => self.desktop_ok && self.store_ok,
        }
    }
    fn current(&self, old: &Entry) -> bool {
        self.reliable(old.tab()) && self.entries.iter().any(|item| item == old)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Removed,
    StillPresent,
    Changed,
    Settings,
    Error,
    Incomplete,
    Cleaned,
    AllRemoved,
    SomeLeft,
}
impl Status {
    fn message(self) -> &'static str {
        match self {
            Self::Removed => "Ya no figura en la lista. Revisa la pestaña Restos.",
            Self::StillPresent => {
                "Sigue en la lista. Cuando termine el asistente, pulsa Actualizar."
            }
            Self::Changed => "La entrada cambió. Vuelve a revisarla.",
            Self::Settings => "Termina en Windows y pulsa Actualizar para comprobar el resultado.",
            Self::Error => "No se pudo completar la operación. Revisa la aplicación en Windows.",
            Self::Incomplete => "No se pudo verificar el resultado. Pulsa Actualizar.",
            Self::Cleaned => "Se envió la caché seleccionada a la Papelera.",
            Self::AllRemoved => "Se quitaron las apps elegidas.",
            Self::SomeLeft => "Algunas apps siguen en la lista. Ciérralas y vuelve a intentarlo.",
        }
    }
}
/// Lo que se pide al hilo que lee el inventario.
enum Request {
    Refresh,
    /// Desinstalar un programa o limpiar sus restos.
    One(Box<Entry>),
    /// Quitar varias apps de la Store.
    Many(Vec<Entry>),
}
struct Reply {
    data: Inventory,
    watch: Vec<Entry>,
    removed: Vec<Entry>,
    outcome: Option<(Status, String)>,
}

#[derive(Default)]
pub struct Programs {
    data: Inventory,
    pub volume: Volume,
    drive_page: usize,
    counts: BTreeMap<Option<char>, usize>,
    // Estas dos listas solo viven durante la sesión. Una ausencia en un
    // inventario incompleto nunca se interpreta como una desinstalación.
    watch: Vec<Entry>,
    removed: Vec<Entry>,
    job: Option<Receiver<Reply>>,
    pub loaded: bool,
    pub changing: bool,
    pub note: Option<(&'static str, bool)>,
    pub tab: Tab,
    pub query: String,
    pub typing: bool,
    pub sort: Sort,
    pub descending: bool,
    pub filtered: Vec<usize>,
}
impl Programs {
    pub fn drives(&self) -> &[char] {
        &self.data.drives
    }
    pub fn drive_page(&self) -> usize {
        self.drive_page
    }
    pub fn matches_in(&self, volume: Volume) -> usize {
        match volume {
            Volume::All => self.counts.values().sum(),
            Volume::Unknown => self.counts.get(&None).copied().unwrap_or(0),
            Volume::Drive(d) => self.counts.get(&Some(d)).copied().unwrap_or(0),
        }
    }
    fn drive_available(&self, volume: Volume) -> bool {
        match volume {
            Volume::Drive(d) => self.drives().contains(&d),
            _ => true,
        }
    }
    fn show_selected_drive(&mut self) {
        if let Volume::Drive(d) = self.volume
            && let Some(i) = self.drives().iter().position(|&letter| letter == d)
        {
            self.drive_page = i / DRIVES_PER_PAGE;
        } else {
            self.drive_page = 0;
        }
    }
    fn update_inventory(&mut self, mut inventory: Inventory) {
        // Un volumen puede carecer de información de capacidad y aun así
        // tener aplicaciones con una ruta de instalación conocida.
        inventory
            .drives
            .extend(inventory.entries.iter().filter_map(|e| e.drive));
        inventory.drives.sort_unstable();
        inventory.drives.dedup();
        self.data = inventory;
        if !self.drive_available(self.volume) {
            self.volume = Volume::All;
            self.note = Some((
                "El disco ya no está disponible. Se muestran todos los discos.",
                false,
            ));
        }
        self.show_selected_drive();
        self.rebuild();
    }
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    pub fn complete(&self) -> bool {
        self.data.reliable(self.tab)
    }
    pub fn entry(&self, i: usize) -> Option<&Entry> {
        self.data.entries.get(i)
    }
    pub fn visible(&self, i: usize) -> Option<&Entry> {
        if self.busy() || !self.filtered.contains(&i) {
            return None;
        }
        self.entry(i)
    }
    pub fn totals(&self) -> (usize, u64) {
        self.filtered
            .iter()
            .filter_map(|&i| self.entry(i)?.bytes)
            .fold((0, 0), |(n, total), b| (n + 1, total.saturating_add(b)))
    }
    pub fn count(&self, tab: Tab) -> usize {
        self.data
            .entries
            .iter()
            .filter(|e| e.tab() == tab && self.volume.matches(e.drive))
            .count()
    }
    pub fn refresh(&mut self, notify: Notify) {
        self.start(Request::Refresh, notify);
    }
    pub fn confirmed(&mut self, entry: Entry, notify: Notify) {
        if self.busy() || !self.filtered.iter().any(|&i| self.entry(i) == Some(&entry)) {
            return;
        }
        self.start(Request::One(Box::new(entry)), notify);
    }
    /// Quita varias apps de la Store que el usuario acaba de revisar.
    pub fn remove_all(&mut self, apps: Vec<Entry>, notify: Notify) {
        if !apps.is_empty() {
            self.start(Request::Many(apps), notify);
        }
    }
    fn start(&mut self, request: Request, notify: Notify) {
        if self.busy() {
            return;
        }
        self.note = None;
        self.changing = !matches!(request, Request::Refresh);
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        let watch = self.watch.clone();
        let removed = self.removed.clone();
        thread::spawn(move || {
            let result = work(request, watch, removed);
            let _ = tx.send(result);
            if let Some(wake) = notify {
                wake();
            }
        });
    }
    pub fn poll(&mut self) -> Option<Option<String>> {
        let job = self.job.as_ref()?;
        let result = match job.try_recv() {
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => None,
            Ok(result) => Some(result),
        };
        self.job = None;
        self.changing = false;
        let Some(reply) = result else {
            self.note = Some((Status::Error.message(), false));
            return Some(None);
        };
        self.loaded = true;
        self.watch = reply.watch;
        self.removed = reply.removed;
        self.note = reply.outcome.as_ref().map(|(s, _)| {
            (
                s.message(),
                matches!(
                    s,
                    Status::Removed | Status::Cleaned | Status::Settings | Status::AllRemoved
                ),
            )
        });
        self.update_inventory(reply.data);
        Some(
            reply
                .outcome
                .map(|(s, name)| format!("{} · {}", name, s.message())),
        )
    }
    pub fn filter(&mut self, action: Action) {
        match action {
            Action::Volume(volume) => {
                if !self.drive_available(volume) {
                    return;
                }
                self.volume = volume;
                self.typing = false;
                self.show_selected_drive();
            }
            Action::DrivePage(next) => {
                let last = self.drives().len().saturating_sub(1) / DRIVES_PER_PAGE;
                self.drive_page = if next {
                    (self.drive_page + 1).min(last)
                } else {
                    self.drive_page.saturating_sub(1)
                };
                return;
            }
            Action::Search => {
                self.typing = true;
                return;
            }
            Action::Tab(tab) => {
                if tab == Tab::Traces && self.sort == Sort::Date {
                    self.sort = Sort::Name;
                    self.descending = false;
                }
                self.tab = tab;
                self.query.clear();
                self.typing = false;
            }
            Action::Clear => {
                self.query.clear();
                self.typing = false;
            }
            Action::Sort(sort) => {
                self.descending = if sort == self.sort {
                    !self.descending
                } else {
                    sort != Sort::Name
                };
                self.sort = sort;
            }
            Action::Type(ch) => {
                if ch == '\u{8}' {
                    self.query.pop();
                } else if !ch.is_control() && self.query.chars().count() < 70 {
                    self.query.push(ch);
                } else {
                    return;
                }
                self.typing = true;
            }
            _ => return,
        }
        self.rebuild();
    }
    fn rebuild(&mut self) {
        let q = fold(&self.query);
        let entries = &self.data.entries;
        self.counts.clear();
        self.filtered = entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                if e.tab() != self.tab {
                    return None;
                }
                if !q.is_empty() {
                    let key = fold(&format!("{} {} {}", e.name, e.publisher, e.version));
                    if !q.split_whitespace().all(|t| key.contains(t)) {
                        return None;
                    }
                }
                *self.counts.entry(e.drive).or_default() += 1;
                self.volume.matches(e.drive).then_some(i)
            })
            .collect();
        if self.sort == Sort::Name {
            self.filtered
                .sort_by_cached_key(|&i| fold(&entries[i].name));
            if self.descending {
                self.filtered.reverse();
            }
        } else {
            self.filtered.sort_by(|&a, &b| {
                let (a, b) = (&entries[a], &entries[b]);
                let order = match self.sort {
                    Sort::Size => optional(a.bytes, b.bytes, self.descending),
                    _ => optional(a.date, b.date, self.descending),
                };
                order.then_with(|| a.name.cmp(&b.name))
            });
        }
    }
}
fn optional<T: Ord>(a: Option<T>, b: Option<T>, desc: bool) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => {
            if desc {
                b.cmp(&a)
            } else {
                a.cmp(&b)
            }
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        _ => Ordering::Equal,
    }
}

fn uninstall(app: &Entry) -> Status {
    match app.method {
        Method::Msi(_) | Method::Wizard(..) => desktop::launch(app),
        Method::Store => {
            if store::remove(&app.key) {
                Status::StillPresent
            } else {
                Status::Error
            }
        }
        Method::Settings => open_settings(),
        Method::Trace => Status::Error,
    }
}
fn open_settings() -> Status {
    if Shortcut::Apps.open() {
        Status::Settings
    } else {
        Status::Error
    }
}
fn reconcile(data: &Inventory, watch: &mut Vec<Entry>, removed: &mut Vec<Entry>) -> Option<String> {
    let mut name = None;
    watch.retain(|app| {
        if !data.reliable(app.tab())
            || data.registered.contains(&app.key.to_lowercase())
            || data.entries.iter().any(|e| e.key == app.key)
        {
            return true;
        }
        name = Some(app.name.clone());
        if !removed.iter().any(|e| e.key == app.key) {
            removed.push(app.clone());
        }
        false
    });
    removed.retain(|old| {
        !data.registered.contains(&old.key.to_lowercase())
            && !data
                .entries
                .iter()
                .any(|e| e.key == old.key || e.name.eq_ignore_ascii_case(&old.name))
    });
    name
}
/// Quita apps de la Store una a una. Solo las que siguen igual que al revisarlas.
fn remove_all(apps: Vec<Entry>, data: &mut Inventory, watch: &mut Vec<Entry>) -> (Status, String) {
    for app in &apps {
        if app.method == Method::Store && data.current(app) && store::remove(&app.key) {
            watch.push(app.clone());
        }
    }
    *data = Inventory::load();
    let (status, gone) = tally(&apps, data);
    let label = match gone {
        1 => "1 app".into(),
        n => format!("{n} apps"),
    };
    (status, label)
}
/// Cómo terminó y cuántas ya no están. Se cuenta en la lista nueva, no por lo que
/// dijo cada petición.
fn tally(apps: &[Entry], data: &Inventory) -> (Status, usize) {
    if !data.reliable(Tab::Store) {
        return (Status::Incomplete, 0);
    }
    let left = |app: &&Entry| data.entries.iter().any(|entry| entry.key == app.key);
    match apps.iter().filter(left).count() {
        0 => (Status::AllRemoved, apps.len()),
        left => (Status::SomeLeft, apps.len() - left),
    }
}
fn work(request: Request, mut watch: Vec<Entry>, mut removed: Vec<Entry>) -> Reply {
    let mut data = Inventory::load();
    let mut outcome = None;
    if let Request::Many(apps) = request {
        outcome = Some(remove_all(apps, &mut data, &mut watch));
    } else if let Request::One(app) = request {
        let status = if app.method == Method::Trace {
            traces::clean(&app, &removed, &data)
        } else if !data.current(&app) {
            Status::Changed
        } else {
            let status = uninstall(&app);
            if matches!(status, Status::StillPresent | Status::Settings) {
                if !watch.iter().any(|w| w.key == app.key) {
                    watch.push((*app).clone());
                }
                data = Inventory::load();
            }
            if !data.reliable(app.tab()) {
                Status::Incomplete
            } else {
                status
            }
        };
        outcome = Some((status, app.name));
    }
    if let Some(name) = reconcile(&data, &mut watch, &mut removed)
        && outcome.as_ref().is_none_or(|(_, n)| *n == name)
    {
        outcome = Some((Status::Removed, name));
    }
    let traces = traces::find(&removed, &data);
    data.entries.extend(traces);
    Reply {
        data,
        watch,
        removed,
        outcome,
    }
}
