//! Lectura mínima de los formatos de los lanzadores (VDF de Steam y JSON de
//! Epic y Riot). Solo extrae cadenas; nunca interpreta su contenido.

/// Cadenas entre comillas de una línea VDF: `"clave"  "valor"`.
fn quoted(line: &str) -> Vec<String> {
    let mut out = vec![];
    let mut chars = line.chars();
    while chars.by_ref().any(|c| c == '"') {
        let mut s = String::new();
        let mut closed = false;
        while let Some(c) = chars.next() {
            match c {
                '\\' => {
                    if let Some(n) = chars.next() {
                        s.push(n);
                    }
                }
                '"' => {
                    closed = true;
                    break;
                }
                _ => s.push(c),
            }
        }
        if !closed {
            break;
        }
        out.push(s);
    }
    out
}

/// Primer valor de `key` en un archivo VDF.
pub fn vdf_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let q = quoted(line);
        (q.len() == 2 && q[0].eq_ignore_ascii_case(key)).then(|| q[1].clone())
    })
}

/// Bibliotecas de `libraryfolders.vdf`.
pub fn vdf_paths(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let q = quoted(line);
            (q.len() == 2 && q[0] == "path").then(|| q[1].clone())
        })
        .collect()
}

/// Todas las cadenas de un JSON en orden, con los escapes resueltos.
pub fn json_strings(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut chars = text.chars();
    while chars.by_ref().any(|c| c == '"') {
        let mut s = String::new();
        while let Some(c) = chars.next() {
            match c {
                '\\' => match chars.next() {
                    Some('n') => s.push('\n'),
                    Some('t') => s.push('\t'),
                    Some('u') => {
                        let hex: String = chars.by_ref().take(4).collect();
                        if let Some(ch) =
                            u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
                        {
                            s.push(ch);
                        }
                    }
                    Some(other) => s.push(other),
                    None => break,
                },
                '"' => break,
                _ => s.push(c),
            }
        }
        out.push(s);
        if out.len() > 10_000 {
            break;
        }
    }
    out
}

/// Segundos desde 1970 de una fecha en hora universal, como
/// `2026-12-23T22:31:53.397+00:00`.
pub fn iso_seconds(text: &str) -> Option<u64> {
    fn fields(text: &str, separator: char) -> Option<[u64; 3]> {
        let parts: Option<Vec<_>> = text.split(separator).map(|n| n.parse().ok()).collect();
        parts?.try_into().ok()
    }
    let (date, time) = text.split_once('T')?;
    let time = time
        .strip_suffix("+00:00")
        .or_else(|| time.strip_suffix('Z'))?;
    let [year, month, day] = fields(date, '-')?;
    let [hour, minute, second] = fields(time.split('.').next()?, ':')?;
    let valid = (1970..=9999).contains(&year)
        && (1..=12).contains(&month)
        && (1..=31).contains(&day)
        && hour < 24
        && minute < 60
        && second <= 60;
    if !valid {
        return None;
    }
    // Con el año empezando en marzo, el 29 de febrero queda al final y los
    // días de cada mes siguen una fórmula. 719 468 son los días hasta 1970.
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = 365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day - 1;
    Some((days - 719_468) * 86_400 + hour * 3_600 + minute * 60 + second)
}

/// Valor de texto que sigue a la clave `key` (claves de primer nivel o únicas).
pub fn json_value(strings: &[String], key: &str) -> Option<String> {
    strings
        .windows(2)
        .find(|w| w[0] == key)
        .map(|w| w[1].clone())
}
