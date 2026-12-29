//! Un cambio confirmado que se reparte entre varias partes de la app. Cada una
//! termina por su cuenta: la gráfica pide permiso de administrador y Windows no.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Windows,
    Driver,
    Games,
}
impl Part {
    fn label(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Driver => "Gráfica",
            Self::Games => "Juegos",
        }
    }
}

/// Partes que faltan por responder y lo que falló en las demás.
#[derive(Debug)]
pub struct Batch {
    waiting: Vec<Part>,
    problems: Vec<(Part, String)>,
}
impl Batch {
    /// Espera una respuesta de cada parte que tenga algo que hacer.
    pub fn new(parts: &[(Part, bool)]) -> Self {
        Self {
            waiting: parts
                .iter()
                .filter_map(|&(part, busy)| busy.then_some(part))
                .collect(),
            problems: vec![],
        }
    }
    pub fn waits(&self, part: Part) -> bool {
        self.waiting.contains(&part)
    }
    pub fn finished(&self) -> bool {
        self.waiting.is_empty()
    }
    /// Anota cómo terminó una parte. `true` si con ella termina el cambio.
    /// Una respuesta que no se esperaba es de otra página y no cuenta.
    pub fn answer(&mut self, part: Part, (ok, message): &(bool, String)) -> bool {
        if !self.waits(part) {
            return false;
        }
        self.waiting.retain(|p| *p != part);
        if !ok {
            self.problems.push((part, message.clone()));
        }
        self.finished()
    }
    pub fn problem(&self, part: Part) -> Option<&str> {
        let found = self.problems.iter().find(|(p, _)| *p == part);
        found.map(|(_, message)| message.as_str())
    }
    /// Todo lo que falló en una línea, o `None` si salió bien.
    pub fn problems(&self) -> Option<String> {
        let lines: Vec<_> = self
            .problems
            .iter()
            .map(|(part, message)| format!("{} · {message}", part.label()))
            .collect();
        (!lines.is_empty()).then(|| lines.join(" · "))
    }
}
