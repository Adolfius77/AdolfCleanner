use super::*;
use std::time::Instant;

fn entry(name: &str, method: Method, bytes: Option<u64>) -> Entry {
    Entry {
        key: format!(r"HKLM · 64\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{name}"),
        name: name.into(),
        version: "2.4.1".into(),
        publisher: "Ártico Software".into(),
        bytes,
        date: Some(20261108),
        drive: Some('C'),
        method,
        icon: String::new(),
        folder: Some(PathBuf::from(r"C:\Program Files").join(name)),
        cache: vec![],
    }
}
pub(crate) fn fixture() -> Programs {
    let mb = 1024 * 1024;
    let mut p = Programs::default();
    let mut entries = vec![
        entry(
            "Aurora Studio",
            Method::Msi("{01234567-89AB-CDEF-1234-56789ABCDEF0}".into()),
            Some(321 * mb),
        ),
        entry("Bruma Notes", Method::Settings, None),
        entry(
            "Cobalto",
            Method::Wizard(r"C:\Program Files\Cobalto\unins000.exe".into(), None),
            Some(94 * mb),
        ),
        entry("Duna Player", Method::Settings, Some(170 * mb)),
        entry("Estela", Method::Settings, Some(58 * mb)),
        entry("Faro 3D", Method::Settings, Some(1840 * mb)),
        entry("Lúmina", Method::Settings, Some(2048 * mb)),
        entry("Mapa", Method::Settings, Some(720 * mb)),
        entry("Norte", Method::Settings, Some(87 * mb)),
        entry("Orbe", Method::Store, None),
        entry("Prisma", Method::Trace, Some(2 * mb)),
    ];
    for (i, e) in entries.iter_mut().enumerate() {
        e.date = Some(20261123 - i as u32);
        e.publisher = ["Ártico Software", "Nube Labs", "Órbita", "Sonora Digital"][i % 4].into();
    }
    entries[1].date = None;
    entries[1].drive = None;
    entries[1].folder = None;
    for i in [3, 5, 6, 7, 9] {
        entries[i].drive = Some('D');
        entries[i].folder = Some(PathBuf::from(r"D:\Program Files").join(&entries[i].name));
    }
    entries[9].key = "Orbe_2.4.1.0_x64__abc123".into();
    entries[10].folder = Some(PathBuf::from(r"C:\Users\Ejemplo\AppData\Local\Prisma"));
    entries[10].publisher = entries[10].folder.as_ref().unwrap().display().to_string();
    p.data = Inventory {
        entries,
        drives: vec!['C', 'D'],
        registered: Default::default(),
        desktop_ok: true,
        store_ok: true,
    };
    p.loaded = true;
    p.rebuild();
    p
}

/// App de la Store con el nombre de paquete que le pondría Windows.
pub(crate) fn store_app(package: &str, name: &str) -> Entry {
    let mut app = entry(name, Method::Store, None);
    app.key = format!("{package}_1.0.0.0_x64__8wekyb3d8bbwe");
    app.publisher = "Microsoft Corporation".into();
    app
}
/// Las apps de Windows de un equipo recién instalado.
pub(crate) fn preinstalled() -> Programs {
    let mut p = fixture();
    let apps = [
        ("Microsoft.BingNews", "Noticias"),
        ("Microsoft.WindowsFeedbackHub", "Centro de opiniones"),
        ("Microsoft.WindowsMaps", "Mapas de Windows"),
        ("Microsoft.Windows.DevHome", "Dev Home"),
        ("Microsoft.XboxApp", "Compañero de la consola Xbox"),
        ("Microsoft.SkypeApp", "Skype"),
        ("7EE7776C.LinkedInforWindows", "LinkedIn"),
        ("Clipchamp.Clipchamp", "Microsoft Clipchamp"),
        (
            "Microsoft.MicrosoftSolitaireCollection",
            "Solitaire & Casual Games",
        ),
        ("Microsoft.PowerAutomateDesktop", "Power Automate"),
        ("Microsoft.Todos", "Microsoft To Do"),
        ("microsoft.windowscommunicationsapps", "Correo y Calendario"),
        ("Microsoft.YourPhone", "Enlace Móvil"),
        ("Microsoft.ZuneVideo", "Películas y TV"),
        ("MicrosoftCorporationII.QuickAssist", "Asistencia rápida"),
        ("Microsoft.MSPaint", "Paint 3D"),
        ("Microsoft.Microsoft3DViewer", "Visor 3D"),
        ("Microsoft.XboxGamingOverlay", "Game Bar"),
    ];
    let apps = apps.map(|(package, name)| store_app(package, name));
    p.data.entries.extend(apps);
    p.rebuild();
    p
}

