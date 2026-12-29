//! Traducción que añade el usuario, para los idiomas que no vienen con la app.
//! Se guarda una plantilla con todos los textos en el formato `.po`, el que
//! entienden los programas de traducción y los asistentes, y después se lee el
//! archivo traducido. Los textos pasan las mismas comprobaciones que los
//! incluidos, los que falten se ven en el idioma común y nada sale a internet.
use super::{COMMON, Catalog, sound, sources};
use crate::{
    cleanup::{fs_guard, known},
    disk::explorer::Notify,
};
use std::{
    borrow::Cow,
    collections::HashMap,
    fmt::Write as _,
    fs::{self, File},
    io::{self, Read as _, Write as _},
    path::{Path, PathBuf},
    sync::{
        RwLock,
        mpsc::{self, Receiver},
    },
    thread,
};
use windows::{
    Win32::{
        Foundation::HWND,
        Globalization::{GetLocaleInfoEx, LOCALE_SNATIVELANGUAGENAME},
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, CoUninitialize,
        },
        UI::{
            Input::KeyboardAndMouse::GetActiveWindow,
            Shell::{
                Common::COMDLG_FILTERSPEC, FOLDERID_Downloads, FOLDERID_LocalAppData,
                FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
            },
        },
    },
    core::{HSTRING, w},
};

/// Una traducción completa ocupa unos 300 KB.
const LIMIT: u64 = 4 << 20;
const SAVED: &str = "Idioma.po";
const GUIDE: &str = "\
# AdolfCleanner · plantilla de traducción / translation template
#
# 1. Cambia el código de la línea Language por el de tu idioma: ca, gl, da, fi…
#    Replace the code in the Language line with yours: ca, gl, da, fi…
# 2. Escribe la traducción de cada msgid entre las comillas de su msgstr. No
#    cambies los msgid y conserva los huecos {} y {n}.
#    Write the translation of every msgid between the quotes of its msgstr. Do
#    not change the msgid lines and keep the {} and {n} gaps.
# 3. En AdolfCleanner, abre Ajustes > Idioma > Abrir traducción.
#    In AdolfCleanner, open Settings > Language > Open translation.
";

/// Traducción lista para usar.
pub struct Own {
    pub tag: String,
    /// Nombre del idioma en su propio idioma.
    pub name: String,
    pub(super) catalog: Catalog,
    /// Solo lo que tradujo el usuario, sin lo que falta.
    texts: HashMap<&'static str, String>,
}
impl Own {
    /// Textos traducidos de cada cien.
    pub fn percent(&self) -> usize {
        self.texts.len() * 100 / sources().count().max(1)
    }
}
static OWN: RwLock<Option<&'static Own>> = RwLock::new(None);
pub fn own() -> Option<&'static Own> {
    OWN.read().ok().and_then(|own| *own)
}
/// Los textos en pantalla apuntan a la traducción, así que se conserva hasta
/// cerrar la app. Solo cambia cuando el usuario abre otro archivo.
fn adopt(own: Own) {
    if let Ok(mut slot) = OWN.write() {
        *slot = Some(Box::leak(Box::new(own)));
    }
}

fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
fn unquoted(text: &str) -> Option<String> {
    let inner = text.trim().strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next()? {
                'n' => '\n',
                't' => '\t',
                c @ ('"' | '\\') => c,
                _ => return None,
            },
            c => c,
        });
    }
    Some(out)
}

/// Parejas de original y traducción de un archivo `.po`. Un texto largo puede
/// ocupar varias líneas entre comillas.
fn entries(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    // Si las comillas que siguen son del original, de la traducción o de nadie.
    let mut translated = None;
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        let value = if let Some(source) = line.strip_prefix("msgid ") {
            out.push(Default::default());
            translated = Some(false);
            source
        } else if let Some(target) = line.strip_prefix("msgstr ") {
            translated = Some(true);
            target
        } else if line.starts_with('"') {
            line
        } else {
            translated = None;
            continue;
        };
        if let (Some(entry), Some(translated), Some(value)) =
            (out.last_mut(), translated, unquoted(value))
        {
            let side = if translated {
                &mut entry.1
            } else {
                &mut entry.0
            };
            side.push_str(&value);
        }
    }
    out
}

/// Nombre del idioma según Windows, con mayúscula: «Català».
fn name_of(tag: &str) -> Option<String> {
    let well_formed = (2..=35).contains(&tag.len())
        && tag != "xx"
        && tag.split('-').all(|part| {
            (1..=8).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric())
        });
    if !well_formed {
        return None;
    }
    let mut buffer = [0u16; 128];
    let tag = HSTRING::from(tag);
    let len = unsafe { GetLocaleInfoEx(&tag, LOCALE_SNATIVELANGUAGENAME, Some(&mut buffer)) };
    let len = usize::try_from(len).ok()?.checked_sub(1)?;
    let name = String::from_utf16(&buffer[..len]).ok()?;
    let first = name.chars().next()?;
    Some(first.to_uppercase().chain(name.chars().skip(1)).collect())
}

