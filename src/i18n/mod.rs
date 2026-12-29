//! Idioma de la interfaz. Los textos del código están en español y sirven de
//! clave. Los idiomas incluidos son listas con las mismas líneas que la española
//! (carpeta `textos`), y cualquier otro se añade con un archivo de traducción.
mod catalog;
pub mod file;
mod local;

pub use local::{Date, date, day, decimal, percent, units, whole};

use catalog::{Catalog, sound};
use std::{
    borrow::Cow,
    collections::HashMap,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering},
    },
};
use windows::{Win32::Globalization::GetUserDefaultUILanguage, core::w};

/// El número es el que se guarda en las preferencias, así que no cambia.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Lang {
    #[default]
    Es = 0,
    De = 1,
    En = 2,
    Pt = 3,
    Fr = 4,
    It = 5,
    Pl = 6,
    Tr = 7,
    Ru = 8,
    Nl = 9,
    Id = 10,
    Zh = 11,
    Ja = 12,
    Ko = 13,
    /// La traducción que añadió el usuario.
    Own = 255,
}

/// Idioma que viene con la app.
struct Included {
    lang: Lang,
    /// Nombre en su propio idioma, para el selector.
    native: &'static str,
    /// Etiqueta de idioma. Elige las formas de letra correctas.
    tag: &'static str,
    /// Idioma principal de Windows que le corresponde.
    windows: u16,
    texts: &'static str,
}
macro_rules! included {
    ($($lang:ident $native:literal $tag:literal $windows:literal $file:literal,)*) => {
        [$(Included {
            lang: Lang::$lang,
            native: $native,
            tag: $tag,
            windows: $windows,
            texts: include_str!(concat!("textos/", $file, ".txt")),
        }),*]
    };
}
/// En el orden del selector. El español va primero: es el idioma del código.
static INCLUDED: [Included; 14] = included![
    Es "Español" "es-MX" 0x0a "es",
    En "English" "en-US" 0x09 "en",
    Pt "Português" "pt-BR" 0x16 "pt",
    Fr "Français" "fr-FR" 0x0c "fr",
    De "Deutsch" "de-DE" 0x07 "de",
    It "Italiano" "it-IT" 0x10 "it",
    Nl "Nederlands" "nl-NL" 0x13 "nl",
    Pl "Polski" "pl-PL" 0x15 "pl",
    Tr "Türkçe" "tr-TR" 0x1f "tr",
    Id "Bahasa Indonesia" "id-ID" 0x21 "id",
    Ru "Русский" "ru-RU" 0x19 "ru",
    Zh "简体中文" "zh-CN" 0x04 "zh",
    Ja "日本語" "ja-JP" 0x11 "ja",
    Ko "한국어" "ko-KR" 0x12 "ko",
];
/// Idiomas de España que Windows ofrece y que se entienden mejor en español.
const SPANISH_TOO: [u16; 3] = [0x03, 0x2d, 0x56];
/// El de quien usa Windows en un idioma que no está incluido.
const COMMON: Lang = Lang::En;

/// Líneas de una lista de textos, sin los títulos de sección ni los huecos.
fn lines(list: &'static str) -> impl Iterator<Item = &'static str> {
    list.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}
/// Todos los textos de la app, en español.
fn sources() -> impl Iterator<Item = &'static str> {
    lines(INCLUDED[0].texts)
}

impl Lang {
    fn included(self) -> Option<&'static Included> {
        INCLUDED.iter().find(|included| included.lang == self)
    }
    /// Nombre del idioma en su propio idioma, para el selector.
    pub fn native(self) -> &'static str {
        match self.included() {
            Some(included) => included.native,
            None => file::own().map_or("", |own| &own.name),
        }
    }
    pub fn tag(self) -> &'static str {
        match self.included() {
            Some(included) => included.tag,
            None => file::own().map_or("", |own| &own.tag),
        }
    }
    fn from_code(code: u32) -> Option<Self> {
        all().find(|lang| *lang as u32 == code)
    }
    fn catalog(self) -> Option<&'static Catalog> {
        static READY: [OnceLock<Catalog>; INCLUDED.len()] =
            [const { OnceLock::new() }; INCLUDED.len()];
        let Some(at) = INCLUDED.iter().position(|included| included.lang == self) else {
            return file::own().map(|own| &own.catalog);
        };
        // El español es el idioma del código: no hay nada que buscar.
        (at > 0).then(|| {
            READY[at].get_or_init(|| {
                let targets = lines(INCLUDED[at].texts).map(Cow::Borrowed);
                Catalog::new(sources().zip(targets))
            })
        })
    }
}
fn all() -> impl Iterator<Item = Lang> {
    let own = file::own().map(|_| Lang::Own);
    INCLUDED.iter().map(|included| included.lang).chain(own)
}
/// Idiomas que se pueden elegir ahora.
pub fn choices() -> Vec<Lang> {
    all().collect()
}

