//! Lectores acotados de los formatos de configuración. Nunca reconstruyen el
//! archivo: solo dicen dónde empieza y acaba cada valor.
use super::catalog::Syntax;
use std::ops::Range;

/// Un ajuste encontrado en el archivo. `value` es su posición exacta.
#[derive(Debug, PartialEq)]
pub struct Entry<'a> {
    pub section: &'a str,
    pub key: &'a str,
    pub value: Range<usize>,
}

/// `None` si el archivo tiene datos binarios. Un cierre con bytes nulos después
/// del último texto es normal: así termina Apex su archivo.
pub fn entries(text: &str, syntax: Syntax) -> Option<Vec<Entry<'_>>> {
    let text = text.trim_end_matches(|c: char| c == '\0' || c.is_whitespace());
    if text.contains('\0') {
        return None;
    }
    let mut found = vec![];
    let mut section = "";
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let trimmed = line.trim_start_matches('\u{feff}').trim();
        if syntax == Syntax::Ini
            && let Some(name) = trimmed.strip_prefix('[')
        {
            section = name.trim_end_matches(']').trim();
            // Una sección vacía sigue contando para detectar duplicados.
            found.push(Entry {
                section,
                key: "",
                value: start..start,
            });
            continue;
        }
        let Some((key, value)) = (match syntax {
            Syntax::Ini => pair(line, '=', &[';', '#']),
            Syntax::Colon => pair(line, ':', &[]),
            Syntax::Quoted => quoted(line),
            Syntax::Xml => element(line),
            Syntax::Attribute => attribute(line),
        }) else {
            continue;
        };
        found.push(Entry {
            section,
            key,
            value: start + value.start..start + value.end,
        });
    }
    Some(found)
}

/// `clave<separador>valor`, sin comentarios al final.
fn pair<'a>(line: &'a str, separator: char, comments: &[char]) -> Option<(&'a str, Range<usize>)> {
    let (left, right) = line.split_once(separator)?;
    let raw = right.split(comments).next()?;
    let at = left.len() + separator.len_utf8() + raw.len() - raw.trim_start().len();
    Some((left.trim(), at..at + raw.trim().len()))
}

/// `"clave"  "valor"` en una sola línea.
fn quoted(line: &str) -> Option<(&str, Range<usize>)> {
    let mut marks = line.match_indices('"').map(|(i, _)| i);
    let (a, b, c, d) = (marks.next()?, marks.next()?, marks.next()?, marks.next()?);
    let clean =
        marks.next().is_none() && line[..a].trim().is_empty() && line[b + 1..c].trim().is_empty();
    clean.then(|| (&line[a + 1..b], c + 1..d))
}

/// `<tipo name="clave">valor</tipo>` en una sola línea.
fn element(line: &str) -> Option<(&str, Range<usize>)> {
    const NAME: &str = " name=\"";
    let key = line.find(NAME)? + NAME.len();
    let end = key + line[key..].find('"')?;
    let value = end + line[end..].strip_prefix("\">").map(|_| 2)?;
    let close = value + line[value..].find("</")?;
    Some((&line[key..end], value..close))
}

/// `<clave value="valor" />` o `<clave value="valor"></clave>` en una línea.
fn attribute(line: &str) -> Option<(&str, Range<usize>)> {
    const VALUE: &str = " value=\"";
    let key = line.find('<')? + 1;
    let end = key + line[key..].find(VALUE)?;
    let value = end + VALUE.len();
    let close = value + line[value..].find('"')?;
    let name = &line[key..end];
    name.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        .then_some((name, value..close))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str, syntax: Syntax) -> Vec<(String, String, String)> {
        entries(text, syntax)
            .unwrap()
            .into_iter()
            .filter(|e| !e.key.is_empty())
            .map(|e| {
                (
                    e.section.into(),
                    e.key.into(),
                    text[e.value.clone()].to_string(),
                )
            })
            .collect()
    }
    fn one(section: &str, key: &str, value: &str) -> (String, String, String) {
        (section.into(), key.into(), value.into())
    }

    #[test]
    fn every_format_points_to_the_exact_value() {
        assert_eq!(
            read(
                "\u{feff}[Performance]\r\nShadowQuality = 4  ; nota\r\n\r\n[Voice]\r\nVol=ñ1\r\n",
                Syntax::Ini
            ),
            [
                one("Performance", "ShadowQuality", "4"),
                one("Voice", "Vol", "ñ1")
            ]
        );
        assert_eq!(
            read(
                "renderClouds:\"true\"\nkey_key.jump:key.keyboard.space\nlastServer:\n",
                Syntax::Colon
            ),
            [
                one("", "renderClouds", "\"true\""),
                one("", "key_key.jump", "key.keyboard.space"),
                one("", "lastServer", "")
            ]
        );
        assert_eq!(
            read(
                "\"video.cfg\"\n{\n\t\"setting.mat_vsync\"\t\t\"0\"\n}\n",
                Syntax::Quoted
            ),
            [one("", "setting.mat_vsync", "0")]
        );
        assert_eq!(
            read(
                "<Item class=\"UserGameSettings\">\n\t<int name=\"FramerateCap\">-1</int>\n</Item>",
                Syntax::Xml
            ),
            [one("", "FramerateCap", "-1")]
        );
        assert_eq!(
            read(
                "<Settings>\n  <version value=\"27\" />\n  <PostFX value=\"3\"></PostFX>\n</Settings>",
                Syntax::Attribute
            ),
            [one("", "version", "27"), one("", "PostFX", "3")]
        );
    }

    #[test]
    fn odd_lines_are_ignored() {
        assert!(entries("a\0b", Syntax::Ini).is_none());
        for line in [
            "\"a\" \"b\" \"c\"",
            "x \"a\" \"b\"",
            "\"a\" x \"b\"",
            "\"a\"",
        ] {
            assert!(read(line, Syntax::Quoted).is_empty(), "{line}");
        }
        for line in ["<int name=\"a\"/>", "<int name=\"a>1</int>", "<int>1</int>"] {
            assert!(read(line, Syntax::Xml).is_empty(), "{line}");
        }
        for line in [
            "<PostFX/>",
            "<PostFX value=\"3>",
            "<a b=\"1\" value=\"3\"/>",
        ] {
            assert!(read(line, Syntax::Attribute).is_empty(), "{line}");
        }
    }
}
