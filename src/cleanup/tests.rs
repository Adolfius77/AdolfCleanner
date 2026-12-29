use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
static NUMBER: AtomicUsize = AtomicUsize::new(0);

struct Fixture(PathBuf, Scope);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "pulso-qa-{}-{}",
            std::process::id(),
            NUMBER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        let source = path.join("test");
        let vault = path.join("vault");
        fs::create_dir(&source).unwrap();
        Self(
            path,
            Scope {
                source,
                vault,
                category: Category::Temporary,
            },
        )
    }
    fn file(&self, name: &str) {
        let path = self.1.source.join(name);
        fs::write(&path, b"123").unwrap();
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(8 * DAY))
            .unwrap();
    }
    fn scan(&self, saved: bool) -> Vec<Item> {
        let mut r = Report::default();
        r.visit(&self.1, saved, Path::new(""), 0, SystemTime::now());
        r.items
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub(crate) fn sample_report() -> Report {
    let f = Fixture::new();
    for i in 1..=15 {
        f.file(&format!("sesion-{i:02}.tmp"));
    }
    let mut files = f.scan(false);
    files.sort_by_key(Item::name);
    files[0].scope.category = Category::Download;
    files[0].relative = "Instalador anterior.msi".into();
    files[0].days = 56;
    files[0].stamp.size = 184 * 1024 * 1024;
    files[1].scope.category = Category::Dump;
    files[1].relative = "Informe de cierre.dmp".into();
    files[1].days = 19;
    files[1].stamp.size = 21 * 1024 * 1024;
    for (i, item) in files.iter_mut().enumerate().skip(2) {
        item.days = 32 - i as u64;
        item.stamp.size = 1024 * 1024 * (16 - i as u64);
    }
    Report {
        examined: 1200,
        items: files,
        ..Default::default()
    }
}
#[test]
fn select_every_page_including_downloads_and_toggle_back() {
    use crate::state::{Command, Dialog, Page, State};
    let mut state = State::new();
    state.handle(Command::Go(Page::Cleanup));
    state.disks = false;
    state.rows = 3;
    state.report = Some(sample_report());
    state.offset = 6;
    state.handle(Command::SelectAll);
    assert!(state.all_selected());
    assert_eq!(state.selected.len(), 15);
    assert_eq!(state.downloads_selected(), 1);
    state.handle(Command::Ask(Action::Remove));
    assert!(matches!(state.dialog, Some(Dialog::Batch(Action::Remove))));
    state.handle(Command::Cancel);
    assert!(!state.busy());
    state.handle(Command::SelectAll);
    assert!(state.selected.is_empty());
    state.handle(Command::Temporaries);
    assert_eq!(state.selected.len(), 13);
    assert_eq!(state.downloads_selected(), 0);
}
#[test]
fn batch_skips_changed_items_even_in_the_same_folder() {
    let f = Fixture::new();
    for i in 0..12 {
        f.file(&format!("test-{i}.tmp"));
    }
    let items = f.scan(false);
    fs::write(items[5].path(), b"Modificado").unwrap();
    let outcome = apply(&items, Action::Remove);
    assert_eq!(
        (outcome.success, outcome.failed, outcome.bytes),
        (11, 1, 33)
    );
    assert_eq!(fs::read(items[5].path()).unwrap(), b"Modificado");
}
#[test]
fn parallel_scan_has_no_duplicates() {
    let f = Fixture::new();
    for i in 0..8 {
        fs::create_dir(f.1.source.join(i.to_string())).unwrap();
        for j in 0..11 {
            f.file(&format!("{i}/{j}.tmp"));
        }
    }
    let items = f.scan(false);
    assert_eq!(items.len(), 88);
    assert_eq!(
        items
            .iter()
            .map(Item::path)
            .collect::<std::collections::HashSet<_>>()
            .len(),
        88
    );
    assert_eq!(apply(&items, Action::Save).success, 88);
    let saved = f.scan(true);
    assert_eq!(saved.len(), 88);
    assert_eq!(apply(&saved, Action::Restore).success, 88);
}
#[test]
fn only_allowed_types_and_ages() {
    let f = Fixture::new();
    f.file("viejo.tmp");
    f.file("personal.docx");
    fs::write(f.1.source.join("nuevo.tmp"), b"nuevo").unwrap();
    let items = f.scan(false);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name(), "viejo.tmp");
    assert!(!Category::Download.matches(Path::new("pequeno.exe"), 1024));
    assert!(!Category::Download.matches(Path::new("grabacion.mp4"), 500_000_000));
}
#[test]
fn save_restore_and_remove() {
    let f = Fixture::new();
    fs::create_dir(f.1.source.join("folder")).unwrap();
    f.file("folder/a.log");
    let files = f.scan(false);
    assert_eq!(apply(&files, Action::Save).success, 1);
    assert!(!files[0].path().exists());
    let saved = f.scan(true);
    assert_eq!(apply(&saved, Action::Restore).success, 1);
    assert_eq!(fs::read(files[0].path()).unwrap(), b"123");
    let result = apply(&f.scan(false), Action::Remove);
    assert_eq!((result.bytes, result.success), (3, 1));
    assert!(!files[0].path().exists());
}
#[test]
fn reject_changes_after_scan() {
    let f = Fixture::new();
    f.file("a.tmp");
    let files = f.scan(false);
    fs::write(files[0].path(), b"nuevo contenido").unwrap();
    assert_eq!(apply(&files, Action::Remove).failed, 1);
    assert!(files[0].path().exists());
}
#[test]
fn no_overwrite_during_restore() {
    let f = Fixture::new();
    f.file("a.tmp");
    assert_eq!(apply(&f.scan(false), Action::Save).success, 1);
    f.file("a.tmp");
    assert_eq!(apply(&f.scan(true), Action::Restore).failed, 1);
    assert_eq!(f.scan(true).len(), 1);
}
#[test]
fn skip_hard_links_and_busy_files() {
    let f = Fixture::new();
    f.file("a.tmp");
    fs::hard_link(f.1.source.join("a.tmp"), f.1.source.join("b.tmp")).unwrap();
    assert!(f.scan(false).is_empty());
    f.file("c.log");
    let items = f.scan(false);
    let _open = fs::File::open(items[0].path()).unwrap();
    assert_eq!(apply(&items, Action::Remove).failed, 1);
}
#[test]
fn reject_linked_directory() {
    let f = Fixture::new();
    let outside = f.0.join("outside");
    fs::create_dir(&outside).unwrap();
    if std::os::windows::fs::symlink_dir(&outside, f.1.source.join("link")).is_err() {
        return;
    }
    f.file("link/a.tmp");
    assert!(f.scan(false).is_empty());
    assert!(directories(&f.1.source.join("link"), false).is_err());
}
#[test]
fn reject_ambiguous_names() {
    for bad in ["..", "stream:alt", "name.tmp ", "abc\u{202e}exe.tmp"] {
        assert!(!safe_name(bad.as_ref()));
    }
}