/// Lo que depende del idioma elegido.
struct Active {
    lang: AtomicU8,
    /// Cambia cada vez que los textos en pantalla dejan de valer.
    edition: AtomicU32,
    /// Los decimales van con coma.
    comma: AtomicBool,
    /// Resultados de plantillas ya resueltos. Se vacía al cambiar de idioma.
    cache: Mutex<Option<HashMap<String, String>>>,
}
impl Active {
    const fn new() -> Self {
        Self {
            lang: AtomicU8::new(0),
            edition: AtomicU32::new(0),
            comma: AtomicBool::new(false),
            cache: Mutex::new(None),
        }
    }
}
const CACHE_LIMIT: usize = 4096;

#[cfg(not(test))]
fn active<T>(read: impl FnOnce(&Active) -> T) -> T {
    static ACTIVE: Active = Active::new();
    read(&ACTIVE)
}
/// En las pruebas cada hilo tiene el suyo: una que dibuja en alemán no cambia lo
/// que comprueban las demás.
#[cfg(test)]
fn active<T>(read: impl FnOnce(&Active) -> T) -> T {
    thread_local!(static ACTIVE: Active = const { Active::new() });
    ACTIVE.with(read)
}

pub fn current() -> Lang {
    let code = active(|now| now.lang.load(Ordering::Relaxed));
    Lang::from_code(code.into()).unwrap_or_default()
}
pub fn edition() -> u32 {
    active(|now| now.edition.load(Ordering::Relaxed))
}
pub fn set(lang: Lang) {
    active(|now| {
        now.lang.store(lang as u8, Ordering::Relaxed);
        now.comma.store(local::comma(lang), Ordering::Relaxed);
        now.edition.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut cache) = now.cache.lock() {
            *cache = None;
        }
    });
}

/// Preferencia guardada junto a los demás datos locales de la app.
const VALUE: windows::core::PCWSTR = w!("Idioma");

/// Carga el idioma guardado. Sin preferencia, usa el de Windows.
pub fn load() {
    file::load();
    let saved = crate::preferences::read(VALUE).and_then(Lang::from_code);
    set(saved.unwrap_or_else(|| like_windows(unsafe { GetUserDefaultUILanguage() })));
}
fn like_windows(id: u16) -> Lang {
    // Los diez bits bajos son el idioma y el resto, el país.
    let primary = id & 0x3ff;
    let known = INCLUDED.iter().find(|i| i.windows == primary);
    match known {
        Some(included) => included.lang,
        None if SPANISH_TOO.contains(&primary) => Lang::Es,
        None => COMMON,
    }
}
pub fn save(lang: Lang) -> bool {
    crate::preferences::write(VALUE, lang as u32)
}

/// Traduce un texto de la interfaz al idioma elegido.
pub fn tr(text: &str) -> Cow<'_, str> {
    let Some(catalog) = current().catalog() else {
        return Cow::Borrowed(text);
    };
    if let Some(found) = catalog.exact(text) {
        return Cow::Borrowed(found);
    }
    active(|now| {
        let Ok(mut cache) = now.cache.lock() else {
            return Cow::Borrowed(text);
        };
        let map = cache.get_or_insert_with(HashMap::new);
        if let Some(found) = map.get(text) {
            return Cow::Owned(found.clone());
        }
        let result = catalog.resolve(text, 8).unwrap_or_else(|| {
            #[cfg(test)]
            misses::note(text);
            text.to_string()
        });
        if map.len() >= CACHE_LIMIT {
            map.clear();
        }
        map.insert(text.to_string(), result.clone());
        Cow::Owned(result)
    })
}

/// Si la app tiene `text` traducido, sin cambiar el idioma activo.
#[cfg(test)]
pub fn known(text: &str) -> bool {
    Lang::De
        .catalog()
        .is_some_and(|catalog| catalog.exact(text).is_some())
}

