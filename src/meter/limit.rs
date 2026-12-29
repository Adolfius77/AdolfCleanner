//! Qué frena un juego mientras se mide: la gráfica, el procesador, la memoria
//! de vídeo o un tope de FPS. Se deduce de lo ocupado que está cada componente.
use crate::monitor::{Capacity, Gauge, Monitor};

/// Con la gráfica por encima de este uso, ella marca los FPS.
const FULL_GPU: f32 = 93.;
/// Con un tope de FPS la gráfica descansa entre un fotograma y otro.
const RESTED_GPU: f32 = 88.;
const FULL_VRAM: f32 = 96.;
/// Los topes son muy regulares: casi todos los fotogramas duran lo mismo.
const REGULAR: f32 = 0.6;
/// Topes que ofrecen los juegos y los controladores.
const CAPS: [u32; 13] = [30, 60, 75, 90, 100, 120, 144, 165, 180, 200, 240, 300, 360];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    Graphics,
    Processor,
    /// La memoria de vídeo está llena y las texturas van y vienen.
    Memory,
    /// El juego, el controlador o la pantalla no dejan pasar de estos FPS.
    Cap(u32),
}
impl Limit {
    pub fn text(self) -> String {
        match self {
            Self::Graphics => "La gráfica va al máximo. Baja el detalle o la resolución.".into(),
            Self::Processor => "El procesador marca el ritmo. Cierra apps y baja sombras.".into(),
            Self::Memory => "La memoria de vídeo está llena. Baja las texturas.".into(),
            Self::Cap(fps) => {
                format!("Va al tope de {fps} FPS. Súbelo en el juego si quieres más.")
            }
        }
    }
    pub(super) fn encode(self) -> String {
        match self {
            Self::Graphics => "g".into(),
            Self::Processor => "p".into(),
            Self::Memory => "m".into(),
            Self::Cap(fps) => format!("c{fps}"),
        }
    }
    pub(super) fn decode(text: &str) -> Option<Self> {
        match text {
            "g" => Some(Self::Graphics),
            "p" => Some(Self::Processor),
            "m" => Some(Self::Memory),
            _ => text.strip_prefix('c')?.parse().ok().map(Self::Cap),
        }
    }
}

/// Uso del equipo mientras se medía.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Load {
    gpu: Gauge,
    vram: Gauge,
}
impl Load {
    pub fn add(&mut self, monitor: &Monitor) {
        self.gpu.add(monitor.gpu);
        self.vram.add(monitor.vram.map(Capacity::percent));
    }
    /// `average` y `low` son los FPS medidos; `steady`, la parte de fotogramas
    /// iguales; `hz`, la frecuencia de la pantalla.
    pub fn limit(&self, average: f32, low: f32, steady: f32, hz: Option<u32>) -> Option<Limit> {
        let gpu = self.gpu.average()?;
        // Muchos juegos llenan la memoria sin problema: solo cuenta si además va a tirones.
        let full = self.vram.average().is_some_and(|v| v >= FULL_VRAM);
        if full && low < average * 0.55 {
            return Some(Limit::Memory);
        }
        if gpu < RESTED_GPU
            && steady >= REGULAR
            && let Some(cap) = cap(average, hz)
        {
            return Some(Limit::Cap(cap));
        }
        Some(if gpu >= FULL_GPU {
            Limit::Graphics
        } else {
            Limit::Processor
        })
    }
}

/// Tope conocido que coincide con la media, incluido el que pone Reflex para
/// quedarse justo por debajo de la frecuencia de la pantalla.
fn cap(average: f32, hz: Option<u32>) -> Option<u32> {
    let screen = hz.into_iter().flat_map(|hz| {
        let below = hz.saturating_sub(hz * hz / 3600);
        [hz, below]
    });
    let near = |cap: &u32| *cap > 0 && (average / *cap as f32 - 1.).abs() <= 0.015;
    let known = CAPS.into_iter().chain(screen).filter(near);
    known.min_by(|a, b| {
        let away = |cap: u32| (average - cap as f32).abs();
        away(*a).total_cmp(&away(*b))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(gpu: f32, vram: f32) -> Load {
        let mut load = Load::default();
        for _ in 0..3 {
            load.gpu.add(Some(gpu));
            load.vram.add(Some(vram));
        }
        load
    }

    #[test]
    fn the_busiest_part_is_the_limit() {
        let hz = Some(164);
        assert_eq!(
            load(98., 70.).limit(92., 70., 0.3, hz),
            Some(Limit::Graphics)
        );
        assert_eq!(
            load(60., 70.).limit(131., 90., 0.3, hz),
            Some(Limit::Processor)
        );
        // Regular y justo en un tope, con la gráfica descansando.
        let capped = |average| load(55., 70.).limit(average, average * 0.9, 0.9, hz);
        assert_eq!(capped(163.6), Some(Limit::Cap(164)));
        assert_eq!(capped(157.2), Some(Limit::Cap(157)));
        assert_eq!(capped(60.2), Some(Limit::Cap(60)));
        assert_eq!(capped(133.), Some(Limit::Processor));
        // Los mismos FPS sin regularidad son casualidad.
        assert_eq!(
            load(55., 70.).limit(60.2, 40., 0.3, hz),
            Some(Limit::Processor)
        );
    }

    #[test]
    fn full_video_memory_only_matters_with_stutter() {
        assert_eq!(
            load(97., 99.).limit(80., 25., 0.2, None),
            Some(Limit::Memory)
        );
        assert_eq!(
            load(97., 99.).limit(80., 62., 0.2, None),
            Some(Limit::Graphics)
        );
        // Sin lecturas de la gráfica no se adivina.
        assert_eq!(Load::default().limit(80., 62., 0.9, None), None);
    }

    #[test]
    fn limits_survive_the_registry() {
        for limit in [
            Limit::Graphics,
            Limit::Processor,
            Limit::Memory,
            Limit::Cap(157),
        ] {
            assert_eq!(Limit::decode(&limit.encode()), Some(limit));
        }
        for bad in ["", "-", "x", "c", "cx"] {
            assert_eq!(Limit::decode(bad), None);
        }
    }
}
