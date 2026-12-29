use super::{
    epic::{from_manifest, from_registry, last_played},
    parse::iso_seconds,
    *,
};
use crate::programs::Registered;

const ACF: &str = r#""AppState"
{
	"appid"		"105600"
	"name"		"Terraria"
	"installdir"		"Terraria"
	"LastPlayed"		"1765000000"
}"#;

#[test]
fn steam_manifest_becomes_a_launch_link() {
    let g = steam_game(ACF, Path::new(r"D:\SteamLibrary\steamapps")).unwrap();
    assert_eq!(g.name, "Terraria");
    assert_eq!(g.last, 1_765_000_000);
    assert_eq!(g.launch, Launch::Url("steam://rungameid/105600".into()));
    assert!(g.owns(r"D:\SteamLibrary\steamapps\common\Terraria\Terraria.exe"));
    assert!(!g.owns(r"D:\SteamLibrary\steamapps\common\TerrariaServer\x.exe"));
}

#[test]
fn a_game_in_two_libraries_is_listed_once() {
    let copy = |library: &str, last: &str| {
        steam_game(&ACF.replace("1765000000", last), Path::new(library)).unwrap()
    };
    let old = copy(r"D:\SteamLibrary\steamapps", "1764000000");
    let used = copy(r"C:\Steam\steamapps", "1766000000");
    let mut other = old.clone();
    other.name = "Otro".into();
    other.dir = r"d:\steamlibrary\steamapps\common\otro\".into();
    other.launch = Launch::Url("steam://rungameid/1".into());
    let games = arrange(vec![old, other.clone(), used.clone()]);
    assert_eq!(games, [used, other]);
}

#[test]
fn steam_tools_and_odd_manifests_are_skipped() {
    let apps = Path::new(r"C:\Steam\steamapps");
    let tool = ACF.replace("Terraria\"\n", "Steamworks Common Redistributables\"\n");
    assert!(steam_game(&tool, apps).is_none());
    assert!(steam_game(&ACF.replace("105600", "10; calc"), apps).is_none());
    assert!(
        steam_game(
            &ACF.replace(
                "\"installdir\"\t\t\"Terraria\"",
                "\"installdir\"\t\t\"..\\\\Windows\""
            ),
            apps
        )
        .is_none()
    );
}

#[test]
fn library_paths_are_unescaped() {
    let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t}\n}";
    assert_eq!(vdf_paths(vdf), [r"D:\SteamLibrary"]);
}

#[test]
fn riot_install_file_gives_both_games() {
    let json = r#"{
    "associated_client": {
        "C:/Riot Games/League of Legends/": "C:/Riot Games/Riot Client/RiotClientServices.exe",
        "C:/Riot Games/VALORANT/live/": "C:/Riot Games/Riot Client/RiotClientServices.exe"
    },
    "rc_default": "C:/Riot Games/Riot Client/RiotClientServices.exe"
}"#;
    let games = riot_games(json);
    assert_eq!(games.len(), 2);
    assert!(games[0].owns(r"C:\Riot Games\League of Legends\Game\League of Legends.exe"));
    assert!(games[1].owns("C:/Riot Games/VALORANT/live/ShooterGame/x.exe"));
    assert!(matches!(
        &games[1].launch,
        Launch::Riot {
            product: "valorant",
            ..
        }
    ));
}

#[test]
fn epic_manifest_needs_clean_identifiers() {
    let item = r#"{
        "DisplayName": "Fortnite",
        "InstallLocation": "C:\\Program Files\\Epic Games\\Fortnite",
        "LaunchExecutable": "FortniteGame/Binaries/Win64/FortniteLauncher.exe",
        "AppName": "Fortnite",
        "CatalogNamespace": "fn",
        "CatalogItemId": "4fe75bbc5a674f4f9b356b5c90567da5"
    }"#;
    let g = from_manifest(item).unwrap();
    assert_eq!(
        g.launch,
        Launch::Url(
            "com.epicgames.launcher://apps/fn%3A4fe75bbc5a674f4f9b356b5c90567da5%3AFortnite?action=launch&silent=true"
                .into()
        )
    );
    assert!(from_manifest(&item.replace("\"fn\"", "\"fn&calc\"")).is_none());
    assert!(from_manifest(&item.replace("C:\\\\Program", "\\\\\\\\server\\\\Program")).is_none());
}