/// Lee una traducción. Lo que no supere las comprobaciones cuenta como si faltara.
fn read(text: &str) -> Result<Own, &'static str> {
    let mut found: HashMap<String, String> = entries(text).into_iter().collect();
    let header = found.remove("").unwrap_or_default();
    let tag = header
        .lines()
        .find_map(|line| line.strip_prefix("Language:"))
        .map_or("", str::trim)
        .replace('_', "-");
    let texts: HashMap<&'static str, String> = sources()
        .filter_map(|source| {
            let target = found.remove(source)?;
            sound(source, &target).then_some((source, target))
        })
        .collect();
    if texts.is_empty() {
        return Err("El archivo no tiene traducciones de AdolfCleanner.");
    }
    let base = COMMON.catalog();
    let pairs = sources().filter_map(|source| {
        let target = texts.get(source).cloned();
        let target = target.or_else(|| base?.target(source).map(Into::into));
        Some((source, Cow::Owned(target?)))
    });
    let catalog = Catalog::new(pairs);
    Ok(Own {
        name: name_of(&tag).unwrap_or_else(|| "Mi idioma".into()),
        tag,
        catalog,
        texts,
    })
}

/// Archivo para traducir. Lleva lo que el usuario ya tenga traducido, así que
/// después de actualizar la app solo hay que completar lo nuevo.
fn template(own: Option<&Own>) -> String {
    let tag = own.map_or("xx", |own| own.tag.as_str());
    let hints = COMMON.catalog();
    let mut out = format!(
        "{GUIDE}\nmsgid \"\"\nmsgstr \"\"\n\"Language: {tag}\\n\"\n\
         \"Content-Type: text/plain; charset=UTF-8\\n\"\n"
    );
    for source in sources() {
        if let Some(hint) = hints.and_then(|catalog| catalog.target(source)) {
            let _ = write!(out, "\n#. {hint}");
        }
        let target = own.and_then(|own| own.texts.get(source));
        let target = quoted(target.map_or("", String::as_str));
        let _ = write!(out, "\nmsgid {}\nmsgstr {target}\n", quoted(source));
    }
    out
}

fn folder() -> Option<PathBuf> {
    Some(known(&FOLDERID_LocalAppData)?.join("Pulso"))
}
/// Lee un archivo de texto sin pasar del límite.
fn contents(path: &Path) -> Result<String, &'static str> {
    let mut bytes = vec![];
    let read = File::open(path).and_then(|file| file.take(LIMIT + 1).read_to_end(&mut bytes));
    match read {
        Err(_) => Err("No se pudo leer el archivo."),
        Ok(_) if bytes.len() as u64 > LIMIT => Err("El archivo es demasiado grande."),
        Ok(_) => String::from_utf8(bytes)
            .map_err(|_| "Guarda el archivo con la codificación UTF-8 y vuelve a abrirlo."),
    }
}
fn store(own: &Own, dir: &Path) -> io::Result<()> {
    let _guards = fs_guard::directories(dir, true)?;
    // Con otro nombre primero: si algo falla queda la traducción anterior.
    let (draft, last) = (dir.join("Idioma.tmp"), dir.join(SAVED));
    fs::write(&draft, template(Some(own)))?;
    fs::rename(draft, last)
}

/// Carga la traducción guardada, si hay una.
pub fn load() {
    // Las pruebas no leen los datos del usuario.
    if cfg!(test) {
        return;
    }
    let saved = folder().map(|dir| dir.join(SAVED));
    if let Some(own) = saved.and_then(|path| read(&contents(&path).ok()?).ok()) {
        adopt(own);
    }
}
/// Comprueba el archivo traducido, lo guarda y lo deja listo para elegirlo.
pub fn install(path: &Path) -> Result<&'static Own, &'static str> {
    let own = read(&contents(path)?)?;
    folder()
        .and_then(|dir| store(&own, &dir).ok())
        .ok_or("No se pudo guardar la traducción.")?;
    adopt(own);
    self::own().ok_or("No se pudo guardar la traducción.")
}

