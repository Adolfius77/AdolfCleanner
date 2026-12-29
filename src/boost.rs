//! Plan para ganar FPS en este equipo: ordena lo que se puede mejorar, de más a
//! menos ganancia esperada. Aquí solo se decide. Cada paso abre la parte de la
//! app que ya sabe hacerlo, con su revisión y su forma de deshacerlo.
use crate::{
    disk::explorer::Notify,
    fps::Screen,
    launcher::Destination,
    optimize::{
        Section,
        advice::{Act, Facts, Hint, Kind as Topic, Level},
    },
    process::App,
    state::{Command, Page},
    turbo::{Turbo, catalog::Risk},
};
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Power,
    /// Algo del montaje del equipo que se arregla en la BIOS o con un cable.
    Hardware,
    Refresh,
    Screen,
    Driver,
    Games,
    Turbo,
    Lag,
    Auto,
    Updates,
    Repair,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub kind: Kind,
    pub title: &'static str,
    pub detail: String,
    pub gain: String,
    pub button: &'static str,
    pub command: Command,
    pub done: bool,
}

/// Lecturas del equipo que solo hace falta repetir al pedirlo.
#[derive(Default)]
pub struct Boost {
    pub facts: Option<Facts>,
    pub screen: Option<Screen>,
    job: Option<Receiver<(Facts, Option<Screen>)>>,
}
impl Boost {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    pub fn refresh(&mut self, apps: &[App], notify: Notify) {
        // Las pruebas usan un equipo de ejemplo.
        if self.busy() || cfg!(test) {
            return;
        }
        let apps = apps.to_vec();
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send((Facts::read(&apps), Screen::read()));
            if let Some(wake) = notify {
                wake();
            }
        });
    }
    pub fn poll(&mut self) -> bool {
        let Some(job) = &self.job else {
            return false;
        };
        match job.try_recv() {
            Ok((facts, screen)) => {
                self.facts = Some(facts);
                self.screen = screen;
            }
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {}
        }
        self.job = None;
        true
    }
}

/// Todo lo que influye en el plan.
pub struct Sources<'a> {
    pub facts: &'a Facts,
    pub screen: Option<&'a Screen>,
    /// Juegos con margen y juegos que ya tienen su perfil.
    pub games: (usize, usize),
    pub turbo: &'a Turbo,
    /// Ajustes de Latencia que faltan y los que ya están, si se han leído.
    pub lag: Option<(usize, usize)>,
    /// «Jugar a 1080p» y «Perfil FPS automático» están activados.
    pub hd: bool,
    pub auto: bool,
}

