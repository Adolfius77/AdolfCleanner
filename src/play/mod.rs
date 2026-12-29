//! Biblioteca para «Jugar»: lee los juegos instalados en Steam, Epic Games y
//! Riot Games a partir de los archivos de cada lanzador y los abre con el
//! lanzador oficial. Los archivos se tratan como datos: solo se usan
//! identificadores y rutas que pasan una validación estricta.
mod epic;
mod parse;
pub mod recent;

use crate::cleanup::known;
use parse::{json_strings, json_value, vdf_paths, vdf_value};
use std::path::{Path, PathBuf};
use windows::{
    Win32::UI::{
        Shell::{FOLDERID_LocalAppData, FOLDERID_ProgramFilesX86, ShellExecuteW},
        WindowsAndMessaging::SW_SHOWNORMAL,
    },
    core::{HSTRING, w},
};

/// Archivos de los lanzadores más grandes que esto no son normales.
const MAX_FILE: u64 = 1 << 20;
/// Programas de Steam que no son juegos.
const STEAM_TOOLS: [&str; 7] = [
    "redistributable",
    "steamworks",
    "steamvr",
    "proton",
    "wallpaper engine",
    "dedicated server",
    "soundtrack",
];
/// Número en Steam de los juegos con ajustes conocidos, para usar el logo que
/// Steam guarda aunque el juego no salga en la Biblioteca.
const STEAM_LOGOS: [(&str, &str); 15] = [
    ("Clair Obscur: Expedition 33", "1903340"),
    ("Dead by Daylight", "381210"),
    ("GTA V", "271590"),
    ("GTA V Enhanced", "3240220"),
    ("Marvel Rivals", "2767030"),
    ("Palworld", "1623730"),
    ("PUBG: BATTLEGROUNDS", "578080"),
    ("S.T.A.L.K.E.R. 2", "1643320"),
    ("THE FINALS", "2073850"),
    ("Apex Legends", "1172470"),
    ("Counter-Strike 2", "730"),
    ("Deadlock", "1422450"),
    ("Dota 2", "570"),
    ("Rainbow Six Siege", "359550"),
    ("Rocket League", "252950"),
];
/// Juegos de Riot: identificador del cliente, nombre, carpeta de instalación
/// y ejecutable con su logo.
const RIOT: [(&str, &str, &str, &str); 2] = [
    (
        "league_of_legends",
        "League of Legends",
        "league of legends",
        "LeagueClient.exe",
    ),
    ("valorant", "VALORANT", "valorant", "VALORANT.exe"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Store {
    Steam,
    Epic,
    Riot,
}
impl Store {
    pub fn label(self) -> &'static str {
        match self {
            Self::Steam => "Steam",
            Self::Epic => "Epic Games",
            Self::Riot => "Riot Games",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Launch {
    /// Enlace del lanzador, como `steam://rungameid/105600`.
    Url(String),
    /// Cliente de Riot con el producto que debe abrir.
    Riot {
        client: PathBuf,
        product: &'static str,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub name: String,
    pub store: Store,
    /// Última partida en segundos desde 1970, o 0 si no consta.
    pub last: u64,
    /// Archivo con el logo del juego (icono de Steam o ejecutable), si se halló.
    pub icon: String,
    /// Carpeta de instalación en minúsculas y con `\` final, para comparar rutas.
    dir: String,
    launch: Launch,
}

impl Installed {
    /// El proceso pertenece a la carpeta de este juego.
    pub fn owns(&self, path: &str) -> bool {
        normalize(path).starts_with(&self.dir)
    }

    /// Número del juego en Steam, si es de esa tienda.
    fn steam_id(&self) -> Option<&str> {
        match &self.launch {
            Launch::Url(url) => url.strip_prefix("steam://rungameid/"),
            Launch::Riot { .. } => None,
        }
    }

    /// Anota la partida para ordenar la biblioteca por recientes.
    pub fn played(&mut self) {
        self.last = recent::now();
        recent::record(self.store.label(), &self.name, self.last);
    }

    /// Pide al lanzador oficial que abra el juego. No ejecuta el juego directamente.
    pub fn launch(&self) -> bool {
        let h = match &self.launch {
            Launch::Url(url) => unsafe {
                ShellExecuteW(
                    None,
                    w!("open"),
                    &HSTRING::from(url),
                    None,
                    None,
                    SW_SHOWNORMAL,
                )
            },
            Launch::Riot { client, product } => {
                if !riot_client(client) {
                    return false;
                }
                let args = format!("--launch-product={product} --launch-patchline=live");
                unsafe {
                    ShellExecuteW(
                        None,
                        w!("open"),
                        &HSTRING::from(client.as_os_str()),
                        &HSTRING::from(args),
                        None,
                        SW_SHOWNORMAL,
                    )
                }
            }
        };
        (h.0 as isize) > 32
    }
}

/// Todos los juegos encontrados: primero los jugados más recientemente y
/// después el resto por nombre.
pub fn scan() -> Vec<Installed> {
    // Las pruebas nunca leen los lanzadores del equipo.
    if cfg!(test) {
        return vec![];
    }
    scan_all()
}
pub(crate) fn scan_all() -> Vec<Installed> {
    let mut games = steam();
    games.extend(epic::installed());
    games.extend(riot());
    for g in &mut games {
        g.last = g.last.max(recent::recall(g.store.label(), &g.name));
        if !Path::new(&g.icon).is_file() {
            let dir = Path::new(g.dir.trim_end_matches('\\'));
            g.icon = crate::logo::main_exe(dir, &g.name, 3)
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
        }
    }
    arrange(games)
}

/// Logo guardado en el equipo de un juego con ajustes conocidos, salga o no en
/// la Biblioteca.
pub fn logo(name: &str) -> Option<String> {
    // Las pruebas nunca leen los lanzadores del equipo.
    if cfg!(test) {
        return None;
    }
    find_logo(name)
}
fn find_logo(name: &str) -> Option<String> {
    match name {
        "Minecraft" => return minecraft_logo(),
        "FiveM" => {
            let exe = known(&FOLDERID_LocalAppData)?.join(r"FiveM\FiveM.exe");
            return exe.is_file().then(|| exe.to_string_lossy().into_owned());
        }
        _ => {}
    }
    let (_, id) = STEAM_LOGOS.iter().find(|(game, _)| *game == name)?;
    steam_icon(&steam_folders().0?, id)
}
/// El lanzador de la Microsoft Store guarda su logo como imagen; el clásico,
/// dentro del ejecutable.
fn minecraft_logo() -> Option<String> {
    let store = std::env::var("SystemDrive").ok().map(|drive| {
        PathBuf::from(format!(
            r"{drive}\XboxGames\Minecraft Launcher\Content\SmallLogo.altform-unplated_targetsize-256.png"
        ))
    });
    let classic = known(&FOLDERID_ProgramFilesX86)
        .map(|root| root.join(r"Minecraft Launcher\MinecraftLauncher.exe"));
    [store, classic]
        .into_iter()
        .flatten()
        .find(|path| path.is_file())
        .map(|path| path.to_string_lossy().into_owned())
}

/// Quita repetidos y ordena. Con el mismo juego en dos bibliotecas de Steam el
/// enlace abre una sola copia, así que se queda la que se jugó por última vez.
fn arrange(mut games: Vec<Installed>) -> Vec<Installed> {
    games.sort_by_key(|g| g.name.to_lowercase());
    games.sort_by_key(|g| std::cmp::Reverse(g.last));
    let mut found: Vec<Installed> = vec![];
    for g in games {
        if !found.iter().any(|f| f.dir == g.dir || f.launch == g.launch) {
            found.push(g);
        }
    }
    found
}

fn read(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

fn normalize(path: &str) -> String {
    let mut p = path.replace('/', "\\").to_lowercase();
    if !p.ends_with('\\') {
        p.push('\\');
    }
    p
}

/// Ruta local absoluta como `C:\...`, sin rutas de red ni comillas.
fn local(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() > 3
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && matches!(b[2], b'\\' | b'/')
        && !path.contains(['"', '\0'])
        && !path.contains("..")
}

/// Identificadores de Epic: letras, números, `-`, `_` y `.`.
fn token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn riot_client(path: &Path) -> bool {
    let text = path.to_string_lossy();
    local(&text)
        && path
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("RiotClientServices.exe"))
        && path.is_file()
}

/// Carpeta principal de Steam y todas sus bibliotecas.
pub fn steam_folders() -> (Option<PathBuf>, Vec<PathBuf>) {
    let Some(root) = crate::background::read_text(w!("Software\\Valve\\Steam"), w!("SteamPath"))
        .map(|p| p.replace('/', "\\"))
        .filter(|p| local(p))
    else {
        return (None, vec![]);
    };
    let root = PathBuf::from(root);
    let mut libraries = vec![root.clone()];
    if let Some(text) = read(&root.join("steamapps\\libraryfolders.vdf")) {
        libraries.extend(
            vdf_paths(&text)
                .into_iter()
                .filter(|p| local(p))
                .map(PathBuf::from),
        );
    }
    libraries.sort();
    libraries.dedup_by(|a, b| {
        a.to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy())
    });
    libraries.truncate(16);
    (Some(root), libraries)
}

fn steam() -> Vec<Installed> {
    let (Some(root), libraries) = steam_folders() else {
        return vec![];
    };
    let mut games = vec![];
    for lib in &libraries {
        let apps = lib.join("steamapps");
        let Ok(entries) = std::fs::read_dir(&apps) else {
            continue;
        };
        for entry in entries.flatten().take(2000) {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            if let Some(mut game) = read(&entry.path()).and_then(|t| steam_game(&t, &apps)) {
                game.icon = game
                    .steam_id()
                    .and_then(|id| steam_icon(&root, id))
                    .unwrap_or_default();
                games.push(game);
            }
        }
    }
    games
}

/// Icono pequeño que Steam guarda de cada juego en su caché de la biblioteca:
/// un `.jpg` con un nombre de 40 cifras hexadecimales.
fn steam_icon(root: &Path, id: &str) -> Option<String> {
    let cache = root.join("appcache\\librarycache").join(id);
    std::fs::read_dir(cache)
        .ok()?
        .flatten()
        .take(64)
        .find(|e| {
            let name = e.file_name().to_string_lossy().to_lowercase();
            name.strip_suffix(".jpg")
                .is_some_and(|stem| stem.len() == 40 && stem.bytes().all(|b| b.is_ascii_hexdigit()))
                && e.metadata()
                    .is_ok_and(|m| m.is_file() && m.len() < 256 << 10)
        })
        .map(|e| e.path().to_string_lossy().into_owned())
}

fn steam_game(text: &str, apps: &Path) -> Option<Installed> {
    let id = vdf_value(text, "appid")?;
    let name = vdf_value(text, "name")?;
    let dir = vdf_value(text, "installdir")?;
    let last = vdf_value(text, "LastPlayed")
        .and_then(|t| t.parse().ok())
        .unwrap_or(0);
    let lower = name.to_lowercase();
    if !id.bytes().all(|b| b.is_ascii_digit())
        || id.len() > 12
        || name.is_empty()
        || dir.is_empty()
        || dir.contains(['\\', '/', ':'])
        || dir.contains("..")
        || STEAM_TOOLS.iter().any(|t| lower.contains(t))
    {
        return None;
    }
    Some(Installed {
        name,
        store: Store::Steam,
        last,
        icon: String::new(),
        dir: normalize(&apps.join("common").join(dir).to_string_lossy()),
        launch: Launch::Url(format!("steam://rungameid/{id}")),
    })
}

fn program_data() -> Option<PathBuf> {
    std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .filter(|p| local(&p.to_string_lossy()))
}

fn riot() -> Vec<Installed> {
    let Some(text) =
        program_data().and_then(|p| read(&p.join("Riot Games\\RiotClientInstalls.json")))
    else {
        return vec![];
    };
    riot_games(&text)
        .into_iter()
        .filter(|g| {
            let dir = Path::new(g.dir.trim_end_matches('\\'));
            dir.is_dir() && matches!(&g.launch, Launch::Riot { client, .. } if riot_client(client))
        })
        .collect()
}

/// Carpeta de instalación de un juego de Riot.
pub fn riot_folder(name: &str) -> Option<PathBuf> {
    riot()
        .into_iter()
        .find(|g| g.name == name)
        .map(|g| PathBuf::from(g.dir.trim_end_matches('\\')))
}

fn riot_games(text: &str) -> Vec<Installed> {
    let strings = json_strings(text);
    let Some(client) = json_value(&strings, "rc_default").filter(|c| local(c)) else {
        return vec![];
    };
    let client = PathBuf::from(client.replace('/', "\\"));
    RIOT.iter()
        .filter_map(|&(product, name, folder, exe)| {
            let dir = strings
                .iter()
                .find(|s| local(s) && s.to_lowercase().contains(folder) && !s.ends_with(".exe"))?;
            Some(Installed {
                name: name.into(),
                store: Store::Riot,
                last: 0,
                icon: Path::new(dir)
                    .join(exe)
                    .to_string_lossy()
                    .replace('/', "\\"),
                dir: normalize(dir),
                launch: Launch::Riot {
                    client: client.clone(),
                    product,
                },
            })
        })
        .collect()
}

#[cfg(test)]
impl Installed {
    pub fn sample(name: &str, store: Store) -> Self {
        Self {
            name: name.into(),
            store,
            last: 0,
            icon: String::new(),
            dir: normalize(&format!(r"C:\Games\{name}")),
            launch: Launch::Url("steam://rungameid/1".into()),
        }
    }
}

#[cfg(test)]
mod tests;