/// Fortnite tal como lo registra en Windows el lanzador actual de Epic.
fn registered(uninstall: &str) -> Registered {
    Registered {
        name: "Fortnite".into(),
        folder: r"C:\Program Files\Epic Games\Fortnite".into(),
        icon: String::new(),
        uninstall: format!(r#""C:\Epic Games\Launcher\EpicGamesLauncher.exe" "{uninstall}""#),
    }
}
const EPIC_ID: &str = "fn:4fe75bbc5a674f4f9b356b5c90567da5:Fortnite";

#[test]
fn epic_games_registered_in_windows_open_with_the_same_link() {
    let link = format!("com.epicgames.launcher://apps/{EPIC_ID}?action=uninstall");
    let g = from_registry(&registered(&link)).unwrap();
    assert_eq!(
        g.launch,
        Launch::Url(
            "com.epicgames.launcher://apps/fn%3A4fe75bbc5a674f4f9b356b5c90567da5%3AFortnite?action=launch&silent=true"
                .into()
        )
    );
    assert!(g.owns(r"C:\Program Files\Epic Games\Fortnite\FortniteGame\Binaries\Win64\x.exe"));
    // Con los dos lanzadores el juego sale una sola vez.
    assert_eq!(arrange(vec![g.clone(), g]).len(), 1);
    for bad in [
        "--uninstall",
        "com.epicgames.launcher://apps/Fortnite?action=uninstall",
        "com.epicgames.launcher://apps/fn&calc:4fe7:Fortnite?action=uninstall",
        "com.epicgames.launcher://apps/fn:4fe7:Fortnite:otro?action=uninstall",
        "https://example.com/fn:4fe7:Fortnite?action=uninstall",
    ] {
        assert!(from_registry(&registered(bad)).is_none(), "{bad}");
    }
    let mut remote = registered(&link);
    remote.folder = r"\\server\Fortnite".into();
    assert!(from_registry(&remote).is_none());
}

#[test]
fn the_last_epic_session_counts_with_any_account() {
    let link = format!("com.epicgames.launcher://apps/{EPIC_ID}?action=uninstall");
    let g = from_registry(&registered(&link)).unwrap();
    let file = format!(
        r#"{{"una":{{"{EPIC_ID}":"2024-02-29T12:00:00.000+00:00"}},
            "otra":{{"a:b:c":"2027-01-01T00:00:00Z","{EPIC_ID}":"2026-12-23T22:31:53.397509100+00:00"}}}}"#
    );
    assert_eq!(last_played(&json_strings(&file), &g), 1_798_065_113);
    assert_eq!(last_played(&json_strings("{}"), &g), 0);
}

#[test]
fn iso_dates_become_seconds() {
    assert_eq!(iso_seconds("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(iso_seconds("2000-03-01T00:00:00Z"), Some(951_868_800));
    assert_eq!(
        iso_seconds("2024-02-29T12:00:00.000+00:00"),
        Some(1_709_208_000)
    );
    for bad in [
        "",
        "ayer",
        "2026-13-01T00:00:00Z",
        "2026-12-23T24:00:00Z",
        "2026-12-23T10:00:00+02:00",
        "1969-12-31T23:59:59Z",
        "2026-12-23",
    ] {
        assert_eq!(iso_seconds(bad), None, "{bad}");
    }
}

/// Un nombre mal escrito dejaría ese juego sin logo.
#[test]
fn steam_logos_belong_to_known_games() {
    let known = crate::games::tests::names();
    for (name, id) in STEAM_LOGOS {
        assert!(known.contains(&name), "{name}");
        assert!(id.bytes().all(|b| b.is_ascii_digit()), "{name}");
    }
}

/// Juegos de este equipo: `cargo test -- --ignored games_of_this_pc --nocapture`.
#[test]
#[ignore]
fn games_of_this_pc() {
    for g in scan_all() {
        let played = recent::label(g.last, recent::now()).unwrap_or_default();
        println!(
            "{} · {} · {played} · {} · {}",
            g.name,
            g.store.label(),
            g.dir,
            g.icon
        );
    }
    for name in crate::games::tests::names() {
        println!("{name} → {}", find_logo(name).unwrap_or_default());
    }
}