pub(crate) fn many_drives() -> Programs {
    let mut p = fixture();
    p.data.drives = ('A'..='Z').collect();
    p
}

#[test]
fn drive_filter_keeps_search_sort_and_export_consistent() {
    let mut p = fixture();
    assert_eq!(p.matches_in(Volume::All), 9);
    assert_eq!(p.matches_in(Volume::Unknown), 1);
    p.filter(Action::Volume(Volume::Drive('D')));
    assert_eq!(p.filtered, vec![3, 5, 6, 7]);
    assert_eq!(p.totals(), (4, (170 + 1840 + 2048 + 720) * 1024u64 * 1024));
    assert!(p.visible(0).is_none());
    p.filter(Action::Sort(Sort::Size));
    assert_eq!(p.filtered, vec![6, 5, 7, 3]);
    let report = p.html();
    assert_eq!(report.matches("<td>D:</td>").count(), 4);
    assert!(!report.contains("Aurora Studio") && !report.contains("<td>C:</td>"));
    for ch in "orbita".chars() {
        p.filter(Action::Type(ch));
    }
    assert_eq!(p.filtered, vec![6]);
    assert_eq!(p.matches_in(Volume::Drive('C')), 1);
    p.filter(Action::Volume(Volume::Drive('C')));
    assert_eq!(p.filtered, vec![2]);
    p.filter(Action::Volume(Volume::Unknown));
    assert!(!p.can_export());
    p.filter(Action::Clear);
    assert_eq!(p.filtered, vec![1]);
    p.filter(Action::Volume(Volume::All));
    assert_eq!(p.filtered.len(), 9);
}

/// El resultado sale de la lista nueva, no de lo que contestó Windows.
#[test]
fn removed_apps_are_counted_in_the_new_list() {
    let apps = ["A.Uno", "A.Dos", "A.Tres"].map(|package| store_app(package, package));
    let after = |left: &[Entry], store_ok| Inventory {
        entries: left.to_vec(),
        store_ok,
        ..Default::default()
    };
    assert_eq!(tally(&apps, &after(&[], true)), (Status::AllRemoved, 3));
    assert_eq!(
        tally(&apps, &after(&apps[1..], true)),
        (Status::SomeLeft, 1)
    );
    assert_eq!(tally(&apps, &after(&[], false)), (Status::Incomplete, 0));
}

#[test]
fn volume_survives_tabs_and_refresh_until_drive_is_missing() {
    let mut p = fixture();
    p.filter(Action::Volume(Volume::Drive('D')));
    p.filter(Action::Tab(Tab::Store));
    assert_eq!(p.filtered, vec![9]);
    p.filter(Action::Tab(Tab::Traces));
    assert!(p.filtered.is_empty());
    p.filter(Action::Tab(Tab::Desktop));
    p.update_inventory(fixture().data);
    assert_eq!(p.volume, Volume::Drive('D'));
    p.filter(Action::Volume(Volume::Drive('Z')));
    assert_eq!(p.volume, Volume::Drive('D'));
    let mut next = fixture().data;
    next.drives.retain(|&d| d != 'D');
    next.entries.retain(|e| e.drive != Some('D'));
    p.update_inventory(next);
    assert_eq!(p.filtered.len(), 5);
    assert_eq!(p.volume, Volume::All);
    assert!(p.note.is_some());
}

