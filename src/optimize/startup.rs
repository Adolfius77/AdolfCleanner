//! Inicio automático del usuario. El comando original se lee solo para reconocer
//! la app. La única preferencia de Windows que se escribe es la aprobación
//! binaria del inicio. Nunca se construyen, ejecutan ni guardan comandos.
use super::{Failure, Result, native::Lock};
use crate::monitor::ticks;
use windows::{
    Win32::{
        Foundation::*,
        System::{Registry::*, SystemInformation::GetSystemTimeAsFileTime},
    },
    core::{HSTRING, PCWSTR, w},
};

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const APPROVED: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const HISTORY: PCWSTR = w!("Software\\Pulso\\InicioV1");
type Stamp = [u8; 12];
type Backup = [u8; 36];
const ENABLED: Stamp = [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct App {
    name: &'static str,
    title: &'static str,
    exe: &'static [&'static str],
}

// Solo programas opcionales de uso personal. Quedan fuera los controladores,
// servicios, herramientas de seguridad, sincronización y actualizaciones.
const APPS: &[App] = &[
    App {
        name: "WallpaperEngine",
        title: "Wallpaper Engine",
        exe: &["wallpaper32.exe", "wallpaper64.exe"],
    },
    App {
        name: "electron.app.Notion",
        title: "Notion",
        exe: &["Notion.exe"],
    },
    App {
        name: "RobloxPlayerBeta",
        title: "Roblox",
        exe: &["RobloxPlayerBeta.exe"],
    },
    App {
        name: "Steam",
        title: "Steam",
        exe: &["steam.exe"],
    },
    App {
        name: "EpicGamesLauncher",
        title: "Epic Games",
        exe: &["EpicGamesLauncher.exe"],
    },
    App {
        name: "RiotClient",
        title: "Riot Client",
        exe: &["RiotClientServices.exe"],
    },
    App {
        name: "Overwolf",
        title: "Overwolf",
        exe: &["OverwolfLauncher.exe", "Overwolf.exe"],
    },
    App {
        name: "JetBrains Toolbox",
        title: "JetBrains Toolbox",
        exe: &["jetbrains-toolbox.exe"],
    },
    App {
        name: "Figma Agent",
        title: "Figma Agent",
        exe: &["figma_agent.exe"],
    },
    App {
        name: "Docker Desktop",
        title: "Docker Desktop",
        exe: &["Docker Desktop.exe"],
    },
    App {
        name: "Spotify",
        title: "Spotify",
        exe: &["Spotify.exe"],
    },
    App {
        name: "Slack",
        title: "Slack",
        exe: &["slack.exe"],
    },
    App {
        name: "Battle.net",
        title: "Battle.net",
        exe: &["Battle.net.exe", "Battle.net Launcher.exe"],
    },
    App {
        name: "GOG Galaxy",
        title: "GOG Galaxy",
        exe: &["GalaxyClient.exe"],
    },
    App {
        name: "Telegram Desktop",
        title: "Telegram",
        exe: &["Telegram.exe"],
    },
    App {
        name: "Skype",
        title: "Skype",
        exe: &["Skype.exe"],
    },
];
/// Ruta del ejecutable del comando, solo si es uno de los archivos esperados de la app.
fn executable(app: App, command: &str) -> Option<&str> {
    let raw = command.trim_start();
    let exe = if let Some(t) = raw.strip_prefix('"') {
        t.split_once('"')?.0
    } else {
        raw.split_whitespace().next()?
    };
    let path = std::path::Path::new(exe);
    let file = path.file_name()?.to_str()?;
    (path.is_absolute() && app.exe.iter().any(|f| file.eq_ignore_ascii_case(f))).then_some(exe)
}
fn fingerprint(app: App, command: &str) -> Option<u64> {
    executable(app, command)?;
    // Identificador estable de cambios, no una firma de confianza.
    Some(command.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100000001b3)
    }))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Status {
    Automatic,
    Managed,
    Manual,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    app: App,
    identifier: u64,
    stamp: Option<Stamp>,
    original: Option<Stamp>,
    pub status: Status,
    /// Ejecutable de la app, para mostrar su icono.
    pub exe: String,
}
impl Entry {
    pub fn title(&self) -> &'static str {
        self.app.title
    }
    fn inspect(store: &impl Store, app: App) -> Result<Self> {
        let identifier = store.identity(app)?;
        let stamp = store.flag(app)?;
        let mut row = Self {
            app,
            identifier,
            stamp,
            original: None,
            status: Status::Automatic,
            exe: String::new(),
        };
        if let Some(value) = stamp
            && value != ENABLED
        {
            if value[..4] != [3, 0, 0, 0] {
                return Err(Failure::Unavailable);
            }
            row.status = Status::Manual;
            if let Some(data) = store.saved(app)?
                && let Some(before) = decode(data, identifier, value)
            {
                row.status = Status::Managed;
                row.original = before;
            }
        }
        Ok(row)
    }
    fn change(&self, store: &mut impl Store, now: u64) -> Result<()> {
        if self.status == Status::Manual || Self::inspect(store, self.app)? != *self {
            return Err(Failure::Changed);
        }
        let undo = self.status == Status::Managed;
        let target = if undo {
            self.original
        } else {
            let mut disabled = [0u8; 12];
            disabled[0] = 3;
            disabled[4..].copy_from_slice(&now.to_le_bytes());
            let data = encode(self.identifier, self.stamp, disabled);
            store.backup(self.app, Some(data))?;
            if store.saved(self.app)? != Some(data) {
                return Err(Failure::Backup);
            }
            Some(disabled)
        };
        if store.identity(self.app)? != self.identifier || store.flag(self.app)? != self.stamp {
            return Err(Failure::Changed);
        }
        store.update(self.app, target)?;
        if store.flag(self.app)? != target {
            return Err(Failure::Verify);
        }
        if undo {
            store.backup(self.app, None)?;
        }
        Ok(())
    }
    pub fn apply(&self) -> (bool, String) {
        let outcome = Lock::acquire().and_then(|_guard| {
            self.change(&mut Registry, ticks(unsafe { GetSystemTimeAsFileTime() }))
        });
        match outcome {
            Ok(()) => {
                let note = if self.status == Status::Managed {
                    "Volverá a abrirse al iniciar sesión"
                } else {
                    "Se abrirá solo cuando lo elijas"
                };
                (true, format!("{} · {note}", self.title()))
            }
            Err(e) => (false, format!("{} · {}", self.title(), e.message())),
        }
    }
}

