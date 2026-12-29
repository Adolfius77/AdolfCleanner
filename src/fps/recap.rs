//! Resumen de la partida: cómo se usaron los recursos mientras el Perfil FPS
//! estaba activo. Solo guarda cifras en memoria; no se escribe nada en disco.
use crate::monitor::{Capacity, Gauge, Monitor};
use std::time::{Duration, Instant};

/// Las partidas más cortas no dan una media representativa.
const MIN_LENGTH: Duration = Duration::from_secs(60);
/// Uso a partir del cual un componente limita los FPS.
const LIMIT: f32 = 90.;
/// Temperatura de la GPU que conviene vigilar.
const HOT_GPU: f32 = 83.;

#[derive(Clone, Debug, PartialEq)]
pub struct Recap {
    pub game: String,
    started: Instant,
    pub length: Duration,
    pub cpu: Gauge,
    pub ram: Gauge,
    pub gpu: Gauge,
    pub temperature: Gauge,
    /// RAM que dejaron de ocupar las apps en segundo plano al empezar.
    pub freed: u64,
    /// FPS de la partida, si se pudieron medir.
    pub fps: Option<crate::meter::Report>,
}

impl Recap {
    pub fn new(game: String, freed: u64) -> Self {
        Self {
            game,
            started: Instant::now(),
            length: Duration::ZERO,
            cpu: Gauge::default(),
            ram: Gauge::default(),
            gpu: Gauge::default(),
            temperature: Gauge::default(),
            freed,
            fps: None,
        }
    }

    pub fn add(&mut self, m: &Monitor) {
        self.cpu.add(m.cpu);
        self.ram.add(m.memory.map(Capacity::percent));
        self.gpu.add(m.gpu);
        self.temperature.add(m.gpu_temp);
    }

    /// Partida de ejemplo para las capturas de la interfaz.
    #[cfg(test)]
    pub fn sample() -> Self {
        let mut r = Self::new("League of Legends".into(), 1_610_612_736);
        for (cpu, gpu, temp) in [(38., 71., 61.), (55., 97., 68.), (47., 88., 66.)] {
            r.cpu.add(Some(cpu));
            r.ram.add(Some(58.));
            r.gpu.add(Some(gpu));
            r.temperature.add(Some(temp));
        }
        r.length = Duration::from_secs(47 * 60);
        r
    }

    /// El resumen solo se muestra si la partida duró lo suficiente.
    pub fn finish(mut self) -> Option<Self> {
        self.length = self.started.elapsed();
        (self.length >= MIN_LENGTH && self.cpu.count() >= 2).then_some(self)
    }

    /// «1 h 05 min» o «12 min».
    pub fn duration(&self) -> String {
        let minutes = self.length.as_secs() / 60;
        if minutes >= 60 {
            format!("{} h {:02} min", minutes / 60, minutes % 60)
        } else {
            format!("{minutes} min")
        }
    }

    /// Qué limitó la partida y qué se puede hacer, en una frase.
    pub fn verdict(&self) -> &'static str {
        let over = |g: Gauge| {
            let usual = g.average().is_some_and(|v| v >= LIMIT - 15.);
            usual && g.peak().is_some_and(|v| v >= LIMIT)
        };
        if self.temperature.peak().is_some_and(|t| t >= HOT_GPU) {
            "La gráfica se calentó mucho. Limpia el polvo y deja espacio para que respire."
        } else if over(self.gpu) {
            "La gráfica fue el límite. En Gráficos puedes bajar la calidad para ganar FPS."
        } else if over(self.cpu) {
            "El procesador fue el límite. Cierra apps en segundo plano antes de jugar."
        } else if self.ram.average().is_some_and(|v| v >= 85.) {
            "La memoria RAM fue justa. Cierra el navegador u otras apps pesadas antes de jugar."
        } else {
            "Tu equipo tuvo margen de sobra durante la partida."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recap(cpu: &[f32], gpu: &[f32], temp: f32) -> Recap {
        let mut r = Recap::new("Juego".into(), 0);
        for (&c, &g) in cpu.iter().zip(gpu) {
            r.cpu.add(Some(c));
            r.gpu.add(Some(g));
            r.temperature.add(Some(temp));
        }
        r
    }

    #[test]
    fn verdict_names_the_bottleneck() {
        assert!(
            recap(&[40., 50.], &[95., 99.], 70.)
                .verdict()
                .contains("gráfica fue")
        );
        assert!(
            recap(&[92., 97.], &[50., 60.], 70.)
                .verdict()
                .contains("procesador")
        );
        assert!(
            recap(&[40., 50.], &[50., 60.], 88.)
                .verdict()
                .contains("calentó")
        );
        assert!(
            recap(&[40., 50.], &[50., 60.], 60.)
                .verdict()
                .contains("margen")
        );
    }

    #[test]
    fn short_sessions_have_no_recap() {
        assert_eq!(recap(&[1., 2.], &[1., 2.], 50.).finish(), None);
        let mut r = recap(&[1., 2.], &[1., 2.], 50.);
        r.started -= MIN_LENGTH;
        let done = r.finish().unwrap();
        assert_eq!(done.duration(), "1 min");
    }
}
