use super::*;
#[derive(Default)]
struct Fake {
    id: u64,
    stamp: Option<Stamp>,
    saved: Option<Backup>,
    fail_backup: bool,
    writes: usize,
}
impl Store for Fake {
    fn identity(&self, _: App) -> Result<u64> {
        Ok(self.id)
    }
    fn flag(&self, _: App) -> Result<Option<Stamp>> {
        Ok(self.stamp)
    }
    fn saved(&self, _: App) -> Result<Option<Backup>> {
        Ok(self.saved)
    }
    fn backup(&mut self, _: App, value: Option<Backup>) -> Result<()> {
        if self.fail_backup {
            return Err(Failure::Backup);
        }
        self.saved = value;
        Ok(())
    }
    fn update(&mut self, _: App, value: Option<Stamp>) -> Result<()> {
        self.writes += 1;
        self.stamp = value;
        Ok(())
    }
}
/// Varias apps que se abren solas, en cada estado posible.
pub(crate) fn sample() -> Vec<Entry> {
    use Status::*;
    let entry = |(title, status)| {
        let app = APPS.iter().find(|app| app.title == title).unwrap();
        let entry = Entry::inspect(&Fake::default(), *app).unwrap();
        Entry { status, ..entry }
    };
    [
        ("Battle.net", Automatic),
        ("Spotify", Automatic),
        ("Steam", Automatic),
        ("Epic Games", Managed),
        ("Overwolf", Manual),
        ("Wallpaper Engine", Manual),
    ]
    .map(entry)
    .into()
}
#[test]
fn restore_exact_initial_state() {
    for before in [None, Some(ENABLED)] {
        let mut s = Fake {
            stamp: before,
            ..Default::default()
        };
        let row = Entry::inspect(&s, APPS[0]).unwrap();
        assert_eq!(row.status, Status::Automatic);
        row.change(&mut s, 55).unwrap();
        assert_eq!(s.stamp.unwrap()[0], 3);
        let restored = Entry::inspect(&s, APPS[0]).unwrap();
        assert_eq!(restored.status, Status::Managed);
        restored.change(&mut s, 57).unwrap();
        assert_eq!(s.stamp, before);
        assert_eq!(s.saved, None);
        assert_eq!(s.writes, 2);
    }
}
#[test]
fn guard_external_change() {
    let mut s = Fake::default();
    let row = Entry::inspect(&s, APPS[0]).unwrap();
    s.id = 1;
    assert_eq!(row.change(&mut s, 9), Err(Failure::Changed));
    assert_eq!(s.writes, 0);
    let row = Entry::inspect(&s, APPS[0]).unwrap();
    row.change(&mut s, 22).unwrap();
    let undo = Entry::inspect(&s, APPS[0]).unwrap();
    s.stamp.as_mut().unwrap()[9] = 15;
    assert_eq!(undo.change(&mut s, 10), Err(Failure::Changed));
    assert_eq!(Entry::inspect(&s, APPS[0]).unwrap().status, Status::Manual);
}
#[test]
fn no_writes_without_a_verified_backup() {
    let mut s = Fake {
        fail_backup: true,
        ..Default::default()
    };
    assert_eq!(
        Entry::inspect(&s, APPS[0]).unwrap().change(&mut s, 111),
        Err(Failure::Backup)
    );
    assert_eq!(s.writes, 0);
}
#[test]
fn unknown_values_are_never_actionable() {
    let mut s = Fake {
        stamp: Some([9; 12]),
        ..Default::default()
    };
    assert!(Entry::inspect(&s, APPS[0]).is_err());
    let mut stamp = ENABLED;
    stamp[0] = 3;
    s.stamp = Some(stamp);
    let row = Entry::inspect(&s, APPS[0]).unwrap();
    assert_eq!(row.status, Status::Manual);
    assert!(row.change(&mut s, 4).is_err());
    assert_eq!(s.writes, 0);
}
#[test]
fn accept_only_known_application_names() {
    let app = APPS[0];
    assert!(fingerprint(app, r#""C:\Apps\Wallpaper Engine\wallpaper64.exe" -x"#).is_some());
    assert!(fingerprint(app, r#""C:\Apps\other.exe" -x"#).is_none());
    assert!(fingerprint(app, r#"wallpaper32.exe"#).is_none());
    assert!(fingerprint(app, r#""C:\apps\wallpaper32.exe.bak""#).is_none());
}
#[test]
fn read_inventory_without_writing() {
    let rows = list();
    println!(
        "Compatibles {} · Automáticas {}",
        rows.len(),
        rows.iter()
            .filter(|r| r.status == Status::Automatic)
            .count()
    );
    assert!(rows.len() <= APPS.len());
}