fn encode(id: u64, before: Option<Stamp>, after: Stamp) -> Backup {
    let mut out = [0; 36];
    out[..3].copy_from_slice(b"PA1");
    out[3] = u8::from(before.is_some());
    out[4..12].copy_from_slice(&id.to_le_bytes());
    if let Some(v) = before {
        out[12..24].copy_from_slice(&v);
    }
    out[24..].copy_from_slice(&after);
    out
}
fn decode(data: Backup, id: u64, after: Stamp) -> Option<Option<Stamp>> {
    let before = (data[3] == 1).then_some(ENABLED);
    (data == encode(id, before, after)).then_some(before)
}
trait Store {
    fn identity(&self, app: App) -> Result<u64>;
    fn flag(&self, app: App) -> Result<Option<Stamp>>;
    fn saved(&self, app: App) -> Result<Option<Backup>>;
    fn backup(&mut self, app: App, data: Option<Backup>) -> Result<()>;
    fn update(&mut self, app: App, value: Option<Stamp>) -> Result<()>;
}

struct Registry;
fn binary<const N: usize>(path: PCWSTR, app: App) -> Result<Option<[u8; N]>> {
    let mut data = [0; N];
    let mut n = N as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            path,
            &HSTRING::from(app.name),
            RRF_RT_REG_BINARY,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut n),
        )
    };
    match rc {
        ERROR_SUCCESS if n == N as u32 => Ok(Some(data)),
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
        _ => Err(Failure::Read),
    }
}
fn set_binary(path: PCWSTR, app: App, data: Option<&[u8]>) -> Result<()> {
    let name = HSTRING::from(app.name);
    let rc = unsafe {
        if let Some(value) = data {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                path,
                &name,
                REG_BINARY.0,
                Some(value.as_ptr().cast()),
                value.len() as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, path, &name)
        }
    };
    rc.ok().map_err(|_| Failure::Write)
}
impl Store for Registry {
    fn identity(&self, app: App) -> Result<u64> {
        fingerprint(app, &command(app)?).ok_or(Failure::Unavailable)
    }
    fn flag(&self, app: App) -> Result<Option<Stamp>> {
        binary(APPROVED, app)
    }
    fn saved(&self, app: App) -> Result<Option<Backup>> {
        binary(HISTORY, app)
    }
    fn backup(&mut self, app: App, data: Option<Backup>) -> Result<()> {
        set_binary(HISTORY, app, data.as_ref().map(|v| v.as_slice())).map_err(|_| Failure::Backup)
    }
    fn update(&mut self, app: App, value: Option<Stamp>) -> Result<()> {
        set_binary(APPROVED, app, value.as_ref().map(|v| v.as_slice()))
    }
}
/// Comando de inicio de la app. Solo se lee para reconocerla.
fn command(app: App) -> Result<String> {
    let mut buf = [0u16; 2048];
    let mut n = size_of_val(&buf) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            &HSTRING::from(app.name),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut n),
        )
    };
    if rc != ERROR_SUCCESS || n < 4 || !n.is_multiple_of(2) {
        return Err(Failure::Read);
    }
    let cmd = String::from_utf16(&buf[..n as usize / 2 - 1]).map_err(|_| Failure::Read)?;
    if cmd.contains('\0') {
        return Err(Failure::Read);
    }
    Ok(cmd)
}
pub fn list() -> Vec<Entry> {
    #[cfg(test)]
    if let Some(entries) = crate::example::startup() {
        return entries;
    }
    let mut rows: Vec<_> = APPS
        .iter()
        .filter_map(|&app| {
            let mut entry = Entry::inspect(&Registry, app).ok()?;
            if let Ok(cmd) = command(app) {
                entry.exe = executable(app, &cmd).unwrap_or_default().to_owned();
            }
            Some(entry)
        })
        .collect();
    rows.sort_by_key(|e| (e.status, e.app.title));
    rows
}

#[cfg(test)]
pub(crate) mod tests;
