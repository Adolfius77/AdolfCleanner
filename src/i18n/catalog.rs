//! Búsqueda de una traducción. Primero se prueba el texto exacto y después las
//! plantillas con huecos `{}` (cualquier texto) o `{n}` (solo cifras), cuyo
//! contenido se traduce a su vez. Así un mensaje compuesto como
//! «Espacio liberado · 3 GB · 12 elementos» se traduce por partes.
use std::{borrow::Cow, collections::HashMap};

/// Un texto en español y su traducción.
pub type Pair = (&'static str, Cow<'static, str>);

pub struct Catalog {
    exact: HashMap<&'static str, Cow<'static, str>>,
    /// Plantillas ordenadas: primero las que tienen más texto fijo.
    templates: Vec<Template>,
}
struct Template {
    source: &'static str,
    /// Texto fijo antes, entre y después de los huecos.
    parts: Vec<&'static str>,
    /// Si cada hueco solo admite cifras.
    numeric: Vec<bool>,
    target: Cow<'static, str>,
}

/// Siguiente hueco de una plantilla: dónde empieza, cuánto ocupa y si es de cifras.
fn hole(text: &str) -> Option<(usize, usize, bool)> {
    match (text.find("{}"), text.find("{n}")) {
        (Some(any), Some(number)) if number < any => Some((number, 3, true)),
        (Some(any), _) => Some((any, 2, false)),
        (None, number) => number.map(|at| (at, 3, true)),
    }
}
/// Texto fijo de una plantilla y clase de cada hueco: si es de cifras.
fn split(source: &str) -> (Vec<&str>, Vec<bool>) {
    let (mut parts, mut numeric, mut rest) = (vec![], vec![], source);
    while let Some((at, len, digits)) = hole(rest) {
        parts.push(&rest[..at]);
        numeric.push(digits);
        rest = &rest[at + len..];
    }
    parts.push(rest);
    (parts, numeric)
}
impl Template {
    fn parse(source: &'static str, target: Cow<'static, str>) -> Self {
        let (parts, numeric) = split(source);
        Self {
            source,
            parts,
            numeric,
            target,
        }
    }
    fn fixed(&self) -> usize {
        self.parts.iter().map(|part| part.len()).sum()
    }
    /// Contenido de cada hueco si `text` encaja en la plantilla.
    fn holes<'a>(&self, text: &'a str) -> Option<Vec<&'a str>> {
        let holes = capture(&self.parts, text)?;
        let fits = |(hole, &numeric): (&&str, &bool)| !numeric || is_number(hole);
        holes.iter().zip(&self.numeric).all(fits).then_some(holes)
    }
}
/// Lo que separa los miles y los decimales en algún idioma. Los espacios son fijos.
const MARKS: [char; 7] = ['.', ',', '\'', '’', '٬', '\u{a0}', '\u{202f}'];
pub(super) fn is_number(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || MARKS.contains(&c))
}

impl Catalog {
    pub fn new(pairs: impl IntoIterator<Item = Pair>) -> Self {
        let (mut exact, mut templates) = (HashMap::new(), vec![]);
        for (source, target) in pairs {
            if hole(source).is_some() {
                templates.push(Template::parse(source, target));
            } else {
                exact.insert(source, target);
            }
        }
        templates.sort_by_key(|t| std::cmp::Reverse(t.fixed()));
        Self { exact, templates }
    }
    pub fn exact(&self, text: &str) -> Option<&str> {
        self.exact.get(text).map(Cow::as_ref)
    }
    /// Traducción guardada para un texto de la app, también si es una plantilla.
    pub fn target(&self, source: &str) -> Option<&str> {
        let same = |template: &&Template| template.source == source;
        self.exact(source)
            .or_else(|| Some(self.templates.iter().find(same)?.target.as_ref()))
    }
    /// Traducción de `text`, o `None` si no es un texto de la app.
    pub fn resolve(&self, text: &str, depth: u8) -> Option<String> {
        if let Some(found) = self.exact(text) {
            return Some(found.to_string());
        }
        // Cada línea es un mensaje independiente.
        if text.contains('\n') {
            let lines: Vec<String> = text
                .split('\n')
                .map(|line| self.part(line, depth))
                .collect();
            return Some(lines.join("\n"));
        }
        // Los espacios alrededor se conservan y no forman parte de la clave.
        let core = text.trim();
        if core.len() != text.len() {
            let at = text.find(core).unwrap_or(0);
            let inner = self.resolve(core, depth)?;
            let (before, after) = (&text[..at], &text[at + core.len()..]);
            return Some(format!("{before}{inner}{after}"));
        }
        if depth == 0 || text.len() < 3 {
            return None;
        }
        self.templates.iter().find_map(|template| {
            let values: Vec<String> = template
                .holes(text)?
                .into_iter()
                .map(|hole| self.part(hole, depth - 1))
                .collect();
            Some(fill(&template.target, &template.numeric, &values))
        })
    }
    /// Traduce una parte de un mensaje o la deja como está: puede ser un nombre.
    fn part(&self, text: &str, depth: u8) -> String {
        self.resolve(text, depth).unwrap_or_else(|| {
            #[cfg(test)]
            super::misses::note(text);
            text.to_string()
        })
    }
}

