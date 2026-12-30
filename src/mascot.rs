//! Adi, la mascota de AdolfCleanner. Aquí se decide cómo se siente y qué dice
//! según lo que pasa en el equipo; el dibujo está en `ui/mascot.rs`. No lee
//! nada por su cuenta: usa las mediciones que ya hace la app.
use std::time::{Duration, Instant};

/// Tiempo que se ve cada frase.
const SPEECH: Duration = Duration::from_secs(7);
/// Tiempo entre parpadeos. Cada uno redibuja la ventana un instante, así que
/// no depende de la frecuencia de las lecturas.
const BLINK: Duration = Duration::from_secs(6);
/// Sin usar la app durante este tiempo, Adi se duerme.
const BEDTIME: Duration = Duration::from_secs(120);
/// Desde esta temperatura la gráfica va muy caliente, como en el informe final.
const HOT: f32 = 83.;
/// Porcentaje de disco libre por debajo del cual Adi avisa.
const TIGHT: f32 = 5.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mood {
    Calm,
    /// La nota de salud del PC es muy buena.
    Proud,
    /// Hay una limpieza, un análisis o una optimización en marcha.
    Busy,
    Playing,
    Hot,
    /// Queda poco espacio en el disco del sistema.
    Worried,
    Asleep,
}

/// Lo que Adi sabe del equipo en este momento.
#[derive(Clone, Copy, Debug, Default)]
pub struct Signals {
    pub playing: bool,
    pub busy: bool,
    pub gpu_temp: Option<f32>,
    /// Porcentaje libre del disco del sistema.
    pub free: Option<f32>,
    pub score: Option<u32>,
}

impl Mood {
    /// Frases del estado. Cada toque muestra la siguiente.
    fn lines(self) -> &'static [&'static str] {
        match self {
            Self::Calm | Self::Asleep => &[
                "¡Hola! Soy Adi y cuido de tu PC contigo.",
                "Con Ctrl + K encuentras cualquier cosa.",
                "Abre tus juegos desde Juegos y preparo el perfil.",
                "¿Cambiaste algo? Puedes deshacerlo en Ajustes.",
            ],
            Self::Proud => &[
                "¡Tu PC está en muy buena forma!",
                "Todo en orden. ¿Echamos una partida?",
            ],
            Self::Busy => &["Estoy en ello. ¡Enseguida termino!"],
            Self::Playing => &["¡A jugar! Yo vigilo los recursos."],
            Self::Hot => &["¡Uf! La gráfica está muy caliente."],
            Self::Worried => &["Queda poco espacio. ¿Miramos en Limpieza?"],
        }
    }
}

/// Saludo cuando se sabe que hay una versión más nueva de la app.
const NEWS: &str = "¡Hay una versión nueva! Te espera en Ajustes.";

pub struct Mascot {
    /// Veces que la tocaste: cada una es un saltito y una frase nueva.
    pub pokes: u32,
    pub blinks: u32,
    blinked: Instant,
    said: Option<(&'static str, Instant)>,
    touched: Instant,
}
impl Default for Mascot {
    fn default() -> Self {
        Self {
            pokes: 0,
            blinks: 0,
            blinked: Instant::now(),
            said: Some((Mood::Calm.lines()[0], Instant::now())),
            touched: Instant::now(),
        }
    }
}
impl Mascot {
    pub fn with_news() -> Self {
        Self {
            said: Some((NEWS, Instant::now())),
            ..Self::default()
        }
    }
    /// Estado de ánimo: primero lo que requiere atención.
    pub fn mood(&self, s: Signals) -> Mood {
        if s.gpu_temp.is_some_and(|t| t >= HOT) {
            Mood::Hot
        } else if s.busy {
            Mood::Busy
        } else if s.playing {
            Mood::Playing
        } else if self.touched.elapsed() >= BEDTIME {
            Mood::Asleep
        } else if s.free.is_some_and(|f| f < TIGHT) {
            Mood::Worried
        } else if s.score.is_some_and(|n| n >= 90) {
            Mood::Proud
        } else {
            Mood::Calm
        }
    }
    /// Se usó la app: si dormía, se despierta.
    pub fn wake(&mut self) {
        self.touched = Instant::now();
    }
    pub fn poke(&mut self, signals: Signals) {
        self.wake();
        self.pokes = self.pokes.wrapping_add(1);
        let lines = self.mood(signals).lines();
        let line = lines[self.pokes as usize % lines.len()];
        self.said = Some((line, Instant::now()));
    }
    pub fn line(&self) -> Option<&'static str> {
        self.said.map(|s| s.0)
    }
    /// Retira la frase cuando ya dio tiempo a leerla. Devuelve si hay que repintar.
    /// El parpadeo no lo pide: se ve con la siguiente lectura.
    pub fn tick(&mut self) -> bool {
        if self.blinked.elapsed() >= BLINK {
            self.blinked = Instant::now();
            self.blinks = self.blinks.wrapping_add(1);
        }
        let over = self.said.is_some_and(|s| s.1.elapsed() >= SPEECH);
        if over {
            self.said = None;
        }
        over
    }
    #[cfg(test)]
    pub fn doze(&mut self) {
        self.touched = Instant::now().checked_sub(BEDTIME).unwrap();
        self.said = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urgent_things_come_first() {
        let m = Mascot::default();
        let all = Signals {
            playing: true,
            busy: true,
            gpu_temp: Some(90.),
            free: Some(3.),
            score: Some(95),
        };
        assert_eq!(m.mood(all), Mood::Hot);
        let cool = Signals {
            gpu_temp: Some(60.),
            ..all
        };
        assert_eq!(m.mood(cool), Mood::Busy);
        let idle = Signals {
            playing: false,
            busy: false,
            ..cool
        };
        assert_eq!(m.mood(idle), Mood::Worried);
        assert_eq!(
            m.mood(Signals {
                free: Some(40.),
                ..idle
            }),
            Mood::Proud
        );
        assert_eq!(m.mood(Signals::default()), Mood::Calm);
    }

    #[test]
    fn sleeps_when_idle_and_wakes_when_touched() {
        let mut m = Mascot::default();
        let s = Signals::default();
        m.doze();
        assert_eq!(m.mood(s), Mood::Asleep);
        m.poke(s);
        assert_eq!(m.mood(s), Mood::Calm);
        let first = m.line().unwrap();
        m.poke(s);
        assert_ne!(m.line(), Some(first));
        assert!(!m.tick());
    }

    #[test]
    fn every_line_has_a_german_version() {
        for mood in [
            Mood::Calm,
            Mood::Proud,
            Mood::Busy,
            Mood::Playing,
            Mood::Hot,
            Mood::Worried,
        ] {
            for line in mood.lines() {
                assert!(crate::i18n::known(line), "{line}");
            }
        }
        assert!(crate::i18n::known(NEWS));
    }
}