/// Pasos para este equipo: primero los pendientes, de más a menos ganancia. Lo
/// que no le afecta no aparece.
pub fn steps(s: &Sources) -> Vec<Step> {
    let mut out = vec![];
    let hints = s.facts.hints();
    let hint = |topic| {
        hints
            .iter()
            .find(|h: &&Hint| h.kind == topic && h.level == Level::Suggest)
    };
    if let Some(h) = hint(Topic::Battery) {
        out.push(Step {
            kind: Kind::Power,
            title: h.title,
            detail: h.detail.clone(),
            gain: "Toda la potencia".into(),
            button: "Actualizar",
            command: Command::Refresh,
            done: false,
        });
    }
    if let Some(h) = hint(Topic::Port) {
        out.push(by_hand(h, "Muchos más FPS"));
    }
    if let Some(h) = hint(Topic::Refresh) {
        out.push(external(Kind::Refresh, h, "Más fluidez"));
    }
    if let Some((mode, hd)) = s.screen.and_then(|v| Some((v.mode, v.offer?)))
        && (s.hd || s.facts.entry_level())
    {
        out.push(Step {
            kind: Kind::Screen,
            title: "Juega a 1080p",
            detail: format!(
                "Tu pantalla usa {} × {}. Al pulsar Jugar pasa a 1080p y vuelve al cerrar el juego.",
                mode.width, mode.height
            ),
            gain: format!("Hasta +{} % de FPS", mode.boost(hd)),
            button: "Activar",
            command: Command::PlayHd,
            done: s.hd,
        });
    }
    if let Some(h) = hint(Topic::Driver) {
        let gain = if s.facts.slowed() {
            "Corrige un fallo de Windows"
        } else {
            "Según el juego"
        };
        out.push(external(Kind::Driver, h, gain));
    }
    for (topic, gain) in [
        (Topic::Lanes, "Más FPS y menos tirones"),
        (Topic::Channel, "Más FPS y menos tirones"),
        (Topic::Speed, "Mejores FPS mínimos"),
        (Topic::Bar, "Más FPS"),
    ] {
        out.extend(hint(topic).map(|h| by_hand(h, gain)));
    }
    let (ready, saved) = s.games;
    if ready + saved > 0 {
        out.push(Step {
            kind: Kind::Games,
            title: "Gráficos de tus juegos",
            detail: match ready {
                0 if saved == 1 => "1 juego con perfil. Puedes restaurarlo cuando quieras.".into(),
                0 => format!("{saved} juegos con perfil. Puedes restaurarlos cuando quieras."),
                1 => "1 juego tiene margen. Antes de cambiarlo se guarda su configuración.".into(),
                n => format!(
                    "{n} juegos tienen margen. Antes de cambiarlos se guarda su configuración."
                ),
            },
            gain: "Más FPS con menos detalle".into(),
            button: "Ver juegos",
            command: Command::Go(Page::Graphics),
            done: ready == 0,
        });
    }
    let (safe, on) = (s.turbo.ready(Risk::Safe), s.turbo.active(Risk::Safe));
    if safe + on > 0 {
        out.push(Step {
            kind: Kind::Turbo,
            title: "Turbo seguro",
            detail: match safe {
                0 if on == 1 => "1 ajuste activo en Windows o en el controlador.".into(),
                0 => format!("{on} ajustes activos en Windows y en el controlador."),
                1 => "1 ajuste listo. Se guarda el valor anterior para deshacerlo.".into(),
                n => format!("{n} ajustes listos. Se guarda el valor anterior para deshacerlos."),
            },
            gain: "Menos tirones y retraso".into(),
            button: "Ver ajustes",
            command: Command::TurboTab(Some(Risk::Safe)),
            done: safe == 0,
        });
    }
    if let Some((slow, _)) = s.lag {
        out.push(Step {
            kind: Kind::Lag,
            title: "Latencia",
            detail: match slow {
                0 => "Windows, la gráfica y el teclado ya responden lo antes posible.".into(),
                1 => "Con 1 ajuste más, todo el PC responde antes.".into(),
                n => format!("Con {n} ajustes, todo el PC responde antes, no solo los juegos."),
            },
            gain: "Respuesta más rápida".into(),
            button: "Ver ajustes",
            command: Command::Go(Page::Lag),
            done: slow == 0,
        });
    }
    out.push(Step {
        kind: Kind::Auto,
        title: "Perfil FPS automático",
        detail: "Al abrir un juego le da prioridad y le reserva núcleos. Lo deshace al cerrarlo."
            .into(),
        gain: "Estable con apps abiertas".into(),
        button: "Activar",
        command: Command::ToggleAutoFps,
        done: s.auto,
    });
    if let Some(h) = hint(Topic::Paging) {
        out.push(external(Kind::Hardware, h, "Sin cierres inesperados"));
    }
    if let Some(h) = hint(Topic::Updates) {
        out.push(external(Kind::Updates, h, "Seguridad y mejoras"));
    }
    let broken = s.turbo.ready(Risk::Repair);
    if broken > 0 {
        out.push(Step {
            kind: Kind::Repair,
            title: "Repara lo que cambió un pack de FPS",
            detail: match broken {
                1 => "1 ajuste de Windows está desprotegido o no sirve.".into(),
                n => format!("{n} ajustes de Windows están desprotegidos o no sirven."),
            },
            gain: "Seguridad".into(),
            button: "Revisar",
            command: Command::TurboTab(Some(Risk::Repair)),
            done: false,
        });
    }
    out.sort_by_key(|s| s.done);
    out
}