/// Huecos de `text` según las partes fijas de una plantilla. Cada hueco toma
/// lo mínimo hasta la siguiente parte fija y nunca queda vacío.
fn capture<'a>(parts: &[&str], text: &'a str) -> Option<Vec<&'a str>> {
    let (first, rest) = parts.split_first()?;
    let (last, middle) = rest.split_last()?;
    let mut body = text.strip_prefix(first)?.strip_suffix(last)?;
    let mut out = vec![];
    for part in middle {
        // Se busca desde el segundo carácter para que el hueco no quede vacío.
        let skip = body.chars().next()?.len_utf8();
        let at = body[skip..].find(part)? + skip;
        out.push(&body[..at]);
        body = &body[at + part.len()..];
    }
    if body.is_empty() {
        return None;
    }
    out.push(body);
    Some(out)
}

/// Trozos de una traducción: texto fijo, o el hueco que va en ese lugar.
enum Piece<'a> {
    Text(&'a str),
    Hole(usize),
}
/// Un hueco sin número toma el siguiente valor de su clase, `{}` o `{n}`. Así
/// quien traduce puede cambiar el orden sin numerarlos: «{n} dosyada {}» vale
/// para «{} en {n} archivos». Si escribió todos igual, van en el orden original.
fn pieces<'a>(target: &'a str, numeric: &[bool]) -> Vec<Piece<'a>> {
    let (mut texts, mut names, mut rest) = (vec![], vec![], target);
    while let Some((before, after)) = rest.split_once('{') {
        let Some((name, tail)) = after.split_once('}') else {
            break;
        };
        texts.push(before);
        names.push(name);
        rest = tail;
    }
    let of = |digits: bool| (0..numeric.len()).filter(move |&i| numeric[i] == digits);
    let written = |name: &str| names.iter().filter(|&&other| other == name).count();
    let by_kind = written("n") == of(true).count() && written("") == of(false).count();
    let (mut digits, mut any, mut all) = (of(true), of(false), 0..);
    let mut index = |name: &str| match name.parse() {
        Ok(number) => Some(number),
        Err(_) if by_kind && name == "n" => digits.next(),
        Err(_) if by_kind => any.next(),
        Err(_) => all.next(),
    };
    let mut out = vec![];
    for (text, name) in texts.into_iter().zip(&names) {
        out.push(Piece::Text(text));
        out.extend(index(name).map(Piece::Hole));
    }
    out.push(Piece::Text(rest));
    out
}
fn fill(target: &str, numeric: &[bool], values: &[String]) -> String {
    let text = |piece| match piece {
        Piece::Text(text) => text,
        Piece::Hole(i) => values.get(i).map_or("", String::as_str),
    };
    pieces(target, numeric).into_iter().map(text).collect()
}

/// Una traducción tiene los mismos huecos que el original, cada uno una vez, y
/// nada que pueda descolocar la pantalla. Vale para las incluidas y para las que
/// añade el usuario.
pub fn sound(source: &str, target: &str) -> bool {
    let length = target.chars().count();
    if target.trim().is_empty() || length > 40 + 4 * source.chars().count() {
        return false;
    }
    if target.chars().any(|c| c.is_control() || reorders(c)) {
        return false;
    }
    let (_, numeric) = split(source);
    let mut holes: Vec<usize> = pieces(target, &numeric)
        .iter()
        .filter_map(|piece| match piece {
            Piece::Hole(i) => Some(*i),
            Piece::Text(_) => None,
        })
        .collect();
    holes.sort_unstable();
    holes.into_iter().eq(0..numeric.len())
}
/// Marcas invisibles que cambian el orden del texto: servirían para que un botón
/// diga algo distinto de lo que hace.
fn reorders(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_capture_and_reorder() {
        let t = Template::parse("{n} de {} y {n}", "".into());
        assert_eq!(
            (t.parts.clone(), t.numeric.clone()),
            (vec!["", " de ", " y ", ""], vec![true, false, true])
        );
        let parts: Vec<&str> = "{} · {}".split("{}").collect();
        assert_eq!(capture(&parts, "A · B · C"), Some(vec!["A", "B · C"]));
        assert_eq!(capture(&parts, " · B"), None);
        let fill = |target| fill(target, &[false, true], &["a".into(), "2".into()]);
        assert_eq!(fill("{1} vor {0}"), "2 vor a");
        assert_eq!(fill("{} und {n}"), "a und 2");
        // Cambiado de orden sin números, y con todos los huecos iguales.
        assert_eq!(fill("{n} dosyada {}"), "2 dosyada a");
        assert_eq!(fill("{} in {}"), "a in 2");
        assert_eq!(fill("sin cerrar {"), "sin cerrar {");
    }

    #[test]
    fn a_translation_keeps_the_holes() {
        assert!(sound("{n} de {}", "{} von {n}") && sound("{n} de {}", "{1}: {0}"));
        assert!(!sound("{n} de {}", "{} von") && !sound("Listo", "Fertig {}"));
        assert!(!sound("{} y {}", "{0} und {0}") && !sound("Listo", "  "));
        assert!(sound("{} en {n} archivos", "{n} dosyada {}"));
        assert!(!sound("{} en {n} archivos", "{n} dosyada") && !sound("{}", "{n} {}"));
        assert!(!sound("Listo", "Fer\ntig") && !sound("Eliminar", "\u{202e}ratiuq"));
        assert!(!sound("Listo", &"x".repeat(200)));
    }
}
