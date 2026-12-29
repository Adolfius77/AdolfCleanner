use super::{advice::*, scan::*, *};
use std::fs;

fn temp_root(name: &str) -> PathBuf {
    let name = format!("pulso-disk-{name}-{}", std::process::id());
    let dir = crate::cleanup::temp_dir().unwrap().join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}
fn drive() -> Drive {
    Drive {
        letter: 'T',
        label: "SSD".into(),
        total: 500 << 30,
        free: 100 << 30,
    }
}

#[test]
fn zones_protect_system_programs_and_games() {
    let root = Zone::Normal;
    assert_eq!(root.child("Windows", true), Zone::System);
    assert_eq!(root.child("Windows", false), Zone::Normal);
    assert_eq!(root.child("Program Files (x86)", true), Zone::Programs);
    assert_eq!(root.child("ProgramData", true), Zone::Programs);
    assert_eq!(Zone::Programs.child("Steam", false), Zone::Programs);
    assert_eq!(Zone::Programs.child("steamapps", false), Zone::Games);
    assert_eq!(root.child("SteamLibrary", false), Zone::Games);
    assert_eq!(Zone::Games.child("common", false), Zone::Games);
    assert_eq!(root.child("AppData", false), Zone::AppData);
    assert_eq!(Zone::System.child("steamapps", false), Zone::System);
    assert_eq!(root.child("Fotos", false), Zone::Normal);
}

#[test]
fn kinds_by_extension() {
    assert_eq!(Kind::of(Path::new("viaje.MP4")), Kind::Videos);
    assert_eq!(Kind::of(Path::new("foto.jpeg")), Kind::Images);
    assert_eq!(Kind::of(Path::new("tarea.docx")), Kind::Documents);
    assert_eq!(Kind::of(Path::new("setup.exe")), Kind::Archives);
    assert_eq!(Kind::of(Path::new("datos.bin")), Kind::Other);
    assert_eq!(KINDS.len(), 10);
}