/// Paso que solo puede hacer el usuario, en la BIOS o dentro del equipo.
fn by_hand(hint: &Hint, gain: &str) -> Step {
    Step {
        kind: Kind::Hardware,
        title: hint.title,
        detail: hint.detail.clone(),
        gain: gain.into(),
        button: "Ver consejo",
        command: Command::Route(Destination::Options(Section::Advice)),
        done: false,
    }
}
/// Paso que se completa fuera de la app, en Windows o en la web del fabricante.
fn external(kind: Kind, hint: &Hint, gain: &str) -> Step {
    let (button, act) = hint.action.unwrap_or(("Abrir", Act::Fps));
    Step {
        kind,
        title: hint.title,
        detail: hint.detail.clone(),
        gain: gain.into(),
        button,
        command: Command::Advise(act),
        done: false,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::optimize::advice::Gpu;

    /// Equipo parecido al de un jugador con gráfica modesta y pantalla 1440p.
    pub(crate) fn sample() -> Boost {
        Boost {
            facts: Some(Facts {
                gpus: vec![Gpu {
                    name: "NVIDIA GeForce GTX 1050 Ti".into(),
                    vendor: 0x10de,
                    vram: 4 << 30,
                }],
                screen: Some((2560, 1440, 144)),
                refresh: Some(144),
                driver: Some((2024, 2, 29)),
                nvidia: Some(55_176),
                today: Some((2026, 12, 22)),
                build: 26_100,
                revision: 6899,
                updated: Some((2025, 10, 19)),
                ..Default::default()
            }),
            screen: Some(Screen::sample()),
            job: None,
        }
    }
    fn kinds(steps: &[Step], done: bool) -> Vec<Kind> {
        steps
            .iter()
            .filter(|s| s.done == done)
            .map(|s| s.kind)
            .collect()
    }

    #[test]
    fn biggest_gain_goes_first() {
        let boost = sample();
        let turbo = Turbo::sample();
        let mut sources = Sources {
            facts: boost.facts.as_ref().unwrap(),
            screen: boost.screen.as_ref(),
            games: (17, 0),
            turbo: &turbo,
            lag: Some((9, 4)),
            hd: false,
            auto: false,
        };
        let plan = steps(&sources);
        assert_eq!(
            kinds(&plan, false),
            [
                Kind::Screen,
                Kind::Driver,
                Kind::Games,
                Kind::Turbo,
                Kind::Lag,
                Kind::Auto,
                Kind::Updates,
                Kind::Repair
            ]
        );
        assert_eq!(plan[0].gain, "Hasta +77 % de FPS");
        assert_eq!(plan[1].gain, "Corrige un fallo de Windows");
        // Lo que ya está hecho baja al final sin desaparecer.
        sources.hd = true;
        sources.auto = true;
        sources.games = (0, 3);
        sources.lag = Some((0, 13));
        let plan = steps(&sources);
        assert_eq!(plan[0].kind, Kind::Driver);
        assert_eq!(
            kinds(&plan, true),
            [Kind::Screen, Kind::Games, Kind::Lag, Kind::Auto]
        );
    }

    #[test]
    fn a_strong_pc_is_not_told_to_lower_the_screen() {
        let mut boost = sample();
        let facts = boost.facts.as_mut().unwrap();
        facts.gpus[0].vram = 16 << 30;
        facts.driver = Some((2026, 12, 1));
        facts.nvidia = Some(62_147);
        facts.updated = Some((2026, 12, 9));
        let turbo = Turbo::default();
        let plan = steps(&Sources {
            facts: boost.facts.as_ref().unwrap(),
            screen: boost.screen.as_ref(),
            games: (0, 0),
            turbo: &turbo,
            lag: None,
            hd: false,
            auto: true,
        });
        assert_eq!(kinds(&plan, false), []);
        assert_eq!(kinds(&plan, true), [Kind::Auto]);
    }
}
