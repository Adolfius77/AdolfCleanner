//! Actividad: qué hizo la app y cuándo. Se guarda en la cuenta del usuario para
//! responder «¿qué cambié la semana pasada?» también después de cerrarla. Las
//! rutas, que llevan el nombre del usuario, se quitan antes de guardarla.
use crate::{
    cleanup::{fs_guard, known},
    i18n,
};
use std::{
    collections::VecDeque,
    fs::{self, File},
    io::{self, Write as _},
    path::{Path, PathBuf},
};
use windows::Win32::{System::SystemInformation::GetLocalTime, UI::Shell::FOLDERID_LocalAppData};

const FILE: &str = "Actividad.txt";
/// Líneas que se conservan.
const KEEP: usize = 200;
/// Un archivo mayor no lo ha escrito la app.
const LIMIT: u64 = 1 << 20;
/// Separa la fecha del mensaje.
const TAB: char = '\t';

/// Año, mes, día, hora y minuto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp([u16; 5]);
impl Stamp {
    pub fn now() -> Self {
        let now = unsafe { GetLocalTime() };
        Self([now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute])
    }
    /// Lee «2026-12-28 16:50».
    fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split(['-', ' ', ':']);
        let mut stamp = [0; 5];
        for value in &mut stamp {
            *value = parts.next()?.parse().ok()?;
        }
        let [_, month, day, hour, minute] = stamp;
        let real = (1..=12).contains(&month)
            && (1..=31).contains(&day)
            && hour < 24
            && minute < 60
            && parts.next().is_none();
        real.then_some(Self(stamp))
    }
    fn written(self) -> String {
        let [year, month, day, hour, minute] = self.0;
        format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}")
    }
    pub fn time(self) -> String {
        format!("{:02}:{:02}", self.0[3], self.0[4])
    }
    /// Día en el idioma elegido, si no es el de `today`.
    pub fn day(self, today: Self) -> Option<String> {
        let [year, month, day, ..] = self.0.map(u32::from);
        (self.0[..3] != today.0[..3]).then(|| i18n::day((year, month, day)))
    }
}

pub struct Entry {
    pub when: Stamp,
    /// Mensaje en español, que se traduce al enseñarlo.
    pub text: String,
}

/// Mensajes de la app, del más nuevo al más antiguo.
#[derive(Default)]
pub struct Journal {
    entries: VecDeque<Entry>,
    /// Dónde se guardan. Sin carpeta solo duran lo que la sesión.
    folder: Option<PathBuf>,
}
impl Journal {
    pub fn open() -> Self {
        // Las pruebas no leen ni escriben los datos del usuario.
        if cfg!(test) {
            return Self::default();
        }
        known(&FOLDERID_LocalAppData)
            .map_or_else(Self::default, |local| Self::open_in(local.join("Pulso")))
    }
    fn open_in(folder: PathBuf) -> Self {
        let path = folder.join(FILE);
        let small = fs::metadata(&path).is_ok_and(|file| file.len() <= LIMIT);
        let saved = small.then(|| fs::read_to_string(&path).ok()).flatten();
        let mut entries = VecDeque::new();
        for line in saved.iter().flat_map(|text| text.lines()) {
            if let Some((when, text)) = line.split_once(TAB)
                && let Some(when) = Stamp::parse(when)
            {
                entries.push_front(Entry {
                    when,
                    text: text.into(),
                });
            }
        }
        let long = entries.len() > KEEP;
        entries.truncate(KEEP);
        let journal = Self {
            entries,
            folder: Some(folder),
        };
        if long {
            let _ = journal.rewrite();
        }
        journal
    }
    pub fn add(&mut self, text: &str) {
        let entry = Entry {
            when: Stamp::now(),
            text: text.into(),
        };
        if let Some(folder) = &self.folder {
            let _ = append(folder, &line(&entry));
        }
        self.entries.push_front(entry);
        self.entries.truncate(KEEP);
    }
    /// Borra también lo guardado.
    pub fn clear(&mut self) -> bool {
        self.entries.clear();
        self.rewrite().is_ok()
    }
    fn rewrite(&self) -> io::Result<()> {
        let Some(folder) = &self.folder else {
            return Ok(());
        };
        let _guards = fs_guard::directories(folder, true)?;
        let text: String = self.entries.iter().rev().map(line).collect();
        // Con otro nombre primero: si algo falla queda la lista anterior.
        let draft = folder.join("Actividad.tmp");
        fs::write(&draft, text)?;
        fs::rename(draft, folder.join(FILE))
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter()
    }
    /// Un mensaje de otro día, para las pruebas de pantalla.
    #[cfg(test)]
    pub fn add_past(&mut self, when: &str, text: &str) {
        self.entries.push_back(Entry {
            when: Stamp::parse(when).unwrap(),
            text: text.into(),
        });
    }
}