#[test]
fn scan_sums_folders_and_finds_big_files() {
    let root = temp_root("scan");
    fs::create_dir_all(root.join(r"Fotos\2024")).unwrap();
    fs::create_dir_all(root.join(r"SteamLibrary\steamapps\common\Juego")).unwrap();
    fs::write(root.join(r"Fotos\a.jpg"), vec![1u8; 1000]).unwrap();
    fs::write(root.join(r"Fotos\2024\b.png"), vec![1u8; 3000]).unwrap();
    let big = fs::File::create(root.join("pelicula.mkv")).unwrap();
    big.set_len(BIG + 5).unwrap();
    drop(big);
    let game =
        fs::File::create(root.join(r"SteamLibrary\steamapps\common\Juego\data.pak")).unwrap();
    game.set_len(BIG * 2).unwrap();
    drop(game);

    let progress = Progress::default();
    let mut d = drive();
    d.total = 0;
    let report = scan::analyze_at(d, root.clone(), &progress);
    assert!(!report.cancelled);
    assert_eq!(report.count, 4);
    assert_eq!(report.nodes[0].size, 4000 + BIG + 5 + BIG * 2);
    let fotos = report
        .nodes
        .iter()
        .position(|n| &*n.name == "Fotos")
        .unwrap() as u32;
    assert_eq!(report.nodes[fotos as usize].size, 4000);
    assert_eq!(report.nodes[fotos as usize].own, 1000);
    // Las carpetas quedan ordenadas de mayor a menor.
    let first = report.nodes[0].children[0] as usize;
    assert_eq!(&*report.nodes[first].name, "SteamLibrary");
    assert_eq!(report.kinds[Kind::Games.index()], BIG * 2);
    assert_eq!(report.kinds[Kind::Images.index()], 4000);
    // Solo los archivos personales grandes se proponen para revisar.
    assert_eq!(report.files.len(), 1);
    assert!(report.files[0].path.ends_with("pelicula.mkv"));
    assert_eq!(progress.files.load(std::sync::atomic::Ordering::Relaxed), 4);
    // Ruta de navegación.
    let year = report.nodes[fotos as usize].children[0];
    assert_eq!(report.trail(year), vec![0, fotos, year]);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn cancel_stops_the_scan() {
    let root = temp_root("cancel");
    for i in 0..30 {
        fs::create_dir_all(root.join(format!("d{i}"))).unwrap();
    }
    let progress = Progress::default();
    progress
        .cancel
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let report = scan::analyze_at(drive(), root.clone(), &progress);
    assert!(report.cancelled);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn purge_deletes_cache_files_but_skips_protected_ones() {
    let root = temp_root("purge");
    fs::create_dir_all(root.join(r"Cache\sub\deep")).unwrap();
    fs::write(root.join(r"Cache\a.bin"), vec![0u8; 100]).unwrap();
    fs::write(root.join(r"Cache\sub\deep\b.bin"), vec![0u8; 50]).unwrap();
    let locked = root.join(r"Cache\locked.bin");
    fs::write(&locked, vec![0u8; 10]).unwrap();
    let mut perms = fs::metadata(&locked).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&locked, perms.clone()).unwrap();
    let mut out = Outcome {
        freed: 0,
        files: 0,
        skipped: 0,
    };
    purge_dir(&root.join("Cache"), Tip::AppCaches, now(), 0, &mut out);
    assert_eq!((out.freed, out.files, out.skipped), (150, 2, 1));
    assert!(locked.exists() && root.join("Cache").exists());
    assert!(!root.join(r"Cache\sub").exists());
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    fs::set_permissions(&locked, perms).unwrap();
    fs::remove_dir_all(&root).unwrap();
}

/// En los equipos de GitHub la variable TEMP llega abreviada, como en los PC con
/// un nombre de usuario largo.
#[test]
fn temporary_files_are_always_offered() {
    let temp = roots(Tip::Temp, &places().unwrap());
    assert_eq!(temp, [crate::cleanup::temp_dir().unwrap()]);
}

#[test]
fn recent_temporary_files_are_kept() {
    let t = now();
    assert!(!eligible(Tip::Temp, t - DAY_TICKS / 2, t));
    assert!(eligible(Tip::Temp, t - DAY_TICKS * 2, t));
    assert!(eligible(Tip::Shaders, t, t));
}

#[test]
fn recycle_refuses_changed_files() {
    let root = temp_root("recycle");
    let path = root.join("video.mp4");
    fs::write(&path, vec![0u8; 64]).unwrap();
    let f = BigFile {
        path: path.clone(),
        size: 999,
        modified: 0,
        kind: Kind::Videos,
    };
    let (gone, bytes, skipped) = recycle(&[f]);
    assert!(gone.is_empty() && bytes == 0 && skipped == 1 && path.exists());
    fs::remove_dir_all(&root).unwrap();
}

/// Informe ficticio para dibujar la pestaña sin recorrer un disco real.
pub fn sample() -> Report {
    let node = |name: &str, parent: u32, size: u64, zone: Zone, children: Vec<u32>| Node {
        name: name.into(),
        parent,
        size,
        own: 0,
        files: 3,
        children,
        zone,
        denied: false,
    };
    let gb = 1u64 << 30;
    let t = now();
    let nodes = vec![
        node(r"T:\", u32::MAX, 380 * gb, Zone::Normal, vec![1, 2, 3, 4]),
        node("Users", 0, 190 * gb, Zone::Normal, vec![5]),
        node("SteamLibrary", 0, 120 * gb, Zone::Games, vec![]),
        node("Windows", 0, 40 * gb, Zone::System, vec![]),
        node("Program Files", 0, 30 * gb, Zone::Programs, vec![]),
        node("Ana", 1, 190 * gb, Zone::Normal, vec![]),
    ];
    let files = (0..12)
        .map(|i| BigFile {
            path: PathBuf::from(format!(r"T:\Users\Ana\Videos\grabación de partida {i}.mp4")),
            size: (12 - i) * gb / 3,
            modified: t - DAY_TICKS * (40 + 20 * i),
            kind: Kind::Videos,
        })
        .collect();
    let mut report = Report {
        drive: drive(),
        nodes,
        kinds: [
            120 * gb,
            90 * gb,
            30 * gb,
            10 * gb,
            8 * gb,
            12 * gb,
            30 * gb,
            25 * gb,
            40 * gb,
            15 * gb,
        ],
        files,
        scanned: 380 * gb,
        count: 512_334,
        denied: 12,
        paging: 16 * gb,
        seconds: 6.2,
        cancelled: false,
        groups: vec![],
    };
    let safe = vec![
        Group {
            tip: Tip::Temp,
            bytes: 3 * gb,
            files: 4210,
        },
        Group {
            tip: Tip::Shaders,
            bytes: gb,
            files: 300,
        },
        Group {
            tip: Tip::RecycleBin,
            bytes: 2 * gb,
            files: 15,
        },
    ];
    report.groups = compose(&report, safe);
    report
}

#[test]
fn sample_report_groups_are_ordered_by_safety() {
    let r = sample();
    let order: Vec<Safety> = r.groups.iter().map(|g| g.tip.safety()).collect();
    let mut sorted = order.clone();
    sorted.sort_by_key(|s| match s {
        Safety::Safe => 0,
        Safety::Review => 1,
        Safety::Keep => 2,
    });
    assert_eq!(order, sorted);
    assert_eq!(r.groups[0].tip, Tip::Temp);
    assert!(r.groups.iter().any(|g| g.tip == Tip::Unused));
    assert!(
        r.groups
            .iter()
            .any(|g| g.tip == Tip::Games && g.bytes == 120 << 30)
    );
    assert_eq!(r.path(5), PathBuf::from(r"T:\Users\Ana"));
    assert_eq!(r.find(Path::new(r"T:\Users\Ana")), Some(5));
}

/// Analiza la unidad de Windows sin tocar nada. `cargo test -- --ignored`.
#[test]
#[ignore]
fn live_system_drive() {
    let letter = crate::monitor::windows_dir()
        .and_then(|w| w.to_str()?.chars().next())
        .unwrap_or('C')
        .to_ascii_uppercase();
    let drive = drives().into_iter().find(|d| d.letter == letter).unwrap();
    let progress = Progress::default();
    let mut report = scan::analyze(drive, &progress);
    report.groups = groups(&report);
    println!(
        "{}: {} archivos · {} leídos de {} usados · {} sin acceso · {:.1} s · {} carpetas",
        letter,
        report.count,
        crate::monitor::size(report.scanned),
        crate::monitor::size(report.drive.used()),
        report.denied,
        report.seconds,
        report.nodes.len()
    );
    for (i, k) in KINDS.iter().enumerate() {
        println!(
            "  {:<14} {}",
            k.title(),
            crate::monitor::size(report.kinds[i])
        );
    }
    for g in &report.groups {
        println!(
            "  [{:?}] {} · {}",
            g.tip.safety(),
            g.tip.title(),
            crate::monitor::size(g.bytes)
        );
    }
    assert!(report.count > 1000 && !report.cancelled);
}

#[test]
fn search_pattern_supports_long_paths() {
    assert_eq!(pattern(Path::new(r"C:\")).to_string(), r"\\?\C:\*");
    assert_eq!(
        pattern(Path::new(r"D:\Juegos")).to_string(),
        r"\\?\D:\Juegos\*"
    );
    assert_eq!(pattern(Path::new(r"\\?\C:\x")).to_string(), r"\\?\C:\x\*");
    // Carpeta con una ruta más larga que el límite clásico de 260 caracteres.
    let root = temp_root("long");
    let mut deep = root.clone();
    while deep.as_os_str().len() < 300 {
        deep.push("carpeta-con-nombre-largo");
    }
    let wide = |p: &Path| format!(r"\\?\{}", p.display());
    fs::create_dir_all(wide(&deep)).unwrap();
    fs::write(format!(r"{}\video.mp4", wide(&deep)), vec![0u8; 10]).unwrap();
    let report = scan::analyze_at(drive(), root.clone(), &Progress::default());
    assert_eq!((report.count, report.nodes[0].size), (1, 10));
    fs::remove_dir_all(wide(&root)).unwrap();
}
