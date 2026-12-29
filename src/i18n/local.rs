//! Cifras, tamaños y fechas como se escriben en el idioma elegido: «3.0 GB» en
//! inglés, «3,0 GB» en alemán y «3,0 Go» en francés.
use super::{Lang, active, current};
use std::{
    fmt::Display,
    sync::{OnceLock, atomic::Ordering},
};
use windows::{
    Win32::{
        Foundation::SYSTEMTIME,
        Globalization::{
            DATE_SHORTDATE, ENUM_DATE_FORMATS_FLAGS, GetDateFormatEx, GetLocaleInfoEx,
            GetUserDefaultLocaleName, LOCALE_SDECIMAL, LOCALE_SMONTHDAY, LOCALE_STHOUSAND,
        },
    },
    core::{HSTRING, PCWSTR},
};

/// Año, mes y día.
pub type Date = (u32, u32, u32);

/// Región con la que se escriben las cifras y las fechas. España y México comparten
/// los textos pero no la coma, así que manda la de Windows si es del mismo idioma.
fn region(lang: Lang) -> &'static str {
    static WINDOWS: OnceLock<String> = OnceLock::new();
    let tag = lang.tag();
    // Las pruebas dan lo mismo en cualquier equipo.
    if cfg!(test) {
        return tag;
    }
    let windows = WINDOWS.get_or_init(|| {
        let mut name = [0u16; 85];
        let len = unsafe { GetUserDefaultLocaleName(&mut name) };
        let len = usize::try_from(len).map_or(0, |len| len.saturating_sub(1));
        String::from_utf16_lossy(&name[..len])
    });
    let language = |tag: &str| tag.split('-').next().unwrap_or("").to_lowercase();
    if language(windows) == language(tag) {
        windows
    } else {
        tag
    }
}

/// Si el idioma separa los decimales con una coma.
pub(super) fn comma(lang: Lang) -> bool {
    let mut mark = [0u16; 8];
    let region = HSTRING::from(region(lang));
    let len = unsafe { GetLocaleInfoEx(&region, LOCALE_SDECIMAL, Some(&mut mark)) };
    len > 1 && mark[0] == u16::from(b',')
}
/// Un número con decimales: `decimal(3.04, 1)` es «3.0» o «3,0».
pub fn decimal(value: impl Into<f64>, digits: usize) -> String {
    let text = format!("{:.digits$}", value.into());
    if active(|now| now.comma.load(Ordering::Relaxed)) {
        text.replace('.', ",")
    } else {
        text
    }
}

/// Un número entero con los miles separados: «512,334» en inglés, «512.334» en alemán.
pub fn whole(value: u64) -> String {
    let mut mark = [0u16; 8];
    let region = HSTRING::from(region(current()));
    let len = unsafe { GetLocaleInfoEx(&region, LOCALE_STHOUSAND, Some(&mut mark)) };
    let len = usize::try_from(len).map_or(0, |len| len.saturating_sub(1));
    let mark = String::from_utf16_lossy(&mark[..len]);
    let digits = value.to_string();
    let mut text = String::new();
    for (at, digit) in digits.char_indices() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            text += &mark;
        }
        text.push(digit);
    }
    text
}

/// Un porcentaje: «+36 %» en español, «+36%» en inglés y «+%36» en turco.
pub fn percent(value: impl Display) -> String {
    match current() {
        Lang::Es | Lang::Fr | Lang::De => format!("{value} %"),
        Lang::Tr => {
            let text = value.to_string();
            let number = text.trim_start_matches(['+', '-']);
            let sign = &text[..text.len() - number.len()];
            format!("{sign}%{number}")
        }
        _ => format!("{value}%"),
    }
}

/// Unidades de tamaño, de menor a mayor.
pub fn units() -> [&'static str; 5] {
    match current() {
        Lang::Fr => ["o", "Ko", "Mo", "Go", "To"],
        Lang::Ru => ["Б", "КБ", "МБ", "ГБ", "ТБ"],
        _ => ["B", "KB", "MB", "GB", "TB"],
    }
}

