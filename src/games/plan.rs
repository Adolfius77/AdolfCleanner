//! Qué cambiar y cómo deshacerlo. Nunca se serializa el archivo entero: solo se
//! reemplazan los valores revisados en la vista previa.
use super::{
    Preset,
    catalog::{Field, Profile, Syntax},
    format::entries,
};
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub struct Value {
    field: &'static Field,
    pub text: String,
    span: Range<usize>,
}
impl Value {
    fn weight(&self) -> f64 {
        // `parse` solo guarda valores con un peso conocido.
        self.field.kind.weight(&self.text).unwrap_or_default()
    }
    /// Valor que propone un perfil, si alivia al equipo respecto al actual.
    fn target(&self, preset: Preset) -> Option<&'static str> {
        let to = self.field.goal(preset)?;
        (self.weight() > self.field.kind.weight(to)?).then_some(to)
    }
    /// Cómo está este ajuste para un perfil. `None` si el perfil no lo mira.
    pub fn fact(&self, preset: Preset) -> Option<Fact> {
        self.field.goal(preset)?;
        Some(Fact {
            label: self.field.label,
            value: self.field.kind.display(&self.text),
            pending: self.target(preset).is_some(),
        })
    }
}

/// Un ajuste del juego tal como está ahora.
#[derive(Clone, Debug, PartialEq)]
pub struct Fact {
    pub label: &'static str,
    pub value: String,
    /// Conviene cambiarlo.
    pub pending: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub value: Value,
    pub to: String,
}
impl Change {
    pub fn label(&self) -> &'static str {
        self.value.field.label
    }
    pub fn display(&self, text: &str) -> String {
        self.value.field.kind.display(text)
    }
}

/// Ajustes conocidos del archivo. Una clave o una sección repetidas lo
/// invalidan entero, porque no se sabe cuál usa el juego. Un valor que no se
/// reconoce simplemente no se toca.
pub fn parse(profile: &Profile, text: &str) -> Option<Vec<Value>> {
    let mut values: Vec<Value> = vec![];
    let mut seen: Vec<(&str, &str)> = vec![];
    for entry in entries(text, profile.syntax)? {
        let section = profile
            .fields
            .iter()
            .any(|f| f.section.eq_ignore_ascii_case(entry.section));
        let field = profile.fields.iter().find(|f| {
            f.section.eq_ignore_ascii_case(entry.section) && f.key.eq_ignore_ascii_case(entry.key)
        });
        if field.is_none() && !(entry.key.is_empty() && section) {
            continue;
        }
        let repeated = seen.iter().any(|(s, k)| {
            s.eq_ignore_ascii_case(entry.section) && k.eq_ignore_ascii_case(entry.key)
        });
        if repeated {
            return None;
        }
        seen.push((entry.section, entry.key));
        let raw = &text[entry.value.clone()];
        if let Some(field) = field
            && field.kind.weight(raw).is_some()
        {
            values.push(Value {
                field,
                text: raw.into(),
                span: entry.value,
            });
        }
    }
    debug_assert!(profile.syntax == Syntax::Ini || seen.iter().all(|(s, _)| s.is_empty()));
    (!values.is_empty()).then_some(values)
}

/// Solo se proponen valores que alivian al equipo respecto al actual.
pub fn targets(values: &[Value], preset: Preset) -> Vec<(&Value, &'static str)> {
    let found: Vec<_> = values
        .iter()
        .filter_map(|v| Some((v, v.target(preset)?)))
        .collect();
    if found.iter().all(|(v, _)| v.field.follows) {
        return vec![];
    }
    found
}
pub fn plan(values: &[Value], preset: Preset) -> Vec<Change> {
    targets(values, preset)
        .into_iter()
        .map(|(v, to)| Change {
            value: v.clone(),
            to: to.into(),
        })
        .collect()
}

const HEADER: &str = "AdolfCleanner/Graphics/1";
pub fn encode(changes: &[Change]) -> String {
    let mut out = format!("{HEADER}\n");
    for c in changes {
        out.push_str(&format!(
            "{} {} {}\n",
            c.value.field.key, c.value.text, c.to
        ));
    }
    out
}

/// El respaldo no contiene rutas, comandos ni datos de otras secciones.
/// Se admiten únicamente cambios que podría producir uno de los dos perfiles.
pub fn undo(profile: &Profile, values: &[Value], backup: &str) -> Option<(Vec<Change>, bool)> {
    let mut lines = backup.lines();
    if lines.next() != Some(HEADER) {
        return None;
    }
    let mut conflict = false;
    let mut result: Vec<Change> = vec![];
    let mut fits = [Preset::Balanced, Preset::Fast].to_vec();
    for line in lines {
        let mut parts = line.split(' ');
        let (name, old, applied) = (parts.next()?, parts.next()?, parts.next()?);
        let field = profile.fields.iter().find(|f| f.key == name)?;
        if parts.next().is_some() || result.iter().any(|c| c.value.field == field) {
            return None;
        }
        fits.retain(|&p| field.goal(p) == Some(applied));
        let original = field.kind.weight(old)?;
        let lowered = field.kind.weight(applied)?;
        if fits.is_empty() || original <= lowered {
            return None;
        }
        let v = values.iter().find(|v| v.field == field)?;
        conflict |= v.weight() != lowered && v.weight() != original;
        result.push(Change {
            value: v.clone(),
            to: old.into(),
        });
    }
    (!result.is_empty()).then_some((result, conflict))
}

pub fn edit(mut text: String, changes: &[Change]) -> Option<String> {
    let mut order: Vec<_> = changes.iter().collect();
    order.sort_by_key(|c| std::cmp::Reverse(c.value.span.start));
    for c in order {
        let span = c.value.span.clone();
        if text.get(span.clone())? != c.value.text {
            return None;
        }
        text.replace_range(span, &c.to);
    }
    Some(text)
}