#[test]
fn cancellation_keeps_selection_and_files() {
    use crate::state::{Command, Dialog, State};
    let f = Fixture::new();
    f.file("test.tmp");
    let mut s = State::new();
    s.disks = false;
    s.report = Some(Report {
        items: f.scan(false),
        ..Default::default()
    });
    assert!(s.selected.is_empty());
    s.handle(Command::SelectAll);
    assert_eq!(s.sum(), 3);
    s.handle(Command::Ask(Action::Remove));
    assert!(matches!(s.dialog, Some(Dialog::Batch(Action::Remove))));
    s.handle(Command::Toggle(0));
    assert_eq!(s.sum(), 3);
    s.handle(Command::Cancel);
    s.handle(Command::Confirm);
    assert!(!s.busy());
    assert_eq!(fs::read(f.1.source.join("test.tmp")).unwrap(), b"123");
}

#[test]
fn temporary_filter_excludes_downloads() {
    use crate::state::{Command, State};
    let f = Fixture::new();
    f.file("test.tmp");
    let mut files = f.scan(false);
    let mut personal = files[0].clone();
    personal.scope.category = Category::Download;
    files.push(personal);
    let mut s = State::new();
    s.rows = 2;
    s.report = Some(Report {
        items: files,
        ..Default::default()
    });
    s.handle(Command::Temporaries);
    assert_eq!(s.selected.len(), 1);
    assert_eq!(s.chosen().next().unwrap().category(), Category::Temporary);
}

#[test]
#[ignore = "Solo lectura. Examina metadatos de las carpetas del usuario local."]
fn measure_real_inventory() {
    let now = std::time::Instant::now();
    let report = scan(false);
    println!(
        "Entradas {} · candidatos {} · bytes {} · tiempo {:?}",
        report.examined,
        report.items.len(),
        report.items.iter().map(Item::bytes).sum::<u64>(),
        now.elapsed()
    );
    for category in [Category::Temporary, Category::Dump, Category::Download] {
        let total = report
            .items
            .iter()
            .filter(|i| i.category() == category)
            .map(Item::bytes)
            .sum::<u64>();
        println!("{} · {} bytes", category.title(), total);
    }
}
