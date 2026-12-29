//! Dónde está el logo de una app cuando su instalación no lo dice: el
//! ejecutable principal de su carpeta o la imagen que indica la Microsoft
//! Store. Solo se leen nombres de archivos; nada se abre ni se ejecuta.
use std::path::{Path, PathBuf};

/// Ejecutables auxiliares que suelen acompañar al programa principal.
const HELPERS: [&str; 16] = [
    "unins",
    "uninst",
    "setup",
    "install",
    "update",
    "crash",
    "report",
    "helper",
    "redist",
    "vc_",
    "dxsetup",
    "elevat",
    "service",
    "cef",
    "dotnet",
    "anticheat",
];
/// Archivos revisados como máximo en total, para no recorrer discos enteros.
const BUDGET: usize = 600;

/// Letras y números en minúsculas, para comparar nombres sin espacios.
fn plain(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Puntuación de un ejecutable para `name`: mejor si su nombre coincide.
fn score(stem: &str, name: &str, bytes: u64) -> Option<u64> {
    let lower = stem.to_lowercase();
    if HELPERS.iter().any(|h| lower.contains(h)) {
        return None;
    }
    // Coincide el nombre entero o una de sus palabras largas («studio64»
    // para «Android Studio»).
    let words = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(plain)
        .filter(|w| w.len() >= 4)
        .any(|w| plain(stem).contains(&w));
    let (stem, name) = (plain(stem), plain(name));
    let matches = words || (stem.len() >= 3 && (name.contains(&stem) || stem.contains(&name)));
    let launcher = lower.contains("launcher");
    Some(u64::from(matches) * 1000 + u64::from(!launcher) * 100 + (bytes >> 20).min(99))
}

/// Ejecutable principal de `dir`, mirando hasta `depth` niveles de carpetas.
pub fn main_exe(dir: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    let mut best: Option<(u64, PathBuf)> = None;
    let mut level = vec![dir.to_path_buf()];
    let mut seen = 0;
    for _ in 0..=depth {
        let mut next = vec![];
        for folder in level {
            let Ok(entries) = std::fs::read_dir(&folder) else {
                continue;
            };
            for entry in entries.flatten() {
                seen += 1;
                if seen > BUDGET {
                    return best.map(|b| b.1);
                }
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                let path = entry.path();
                if kind.is_dir() {
                    next.push(path);
                    continue;
                }
                let is_exe = path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
                if !kind.is_file() || !is_exe {
                    continue;
                }
                let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned());
                let bytes = entry.metadata().map_or(0, |m| m.len());
                if let Some(points) = stem.and_then(|s| score(&s, name, bytes))
                    && best.as_ref().is_none_or(|b| points > b.0)
                {
                    best = Some((points, path));
                }
            }
        }
        // Un nombre coincidente en un nivel basta: no hace falta bajar más.
        if best.as_ref().is_some_and(|b| b.0 >= 1000) {
            break;
        }
        level = next;
    }
    best.map(|b| b.1)
}

/// Ruta local de un enlace `file:///C:/...`, con los `%20` resueltos.
pub fn file_uri(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file:///")?;
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(if bytes[i] == b'/' { b'\\' } else { bytes[i] });
            i += 1;
        }
    }
    let path = String::from_utf8(out).ok()?;
    let b = path.as_bytes();
    (b.len() > 3
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && b[2] == b'\\'
        && !path.contains(".."))
    .then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers_lose_to_the_named_program() {
        let main = score("Terraria", "Terraria", 30 << 20).unwrap();
        let other = score("TerrariaServer", "Terraria", 40 << 20).unwrap();
        assert!(main >= 1000 && other >= 1000);
        assert!(score("unins000", "Terraria", 1 << 20).is_none());
        assert!(score("CrashReporter", "Terraria", 1 << 20).is_none());
        assert!(score("studio64", "Android Studio", 1 << 20).unwrap() >= 1000);
        assert!(score("profiler", "Android Studio", 9 << 20).unwrap() < 1000);
        assert!(
            score("game", "Foo", 50 << 20).unwrap() > score("launcher", "Foo", 60 << 20).unwrap()
        );
    }

    #[test]
    fn store_logo_links_become_local_paths() {
        assert_eq!(
            file_uri("file:///C:/Program%20Files/WindowsApps/App/Assets/Logo.scale-125.png")
                .as_deref(),
            Some(r"C:\Program Files\WindowsApps\App\Assets\Logo.scale-125.png")
        );
        assert_eq!(file_uri("ms-appx:///Assets/Logo.png"), None);
        assert_eq!(file_uri("file:///C:/a/../b.png"), None);
        assert_eq!(file_uri("file:///C:/bad%2"), None);
    }
}
