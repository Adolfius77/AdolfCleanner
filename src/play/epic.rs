//! Juegos de Epic Games. El lanzador actual registra cada juego como un
//! programa de Windows y el anterior dejaba un archivo por juego: se leen los
//! dos.
use super::{
    Installed, Launch, Store, local, normalize,
    parse::{iso_seconds, json_strings, json_value},
    program_data, read, token,
};
use crate::{
    cleanup::known,
    programs::{Registered, registered_as},
};
use std::path::Path;
use windows::Win32::UI::Shell::FOLDERID_LocalAppData;

/// Enlace del lanzador. Le sigue el identificador del juego.
const LINK: &str = "com.epicgames.launcher://apps/";

pub fn installed() -> Vec<Installed> {
    let mut games: Vec<_> = manifests()
        .iter()
        .filter_map(|text| from_manifest(text))
        .collect();
    games.extend(registered_as("EpicGames-").iter().filter_map(from_registry));
    games.retain(|game| Path::new(&game.dir).is_dir());
    let played = played();
    for game in &mut games {
        game.last = last_played(&played, game);
    }
    games
}

/// Archivos `.item` del lanzador anterior.
fn manifests() -> Vec<String> {
    program_data()
        .and_then(|root| {
            root.join(r"Epic\EpicGamesLauncher\Data\Manifests")
                .read_dir()
                .ok()
        })
        .into_iter()
        .flatten()
        .flatten()
        .take(500)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("item"))
        })
        .filter_map(|path| read(&path))
        .collect()
}

pub(super) fn from_manifest(text: &str) -> Option<Installed> {
    if text.contains("\"bIsIncompleteInstall\": true") {
        return None;
    }
    let strings = json_strings(text);
    let get = |key| json_value(&strings, key);
    let exe = get("LaunchExecutable").filter(|e| {
        !e.is_empty() && !e.contains([':', '"']) && !e.contains("..") && e.ends_with(".exe")
    })?;
    let folder = get("InstallLocation")?;
    let icon = Path::new(&folder).join(exe.replace('/', "\\"));
    let id = [
        get("CatalogNamespace")?,
        get("CatalogItemId")?,
        get("AppName")?,
    ];
    game(
        &get("DisplayName")?,
        &folder,
        &icon.to_string_lossy(),
        &id.join(":"),
    )
}

/// El identificador está en el enlace que el lanzador guarda para desinstalar.
pub(super) fn from_registry(entry: &Registered) -> Option<Installed> {
    let link = entry
        .uninstall
        .split('"')
        .find_map(|part| part.strip_prefix(LINK))?;
    let id = link.split_once('?')?.0.replace("%3A", ":");
    game(&entry.name, &entry.folder, &entry.icon, &id)
}

/// `id` forma el enlace que abre el juego: son tres partes separadas por `:` y
/// ninguna puede tener caracteres inesperados.
fn game(name: &str, folder: &str, icon: &str, id: &str) -> Option<Installed> {
    let parts: Vec<_> = id.split(':').collect();
    if name.is_empty() || !local(folder) || parts.len() != 3 || !parts.iter().all(|p| token(p)) {
        return None;
    }
    Some(Installed {
        name: name.into(),
        store: Store::Epic,
        last: 0,
        icon: icon.into(),
        dir: normalize(folder),
        launch: Launch::Url(format!(
            "{LINK}{}?action=launch&silent=true",
            parts.join("%3A")
        )),
    })
}

/// Cadenas del archivo en el que el lanzador apunta cuándo abrió cada juego:
/// dentro de cada cuenta, el identificador y su fecha.
fn played() -> Vec<String> {
    known(&FOLDERID_LocalAppData)
        .and_then(|root| read(&root.join(r"com.epicgames.eglv2\last-played.json")))
        .map_or_else(Vec::new, |text| json_strings(&text))
}

/// Última partida con cualquiera de las cuentas, o 0 si no consta.
pub(super) fn last_played(played: &[String], game: &Installed) -> u64 {
    let Launch::Url(url) = &game.launch else {
        return 0;
    };
    let id = url
        .trim_start_matches(LINK)
        .split('?')
        .next()
        .unwrap_or_default()
        .replace("%3A", ":");
    played
        .windows(2)
        .filter(|pair| pair[0] == id)
        .filter_map(|pair| iso_seconds(&pair[1]))
        .max()
        .unwrap_or(0)
}