/// Fecha con uno de los estilos de Windows o, si no hay, con `order`.
fn written((year, month, day): Date, style: ENUM_DATE_FORMATS_FLAGS, order: PCWSTR) -> String {
    let when = SYSTEMTIME {
        wYear: year as u16,
        wMonth: month as u16,
        wDay: day as u16,
        ..Default::default()
    };
    let region = HSTRING::from(region(current()));
    let mut text = [0u16; 80];
    let len = unsafe { GetDateFormatEx(&region, style, Some(&when), order, Some(&mut text), None) };
    match usize::try_from(len) {
        Ok(len @ 2..) => String::from_utf16_lossy(&text[..len - 1]),
        _ => format!("{day:02}/{month:02}/{year}"),
    }
}
/// Fecha corta: «28/12/2026», «28.12.2026» o «12/28/2026».
pub fn date(date: Date) -> String {
    written(date, DATE_SHORTDATE, PCWSTR::null())
}
/// Día y mes: «28 de diciembre» o «December 28».
pub fn day(date: Date) -> String {
    let region = HSTRING::from(region(current()));
    let mut order = [0u16; 80];
    // Si no lo encuentra queda vacío y Windows pone la fecha corta.
    unsafe { GetLocaleInfoEx(&region, LOCALE_SMONTHDAY, Some(&mut order)) };
    let order = if order[0] == 0 {
        PCWSTR::null()
    } else {
        PCWSTR(order.as_ptr())
    };
    written(date, ENUM_DATE_FORMATS_FLAGS(0), order)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{i18n::set, monitor::size};

    #[test]
    fn numbers_and_dates_follow_the_language() {
        assert_eq!(decimal(3.04, 1), "3.0");
        assert_eq!(date((2026, 5, 3)), "03/05/2026");
        assert!(day((2026, 12, 28)).contains("28 de diciembre"));
        set(Lang::De);
        assert_eq!(decimal(16.66f32, 1), "16,7");
        assert_eq!(date((2026, 5, 3)), "03.05.2026");
        // Una fecha imposible se enseña tal cual en lugar de desaparecer.
        assert_eq!(date((2026, 13, 40)), "40/13/2026");
        set(Lang::Es);
    }

    #[test]
    fn thousands_and_percentages_follow_the_language() {
        let both = |lang| {
            set(lang);
            (whole(1_512_334), percent(-7), percent("+36"))
        };
        let expected = |whole: &str, less: &str, more: &str| {
            (whole.to_string(), less.to_string(), more.to_string())
        };
        assert_eq!(both(Lang::Es), expected("1,512,334", "-7 %", "+36 %"));
        assert_eq!(both(Lang::En), expected("1,512,334", "-7%", "+36%"));
        assert_eq!(both(Lang::De), expected("1.512.334", "-7 %", "+36 %"));
        assert_eq!(both(Lang::Tr), expected("1.512.334", "-%7", "+%36"));
        assert_eq!([whole(0), whole(999)], ["0", "999"]);
        // Con los miles separados sigue siendo un número para las traducciones.
        for lang in crate::i18n::choices() {
            set(lang);
            assert!(
                crate::i18n::catalog::is_number(&whole(1_512_334)),
                "{lang:?}"
            );
        }
        set(Lang::Es);
    }

    #[test]
    fn sizes_use_the_letters_of_each_language() {
        let sizes = |lang| {
            set(lang);
            [0, 1536, 3 << 30, 2048 << 40].map(size)
        };
        assert_eq!(sizes(Lang::Es), ["0 B", "1.5 KB", "3.0 GB", "2048 TB"]);
        assert_eq!(sizes(Lang::Fr), ["0 o", "1,5 Ko", "3,0 Go", "2048 To"]);
        assert_eq!(sizes(Lang::Ru), ["0 Б", "1,5 КБ", "3,0 ГБ", "2048 ТБ"]);
        set(Lang::Es);
    }
}
