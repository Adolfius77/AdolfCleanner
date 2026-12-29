//! Nota de «Salud del PC»: resume en una cifra de 0 a 100 lo que la app ya
//! sabe revisar y señala por dónde empezar. Solo lee; no cambia nada.
use crate::{
    i18n::percent,
    launcher::Destination,
    monitor::{Capacity, size},
    optimize::{Optimizer, Section, advice},
    process::App,
};

/// Espacio libre a partir del cual el disco del sistema va holgado.
const ROOMY: f32 = 20.;
/// Apps que pueden abrirse al iniciar sesión sin notarse.
const STARTUP_OK: usize = 3;

/// Lecturas que cuestan algo de tiempo; se toman en segundo plano.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Checks {
    /// Ajustes de «Optimizar todo» sin aplicar.
    pub pending: usize,
    /// Apps que se abren al iniciar sesión.
    pub startup: usize,
    /// Consejos de «Tu equipo» por revisar.
    pub suggestions: usize,
}
impl Checks {
    pub fn read(apps: &[App]) -> Self {
        use crate::optimize::startup::{self, Status};
        Self {
            pending: Optimizer::quick().map_or(0, |p| p.entries.len()),
            startup: startup::list()
                .iter()
                .filter(|e| e.status == Status::Automatic)
                .count(),
            suggestions: advice::Facts::read(apps)
                .hints()
                .iter()
                .filter(|h| h.level == advice::Level::Suggest)
                .count(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub title: &'static str,
    pub detail: String,
    pub score: u32,
    pub max: u32,
    pub route: Destination,
}
impl Part {
    pub fn full(&self) -> bool {
        self.score >= self.max
    }
}

pub fn parts(checks: Checks, disk: Option<Capacity>) -> [Part; 4] {
    let free = disk.map_or(100., |d| 100. - d.percent());
    let total = crate::optimize::QUICK.len();
    let pending = checks.pending.min(total);
    [
        Part {
            title: "Espacio en el disco del sistema",
            detail: disk.map_or_else(
                || "Sin datos del disco".into(),
                |d| {
                    format!(
                        "{} libres · {}",
                        size(d.free()),
                        percent(format_args!("{free:.0}"))
                    )
                },
            ),
            score: (35. * (free / ROOMY).min(1.)).round() as u32,
            max: 35,
            route: Destination::Drives,
        },
        Part {
            title: "Ajustes recomendados",
            detail: match pending {
                0 => "Todos aplicados".into(),
                n => format!("{n} sin aplicar"),
            },
            score: (30 * (total - pending) / total) as u32,
            max: 30,
            route: Destination::Quick,
        },
        Part {
            title: "Inicio automático",
            detail: match checks.startup {
                0 => "Ninguna app se abre al iniciar sesión".into(),
                1 => "1 app se abre al iniciar sesión".into(),
                n => format!("{n} apps se abren al iniciar sesión"),
            },
            score: 20u32.saturating_sub(4 * checks.startup.saturating_sub(STARTUP_OK) as u32),
            max: 20,
            route: Destination::Options(Section::Startup),
        },
        Part {
            title: "Consejos para tu equipo",
            detail: match checks.suggestions {
                0 => "Sin consejos pendientes".into(),
                1 => "1 consejo por revisar".into(),
                n => format!("{n} consejos por revisar"),
            },
            score: 15u32.saturating_sub(5 * checks.suggestions as u32),
            max: 15,
            route: Destination::Options(Section::Advice),
        },
    ]
}

pub fn score(parts: &[Part]) -> u32 {
    parts.iter().map(|p| p.score).sum::<u32>().min(100)
}

pub fn grade(score: u32) -> &'static str {
    match score {
        90.. => "Excelente",
        70.. => "Bien",
        50.. => "Mejorable",
        _ => "Necesita atención",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(free_percent: u64) -> Option<Capacity> {
        Some(Capacity {
            used: 100 - free_percent,
            total: 100,
        })
    }

    #[test]
    fn a_tidy_pc_scores_100() {
        let p = parts(Checks::default(), disk(40));
        assert_eq!(score(&p), 100);
        assert!(p.iter().all(Part::full));
        assert_eq!(grade(100), "Excelente");
    }

    #[test]
    fn each_problem_costs_points() {
        let checks = Checks {
            pending: 7,
            startup: 6,
            suggestions: 1,
        };
        let p = parts(checks, disk(5));
        assert_eq!(p.iter().map(|p| p.score).collect::<Vec<_>>(), [9, 0, 8, 10]);
        assert_eq!(grade(score(&p)), "Necesita atención");
    }
}
