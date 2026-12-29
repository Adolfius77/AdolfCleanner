//! Busca los archivos de cada juego en las carpetas donde los guarda. Solo se
//! abren carpetas locales sin vínculos y los nombres pasan por el catálogo.
use super::{
    Game,
    catalog::{FORTNITE_DIR, LATENCY, PROFILES, Place, Profile},
};
use crate::cleanup::{fs_guard as guard, known};
use std::{
    fs,
    path::{Path, PathBuf},
};
use windows::Win32::UI::Shell::{
    FOLDERID_Documents, FOLDERID_LocalAppData, FOLDERID_RoamingAppData, FOLDERID_SavedGames,
};

/// Variantes de Unreal Engine: escritorio, tienda de Epic y Xbox.
const VARIANTS: [&str; 5] = [
    "Windows",
    "WindowsClient",
    "WindowsNoEditor",
    "EGS",
    "WinGDK",
];

pub fn scan() -> Vec<Game> {
    let mut games = vec![];
    for profile in &PROFILES {
        if profile.place == Place::Unreal {
            games.extend(
                known(&FOLDERID_LocalAppData)
                    .map(|root| unreal(profile, &root))
                    .unwrap_or_default(),
            );
        } else {
            games.extend(newest(profile, folders(profile.place)));
        }
    }
    games.sort_by_cached_key(|g| (!g.saved(), g.locked(), g.title().to_lowercase()));
    games
}

/// Juegos en los que se pueden leer NVIDIA Reflex o la sincronización vertical.
pub fn latency() -> Vec<Game> {
    LATENCY
        .iter()
        .filter_map(|profile| newest(profile, folders(profile.place)))
        .collect()
}

/// Carpetas donde puede estar el archivo de un juego del catálogo.
fn folders(place: Place) -> Vec<PathBuf> {
    let within = |id, dir: &str| known(id).map(|root| root.join(dir)).into_iter().collect();
    match place {
        Place::Unreal => vec![],
        Place::Local(dir) => within(&FOLDERID_LocalAppData, dir),
        Place::Roaming(dir) => within(&FOLDERID_RoamingAppData, dir),
        Place::Documents(dir) => within(&FOLDERID_Documents, dir),
        Place::SavedGames(dir) => within(&FOLDERID_SavedGames, dir),
        Place::Riot(game, dir) => crate::play::riot_folder(game)
            .map(|root| root.join(dir))
            .into_iter()
            .collect(),
        Place::UbisoftUser(dir) => within(&FOLDERID_Documents, dir)
            .iter()
            .flat_map(|root: &PathBuf| accounts(root, |b| b.is_ascii_hexdigit() || b == b'-'))
            .collect(),
        Place::SteamUser(account) => {
            let root = crate::play::steam_folders().0;
            root.map(|root| steam_accounts(&root, account))
                .unwrap_or_default()
        }
        Place::SteamMoved { install, account } => {
            let (root, libraries) = crate::play::steam_folders();
            let mut found: Vec<_> = libraries
                .iter()
                .map(|library| library.join(r"steamapps\common").join(install))
                .collect();
            found.extend(root.iter().flat_map(|root| steam_accounts(root, account)));
            found
        }
    }
}

/// La carpeta de cada cuenta que jugó en este equipo. Se llaman como su
/// identificador, así que `id` dice qué caracteres pueden tener.
pub(super) fn accounts(root: &Path, id: fn(u8) -> bool) -> Vec<PathBuf> {
    let users = fs::read_dir(root).into_iter().flatten();
    users
        .flatten()
        .take(64)
        .filter(|e| {
            let name = e.file_name();
            name.to_str().is_some_and(|n| n.bytes().all(id))
        })
        .map(|e| e.path())
        .collect()
}
fn steam_accounts(root: &Path, dir: &str) -> Vec<PathBuf> {
    accounts(&root.join("userdata"), |b| b.is_ascii_digit())
        .into_iter()
        .map(|user| user.join(dir))
        .collect()
}

/// Con varias cuentas o instalaciones cuenta la que se usó por última vez.
pub(super) fn newest(profile: &'static Profile, folders: Vec<PathBuf>) -> Option<Game> {
    let dir = folders
        .into_iter()
        .filter_map(|dir| {
            let time = fs::metadata(dir.join(profile.file)).ok()?.modified().ok()?;
            Some((time, dir))
        })
        .max()?
        .1;
    let _pins = guard::directories(&dir, false).ok()?;
    Some(Game::inspect(profile, &dir, profile.name, profile.file)?.0)
}

pub(super) fn unreal(profile: &'static Profile, root: &Path) -> Vec<Game> {
    let mut games = vec![];
    let Ok(_root) = guard::directories(root, false) else {
        return games;
    };
    let Ok(entries) = fs::read_dir(root) else {
        return games;
    };
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|t| t.is_dir()) || !guard::safe_name(&entry.file_name()) {
            continue;
        }
        let base = entry.path();
        let Ok(_game) = guard::open_directory(&base) else {
            continue;
        };
        let saved = base.join("Saved");
        let Ok(_saved) = guard::open_directory(&saved) else {
            continue;
        };
        let config = saved.join("Config");
        let Ok(_config) = guard::open_directory(&config) else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        // Fortnite tiene su propio perfil. Con el general solo sigue saliendo
        // lo que se cambió antes de tenerlo, para poder restaurarlo.
        let own = name.eq_ignore_ascii_case(FORTNITE_DIR);
        for variant in VARIANTS {
            let dir = config.join(variant);
            let Ok(_dir) = guard::open_directory(&dir) else {
                continue;
            };
            if let Some((game, _)) = Game::inspect(profile, &dir, &name, variant)
                && (!own || game.saved())
            {
                games.push(game);
            }
        }
    }
    games
}