fn save_template_in(dir: &Path) -> io::Result<PathBuf> {
    let _guards = fs_guard::directories(dir, false)?;
    for i in 1..100 {
        let name = match i {
            1 => "AdolfCleanner-idioma.po".into(),
            n => format!("AdolfCleanner-idioma-{n}.po"),
        };
        let path = dir.join(name);
        let mut file = match File::create_new(&path) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            other => other?,
        };
        file.write_all(template(own()).as_bytes())?;
        return Ok(path);
    }
    Err(io::ErrorKind::AlreadyExists.into())
}
/// Deja en Descargas el archivo para traducir y lo señala en el Explorador.
pub fn save_template() -> bool {
    let saved = known(&FOLDERID_Downloads).and_then(|dir| save_template_in(&dir).ok());
    if let Some(path) = &saved {
        let _ = crate::disk::reveal(path, true);
    }
    saved.is_some()
}

/// Pide el archivo traducido con la ventana de Windows. Va en otro hilo para que
/// la app siga respondiendo mientras está abierta.
pub fn pick(notify: Notify) -> Receiver<Option<PathBuf>> {
    let (tx, rx) = mpsc::channel();
    let owner = unsafe { GetActiveWindow() }.0 as usize;
    let title = HSTRING::from(super::tr("Abrir traducción").as_ref());
    thread::spawn(move || {
        let _ = tx.send(ask(HWND(owner as *mut _), &title));
        if let Some(wake) = notify {
            wake();
        }
    });
    rx
}
fn ask(owner: HWND, title: &HSTRING) -> Option<PathBuf> {
    let choose = || -> windows::core::Result<PathBuf> {
        unsafe {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetTitle(title)?;
            dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
                pszName: w!("PO"),
                pszSpec: w!("*.po;*.txt"),
            }])?;
            dialog.Show(Some(owner))?;
            let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = PathBuf::from(name.to_string()?);
            CoTaskMemFree(Some(name.0.cast()));
            Ok(path)
        }
    };
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok()?;
        let path = choose().ok();
        CoUninitialize();
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lo que haría un traductor: escribir en cada `msgstr` y poner el idioma.
    fn translated(text: &str) -> String {
        let mut out = String::new();
        for (source, _) in entries(text) {
            let target = match source.as_str() {
                "" => "Language: ca\n".into(),
                source => format!("{source} ~"),
            };
            let _ = write!(
                out,
                "msgid {}\nmsgstr {}\n\n",
                quoted(&source),
                quoted(&target)
            );
        }
        out
    }

    #[test]
    fn a_translated_template_covers_every_text() {
        let own = read(&translated(&template(None))).unwrap();
        assert_eq!((own.percent(), own.tag.as_str()), (100, "ca"));
        assert_eq!(own.name, "Català");
        assert_eq!(own.catalog.exact("Limpieza"), Some("Limpieza ~"));
        assert_eq!(
            own.catalog.resolve("Hace 40 días", 8).as_deref(),
            Some("Hace 40 días ~")
        );
        // La plantilla siguiente conserva lo traducido.
        let again = read(&template(Some(&own))).unwrap();
        assert_eq!((again.percent(), again.tag), (100, "ca".to_string()));
    }

    #[test]
    fn odd_files_are_not_accepted() {
        assert!(read("").is_err() && read("hola\nmsgid \"x\"\nmsgstr \"y\"").is_err());
        // Un hueco perdido o una marca invisible: ese texto cuenta como si faltara.
        let bad = "\u{feff}msgid \"Hace {n} días\"\nmsgstr \"Fa dies\"\n\n\
                   msgid \"Eliminar\"\nmsgstr \"\u{202e}x\"\n\n\
                   msgid \"Lim\"\n\"pieza\"\nmsgstr \"Net\"\n\"eja\"\n";
        let own = read(bad).unwrap();
        assert_eq!(own.catalog.exact("Limpieza"), Some("Neteja"));
        assert_eq!((own.texts.len(), own.percent()), (1, 0));
        assert_eq!(own.name, "Mi idioma");
        assert!(unquoted(r#""a\x""#).is_none() && unquoted("a").is_none());
        assert_eq!(
            unquoted(&quoted("a \"b\" \\ c\n")).unwrap(),
            "a \"b\" \\ c\n"
        );
        for tag in ["", "xx", "e", "..", "ca/..", "es-MX;x"] {
            assert!(name_of(tag).is_none(), "{tag}");
        }
    }

    #[test]
    fn the_translation_is_stored_and_the_template_never_overwrites() {
        let dir = crate::cleanup::temp_dir()
            .unwrap()
            .join(format!("pulso-idioma-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let own = read("msgid \"Limpieza\"\nmsgstr \"Neteja\"\n").unwrap();
        store(&own, &dir).unwrap();
        let saved = read(&contents(&dir.join(SAVED)).unwrap()).unwrap();
        assert_eq!(saved.texts, own.texts);
        let first = save_template_in(&dir).unwrap();
        let second = save_template_in(&dir).unwrap();
        assert!(first != second && first.exists() && second.exists());
        fs::write(&first, [0xff, 0xfe, 0x00]).unwrap();
        assert!(contents(&first).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