fn line(entry: &Entry) -> String {
    let text = private(&entry.text).replace(char::is_control, " ");
    format!("{}{TAB}{text}\n", entry.when.written())
}
fn append(folder: &Path, line: &str) -> io::Result<()> {
    let _guards = fs_guard::directories(folder, true)?;
    let path = folder.join(FILE);
    let mut file = File::options().append(true).create(true).open(path)?;
    file.write_all(line.as_bytes())
}

/// Quita del mensaje cualquier ruta, que podría incluir el nombre de usuario.
pub fn private(text: &str) -> String {
    let path = |word: &str| {
        let bytes = word.as_bytes();
        word.contains('\\')
            || (bytes.len() > 2
                && bytes[0].is_ascii_alphabetic()
                && bytes[1] == b':'
                && bytes[2] == b'/')
    };
    let words = text.split(' ');
    let safe = words.map(|word| if path(word) { "(ruta omitida)" } else { word });
    safe.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let name = format!("adolfcleanner-{name}-{}", std::process::id());
        crate::cleanup::temp_dir().unwrap().join(name)
    }

    #[test]
    fn messages_survive_closing_the_app() {
        let dir = folder("diario");
        let mut journal = Journal::open_in(dir.clone());
        assert!(journal.is_empty());
        journal.add("Perfil FPS activado");
        journal.add(r"No se pudo borrar C:\Users\Ana\x.tmp ahora");
        let again = Journal::open_in(dir.clone());
        let texts: Vec<_> = again.iter().map(|entry| entry.text.as_str()).collect();
        // Lo último, primero, y sin el nombre del usuario.
        let expected = [
            "No se pudo borrar (ruta omitida) ahora",
            "Perfil FPS activado",
        ];
        assert_eq!(texts, expected);
        assert!(journal.clear() && Journal::open_in(dir.clone()).is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_file_is_trimmed_and_garbage_is_ignored() {
        let dir = folder("diario-largo");
        fs::create_dir_all(&dir).unwrap();
        let mut text = "sin fecha\n2026-99-01 10:00\tmes imposible\n".to_string();
        for i in 0..KEEP + 50 {
            text += &format!("2026-12-01 10:00\tcambio {i}\n");
        }
        fs::write(dir.join(FILE), text).unwrap();
        let journal = Journal::open_in(dir.clone());
        assert_eq!(journal.len(), KEEP);
        let newest = format!("cambio {}", KEEP + 49);
        assert_eq!(journal.iter().next().unwrap().text, newest);
        // Al abrir, el archivo queda ya recortado.
        let kept = fs::read_to_string(dir.join(FILE)).unwrap();
        assert_eq!(kept.lines().count(), KEEP);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_other_days_show_their_date() {
        let today = Stamp::parse("2026-12-28 16:50").unwrap();
        let before = Stamp::parse("2026-11-03 09:05").unwrap();
        assert_eq!((today.day(today), before.time()), (None, "09:05".into()));
        assert!(before.day(today).unwrap().contains("noviembre"));
        assert_eq!(Stamp::parse(&today.written()), Some(today));
        for wrong in [
            "",
            "2026-12-28",
            "2026-12-28 25:00",
            "2026-12-28 10:00:30",
            "a-b-c d:e",
        ] {
            assert_eq!(Stamp::parse(wrong), None, "{wrong}");
        }
    }
}
