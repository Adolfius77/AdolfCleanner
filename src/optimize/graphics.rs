//! Preferencias globales de DirectX del usuario.
//! Windows guarda varias entradas `Nombre=valor;` en un solo texto. Solo se
//! cambia la entrada de juegos en ventana y se conservan las demás.
use super::{Failure, Result, Value};

const SWAP: &str = "SwapEffectUpgradeEnable";
/// Preferencia de GPU de una app: 0 automática, 1 ahorro, 2 alto rendimiento.
pub const GPU: &str = "GpuPreference";
/// Longitud máxima aceptada. Los textos reales tienen pocas decenas de letras.
pub const MAX_TEXT: usize = 1024;

fn entries(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.split(';')
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .map(|e| e.split_once('=').unwrap_or((e, "")))
}

/// Valor de una entrada. Un texto raro o una entrada repetida se rechazan.
pub fn get<'a>(text: Option<&'a str>, name: &str) -> Result<Option<&'a str>> {
    let Some(text) = text else {
        return Ok(None);
    };
    if text.len() > MAX_TEXT || text.chars().any(char::is_control) {
        return Err(Failure::Read);
    }
    let mut found = entries(text).filter(|(n, _)| n.trim() == name);
    let value = found.next().map(|(_, v)| v.trim());
    if found.next().is_some() {
        return Err(Failure::Read);
    }
    Ok(value)
}

/// Texto nuevo con una entrada cambiada o quitada. `None` significa borrar el valor.
pub fn set(text: Option<&str>, name: &str, value: Option<&str>) -> Result<Option<String>> {
    get(text, name)?;
    let mut out: String = entries(text.unwrap_or(""))
        .filter(|(n, _)| n.trim() != name)
        .map(|(n, v)| {
            if v.is_empty() {
                format!("{n};")
            } else {
                format!("{n}={v};")
            }
        })
        .collect();
    if let Some(v) = value {
        out.push_str(&format!("{name}={v};"));
    }
    Ok((!out.is_empty()).then_some(out))
}

/// Estado de la optimización de juegos en ventana.
pub fn windowed(text: Option<&str>) -> Result<Value> {
    match get(text, SWAP)? {
        None => Ok(Value::Default),
        Some("1") => Ok(Value::Flag(true)),
        Some("0") => Ok(Value::Flag(false)),
        Some(_) => Err(Failure::Read),
    }
}

/// Texto nuevo con la entrada de juegos en ventana cambiada.
pub fn with_windowed(text: Option<&str>, value: Value) -> Result<Option<String>> {
    windowed(text)?;
    match value {
        Value::Default => set(text, SWAP, None),
        Value::Flag(on) => set(text, SWAP, Some(if on { "1" } else { "0" })),
        _ => Err(Failure::Write),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_the_windowed_entry() {
        assert_eq!(windowed(None), Ok(Value::Default));
        assert_eq!(windowed(Some("AutoHDREnable=1;")), Ok(Value::Default));
        assert_eq!(
            windowed(Some("SwapEffectUpgradeEnable=0;")),
            Ok(Value::Flag(false))
        );
        assert_eq!(
            windowed(Some("AutoHDREnable=1; SwapEffectUpgradeEnable=1")),
            Ok(Value::Flag(true))
        );
        assert_eq!(
            windowed(Some("SwapEffectUpgradeEnable=2;")),
            Err(Failure::Read)
        );
        assert_eq!(
            windowed(Some("SwapEffectUpgradeEnable=1;SwapEffectUpgradeEnable=0;")),
            Err(Failure::Read)
        );
    }

    #[test]
    fn gpu_preference_entry() {
        assert_eq!(get(Some("GpuPreference=2;"), GPU), Ok(Some("2")));
        assert_eq!(get(Some("SwapEffectUpgradeEnable=1;"), GPU), Ok(None));
        assert_eq!(
            set(Some("SwapEffectUpgradeEnable=1;"), GPU, Some("2"))
                .unwrap()
                .as_deref(),
            Some("SwapEffectUpgradeEnable=1;GpuPreference=2;")
        );
        assert_eq!(set(Some("GpuPreference=2;"), GPU, None), Ok(None));
    }

    #[test]
    fn keeps_other_entries() {
        let text = Some("AutoHDREnable=1;SwapEffectUpgradeEnable=0;VRROptimizeEnable=0;");
        assert_eq!(
            with_windowed(text, Value::Flag(true)).unwrap().as_deref(),
            Some("AutoHDREnable=1;VRROptimizeEnable=0;SwapEffectUpgradeEnable=1;")
        );
        assert_eq!(
            with_windowed(text, Value::Default).unwrap().as_deref(),
            Some("AutoHDREnable=1;VRROptimizeEnable=0;")
        );
        assert_eq!(
            with_windowed(Some("SwapEffectUpgradeEnable=1;"), Value::Default),
            Ok(None)
        );
        assert_eq!(
            with_windowed(None, Value::Flag(true)).unwrap().as_deref(),
            Some("SwapEffectUpgradeEnable=1;")
        );
    }
}