/// Textos que llegaron a la pantalla sin traducción, para las pruebas. Como el
/// idioma, cada hilo lleva los suyos.
#[cfg(test)]
pub mod misses {
    use super::{catalog::is_number, current, units};
    use std::{cell::RefCell, collections::BTreeSet};
    thread_local!(static SEEN: RefCell<BTreeSet<String>> = RefCell::default());
    /// Cuenta también lo que parece un nombre propio: cuáles lo son lo sabe la
    /// prueba. Así no se escapa una palabra suelta de la app, como «Turbo».
    pub fn note(text: &str) {
        let text = text.trim();
        if !is_data(text) {
            SEEN.with_borrow_mut(|seen| seen.insert(text.to_string()));
        }
    }
    /// Cifras, letras sueltas («C:», «68 °C»), tamaños («3.0 GB»), rutas y archivos
    /// («sesion-03.tmp»).
    fn is_data(text: &str) -> bool {
        let size = |(n, unit): (&str, &str)| is_number(n) && units().contains(&unit);
        let extension = |(_, ext): (&str, &str)| {
            (2..=4).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric())
        };
        let word = |part: &str| part.chars().nth(1).is_some();
        !text.split(|c: char| !c.is_alphabetic()).any(word)
            || text.contains('\\')
            || text.split_once(' ').is_some_and(size)
            || text.rsplit_once('.').is_some_and(extension)
    }
    pub fn take() -> Vec<String> {
        SEEN.take().into_iter().collect()
    }
    /// Si un texto que se dibuja tal cual es de la app y se escribe de otra forma en
    /// el idioma elegido. Lo que no se encuentra es un dato y no cuenta como falta.
    pub fn skipped(text: &str) -> bool {
        let seen = SEEN.take();
        let found = current()
            .catalog()
            .and_then(|catalog| catalog.resolve(text, 8));
        SEEN.set(seen);
        found.is_some_and(|found| found != text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_text_is_repeated() {
        let mut seen = std::collections::HashSet::new();
        for source in sources() {
            assert!(seen.insert(source), "duplicado: {source}");
        }
    }

    /// Cada lista tiene las mismas secciones y líneas que la española: si falta o
    /// sobra una, las siguientes dirían otra cosa.
    #[test]
    fn every_list_matches_the_spanish_one() {
        let shape = |list: &'static str| -> Vec<Option<&'static str>> {
            list.lines()
                .filter(|line| !line.is_empty())
                .map(|line| line.starts_with('#').then_some(line))
                .collect()
        };
        for included in &INCLUDED {
            let (spanish, other) = (shape(INCLUDED[0].texts), shape(included.texts));
            let differs = spanish.iter().zip(&other).position(|(a, b)| a != b);
            assert_eq!(
                (differs, other.len()),
                (None, spanish.len()),
                "{}",
                included.tag
            );
            for (source, target) in sources().zip(lines(included.texts)) {
                assert!(
                    sound(source, target),
                    "{}: {source} → {target}",
                    included.tag
                );
            }
        }
    }

    /// En un idioma con otro alfabeto, un texto escrito solo con letras latinas es
    /// un nombre, una sigla o una unidad. Si no, se quedó sin traducir.
    #[test]
    fn other_alphabets_only_keep_names() {
        const NAMES: [&str; 18] = [
            "CPU",
            "GPU: {}",
            "RAM",
            "Memoria RAM",
            "Memoria RAM: {}",
            "Ctrl K",
            "Esc",
            "Windows",
            "Wi-Fi",
            "Resizable BAR",
            "Microsoft Store",
            "Windows Installer",
            "Hz",
            "{n} Hz",
            "{n} Mbps",
            "{n} Gbps",
            "ms",
            "{n} ms",
        ];
        for lang in [Lang::Ru, Lang::Zh, Lang::Ja, Lang::Ko] {
            for (source, target) in sources().zip(lines(lang.included().unwrap().texts)) {
                let fixed = target.replace("{n}", "");
                let mut letters = fixed.chars().filter(|c| c.is_alphabetic()).peekable();
                let own = letters.peek().is_none() || letters.any(|c| !c.is_ascii());
                assert!(
                    own || NAMES.contains(&source),
                    "{lang:?}: {source} → {target}"
                );
            }
        }
    }

    #[test]
    fn languages_have_their_own_code_and_windows_id() {
        for (i, a) in INCLUDED.iter().enumerate() {
            assert_eq!(Lang::from_code(a.lang as u32), Some(a.lang));
            for b in &INCLUDED[i + 1..] {
                assert!(a.lang as u8 != b.lang as u8 && a.windows != b.windows);
            }
        }
        // Alemán de Austria, catalán y un idioma que no está incluido.
        assert_eq!(like_windows(0x0c07), Lang::De);
        assert_eq!(like_windows(0x0403), Lang::Es);
        assert_eq!(like_windows(0x0436), COMMON);
    }

    #[test]
    fn composed_messages_are_translated_by_parts() {
        let checks = [
            ("Limpieza", "Bereinigung"),
            ("Hace 40 días", "Vor 40 Tagen"),
            (
                "Espacio liberado · 3.0 GB · 12 elementos",
                "Speicher freigegeben · 3.0 GB · 12 Elemente",
            ),
            (
                "2 de 4 · Windows rechazó el ajuste",
                "2 von 4 · Windows hat die Einstellung abgelehnt",
            ),
        ];
        let german = Lang::De.catalog().unwrap();
        for (source, target) in checks {
            assert_eq!(german.resolve(source, 8).as_deref(), Some(target));
        }
        assert!(german.resolve("grabación de partida.mp4", 8).is_none());
        assert!(Lang::Es.catalog().is_none());
    }
}