#[test]
fn local_absolute_paths_only() {
    for (path, expected) in [
        (r"d:\Juegos\Azul", Some('D')),
        (r"C:\", Some('C')),
        (r"c:relative", None),
        (r"\\host\apps\foo", None),
        ("unknown", None),
    ] {
        assert_eq!(drive_letter(Path::new(path)), expected);
    }
}

#[test]
fn searches_accents_publishers_and_versions() {
    let mut p = fixture();
    for c in "lumina orbita 2.4".chars() {
        p.filter(Action::Type(c));
    }
    assert_eq!(p.filtered, vec![6]);
    assert_eq!(p.totals(), (1, 2u64 << 30));
    p.filter(Action::Tab(Tab::Store));
    assert_eq!(p.filtered, vec![9]);
    assert_eq!(p.visible(0), None);
}
#[test]
fn sorting_keeps_unknown_fields_at_the_end() {
    let mut p = fixture();
    p.filter(Action::Sort(Sort::Size));
    assert_eq!(p.filtered[0], 6);
    assert_eq!(p.filtered.last(), Some(&1));
    p.filter(Action::Sort(Sort::Size));
    assert_eq!(p.filtered.last(), Some(&1));
    p.filter(Action::Sort(Sort::Date));
    assert_eq!(p.filtered[0], 0);
    assert_eq!(p.filtered.last(), Some(&1));
}
#[test]
fn invalid_or_incomplete_data_does_not_permit_removal() {
    let mut p = fixture();
    let original = p.data.entries[0].clone();
    assert!(p.data.current(&original));
    p.data.entries[0].version = "other".into();
    assert!(!p.data.current(&original));
    p.watch.push(original);
    assert!(reconcile(&p.data, &mut p.watch, &mut p.removed).is_none());
    p.data.entries.remove(0);
    p.data.desktop_ok = false;
    assert!(reconcile(&p.data, &mut p.watch, &mut p.removed).is_none());
    assert_eq!(p.watch.len(), 1);
    p.data.desktop_ok = true;
    p.data.registered.insert(p.watch[0].key.to_lowercase());
    assert!(reconcile(&p.data, &mut p.watch, &mut p.removed).is_none());
    p.data.registered.clear();
    assert!(reconcile(&p.data, &mut p.watch, &mut p.removed).is_some());
    assert_eq!(p.removed.len(), 1);
    p.data.entries.push(p.removed[0].clone());
    reconcile(&p.data, &mut p.watch, &mut p.removed);
    assert!(p.removed.is_empty());
}
#[test]
fn desktop_commands_are_not_a_shell() {
    let guid = "{01234567-89AB-CDEF-0123-456789ABCDEF}";
    assert!(desktop::guid(guid));
    assert!(!desktop::guid(&format!("{guid} /quiet")));
    assert!(!desktop::guid("{01234567-89AB-CDEF-0123-456789ABCDEG}"));
    let roots = [PathBuf::from(r"C:\Program Files")];
    assert!(desktop::wizard(r#""C:\Program Files\Example\unins000.exe""#, &roots).is_some());
    for s in [
        r"C:\Program Files\App\uninstall.exe /silent",
        r"C:\Program Files\App\..\uninstall.exe",
        r"C:\Program Files\App\cmd.exe",
        r"C:\Program Files\App\run.bat",
        r"C:\Other\unins000.exe",
        r"\\server\share\uninstall.exe",
        r"C:\Program Files\uninstall.exe",
        r#"cmd /c "C:\Program Files\Example\unins000.exe""#,
    ] {
        assert!(desktop::wizard(s, &roots).is_none(), "{s}");
    }
    assert_eq!(desktop::date("20240229"), Some(20240229));
    assert_eq!(desktop::date("20260229"), None);
    assert_eq!(desktop::date("20260032"), None);
}
#[test]
fn trace_preview_limits_types_and_rejects_changed_cache() {
    let dir = crate::cleanup::temp_dir()
        .unwrap()
        .join(format!("adolf-cache-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let temp = dir.join("preview.tmp");
    let doc = dir.join("keep.pdf");
    std::fs::write(&temp, b"test").unwrap();
    std::fs::write(&doc, b"test").unwrap();
    let before = traces::inspect(&dir);
    assert_eq!(before.len(), 1);
    std::fs::write(&temp, b"modified").unwrap();
    assert_ne!(before, traces::inspect(&dir));
    std::fs::remove_file(temp).unwrap();
    std::fs::remove_file(doc).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
#[test]
fn export_only_includes_filtered_text_and_never_overwrites() {
    let mut p = fixture();
    p.data.entries[0].name = "A <script> &".into();
    p.filtered = vec![0];
    let report = p.html();
    assert!(report.contains("&lt;script&gt; &amp;"));
    assert!(
        !report.contains("<script>")
            && !report.contains("Cobalto")
            && !report.contains("Uninstall")
    );
    let dir = crate::cleanup::temp_dir()
        .unwrap()
        .join(format!("adolf-report-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let first = p.save_in(&dir).unwrap();
    let second = p.save_in(&dir).unwrap();
    assert_ne!(first, second);
    std::fs::remove_file(first).unwrap();
    std::fs::remove_file(second).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
#[test]
fn read_only_inventory() {
    let start = Instant::now();
    let data = Inventory::load();
    for &d in &data.drives {
        let n = data.entries.iter().filter(|e| e.drive == Some(d)).count();
        println!("Disco {d}: {n} entradas");
    }
    println!(
        "Sin ubicación: {}",
        data.entries.iter().filter(|e| e.drive.is_none()).count()
    );
    let desktop = data
        .entries
        .iter()
        .filter(|e| e.tab() == Tab::Desktop)
        .count();
    let direct = data
        .entries
        .iter()
        .filter(|e| matches!(e.method, Method::Msi(_) | Method::Wizard(..)))
        .count();
    println!(
        "Inventario en {:?}. Escritorio {desktop} ({}), candidatos directos {direct}, Store {} ({})",
        start.elapsed(),
        data.desktop_ok,
        data.entries.len() - desktop,
        data.store_ok
    );
    assert!(
        data.entries
            .iter()
            .all(|e| !e.name.is_empty() && !e.key.is_empty())
    );
}
