//! Cálculo puro de los fotogramas: qué imagen es la del juego y qué cifras
//! resumen una medición. No depende de Windows, así que se prueba con números.
use std::collections::HashMap;

/// Unidades de 100 ns, las de las marcas de tiempo de Windows.
const SECOND: i64 = 10_000_000;
/// Una pausa mayor es una carga o un cambio de ventana, no un fotograma.
const MAX_FRAME_MS: f32 = 1000.;
/// Fotogramas mínimos para que una media signifique algo.
const MIN_FRAMES: usize = 60;
/// Un tirón dura varias veces lo que los fotogramas de alrededor y, además, lo
/// bastante para verse.
const STUTTER_TIMES: f32 = 2.5;
const STUTTER_MS: f32 = 10.;

/// Con qué tecnología presenta la imagen el juego. En los de DirectX el núcleo
/// de Windows anuncia los mismos fotogramas otra vez, así que se prefiere la
/// última de la lista que esté en uso.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Api {
    /// OpenGL y Vulkan solo se ven desde el núcleo.
    Kernel,
    Direct3D9,
    Dxgi,
}

#[derive(Default)]
struct Chain {
    count: u32,
    last: i64,
}

/// Elige la imagen principal cuando el proceso presenta varias.
#[derive(Default)]
pub struct Picker {
    chains: HashMap<(Api, u64), Chain>,
    main: Option<(Api, u64)>,
    window: i64,
}
impl Picker {
    /// Anota un fotograma y devuelve cuánto duró, en milisegundos, si pertenece
    /// a la imagen principal.
    pub fn present(&mut self, api: Api, id: u64, time: i64) -> Option<f32> {
        if time - self.window >= SECOND {
            self.choose(time);
        }
        let chain = self.chains.entry((api, id)).or_default();
        let before = std::mem::replace(&mut chain.last, time);
        chain.count += 1;
        let ms = (time - before) as f32 / 10_000.;
        let main = *self.main.get_or_insert((api, id));
        (main == (api, id) && before != 0 && ms > 0. && ms <= MAX_FRAME_MS).then_some(ms)
    }
    fn choose(&mut self, time: i64) {
        let most = self.chains.values().map(|c| c.count).max().unwrap_or(0);
        if most > 0 {
            self.main = self
                .chains
                .iter()
                .filter(|(_, c)| c.count * 2 >= most)
                .max_by_key(|&(&(api, id), c)| (api, c.count, id))
                .map(|(&key, _)| key);
        }
        self.window = time;
        self.chains.retain(|_, c| time - c.last < 5 * SECOND);
        for c in self.chains.values_mut() {
            c.count = 0;
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    /// Media de FPS.
    pub average: f32,
    /// Media de FPS en el 1 % de fotogramas más lentos.
    pub low: f32,
    /// Veces que la imagen se quedó parada un momento.
    pub stutters: u32,
}
impl Stats {
    pub fn of(frames: &[f32]) -> Option<Self> {
        if frames.len() < MIN_FRAMES {
            return None;
        }
        let mean =
            |list: &[f32]| list.iter().map(|&v| f64::from(v)).sum::<f64>() / list.len() as f64;
        let mut slow = frames.to_vec();
        slow.sort_unstable_by(|a, b| b.total_cmp(a));
        slow.truncate((frames.len() / 100).max(1));
        Some(Self {
            average: (1000. / mean(frames)) as f32,
            low: (1000. / mean(&slow)) as f32,
            stutters: stutters(frames),
        })
    }
}

/// Cuenta los tirones. Lo normal se va ajustando a cada escena: una zona más
/// lenta del juego no es un tirón.
fn stutters(frames: &[f32]) -> u32 {
    let Some(&first) = frames.first() else {
        return 0;
    };
    let (mut usual, mut stuck, mut count) = (first, false, 0);
    for &ms in frames {
        let slow = ms > usual * STUTTER_TIMES && ms > usual + STUTTER_MS;
        count += u32::from(slow && !stuck);
        stuck = slow;
        usual += (ms.min(usual * 2.) - usual) * 0.08;
    }
    count
}

/// Parte de los fotogramas que duran casi lo mismo, entre 0 y 1. Un juego con
/// los FPS limitados es muy regular.
pub fn steady(frames: &[f32]) -> f32 {
    if frames.is_empty() {
        return 0.;
    }
    let mut sorted = frames.to_vec();
    sorted.sort_unstable_by(f32::total_cmp);
    let usual = sorted[sorted.len() / 2];
    let close = frames.iter().filter(|ms| (*ms / usual - 1.).abs() <= 0.08);
    close.count() as f32 / frames.len() as f32
}

/// Fotogramas del último tramo, contados desde el final.
pub fn tail(frames: &[f32], ms: f32) -> &[f32] {
    let mut sum = 0.;
    let n = frames
        .iter()
        .rev()
        .take_while(|&&v| {
            sum += v;
            sum <= ms
        })
        .count();
    &frames[frames.len() - n..]
}

/// FPS de cada tramo de tiempo igual, para dibujar la línea de la medición.
pub fn series(frames: &[f32], points: usize) -> Vec<f32> {
    let total: f32 = frames.iter().sum();
    let step = total / points.max(1) as f32;
    if step <= 0. {
        return vec![];
    }
    let mut out = Vec::with_capacity(points);
    let (mut sum, mut count) = (0., 0);
    for &ms in frames {
        sum += ms;
        count += 1;
        if sum >= step && out.len() < points {
            out.push(1000. * count as f32 / sum);
            (sum, count) = (0., 0);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Presenta fotogramas de `ms` en la imagen indicada durante unos segundos.
    fn run(p: &mut Picker, shows: &[(Api, u64, i64)], seconds: i64) -> Vec<f32> {
        let mut out = vec![];
        for t in 1..seconds * 1000 {
            for &(api, id, every) in shows {
                if t % every == 0 {
                    out.extend(p.present(api, id, 100 * SECOND + t * 10_000));
                }
            }
        }
        out
    }

    #[test]
    fn frames_are_counted_once() {
        // Un juego de DirectX aparece también en el núcleo.
        let mut p = Picker::default();
        let frames = run(&mut p, &[(Api::Kernel, 0, 10), (Api::Dxgi, 7, 10)], 4);
        assert!((300..=400).contains(&frames.len()), "{}", frames.len());
        assert!(frames[100..].iter().all(|&ms| ms == 10.));
    }

    #[test]
    fn small_overlays_do_not_replace_the_game() {
        // Vulkan a 100 FPS con un panel de DirectX que se pinta 4 veces por segundo.
        let mut p = Picker::default();
        let frames = run(&mut p, &[(Api::Kernel, 0, 10), (Api::Dxgi, 9, 250)], 6);
        assert!(frames.iter().filter(|&&ms| ms == 10.).count() > 450);
    }

    #[test]
    fn pauses_are_not_frames() {
        let mut p = Picker::default();
        assert_eq!(p.present(Api::Dxgi, 1, SECOND), None);
        assert_eq!(p.present(Api::Dxgi, 1, SECOND + 166_667), Some(16.6667));
        assert_eq!(p.present(Api::Dxgi, 1, 9 * SECOND), None);
        assert!(p.present(Api::Dxgi, 1, 9 * SECOND + 100_000).is_some());
    }

    #[test]
    fn stats_separate_average_and_stutter() {
        let mut frames = vec![10.; 990];
        frames.extend([50.; 10]);
        let s = Stats::of(&frames).unwrap();
        assert!((s.average - 96.15).abs() < 0.1, "{s:?}");
        assert!((s.low - 20.).abs() < 0.01, "{s:?}");
        assert_eq!(Stats::of(&frames[..20]), None);
    }

    #[test]
    fn a_slow_scene_is_not_a_stutter() {
        let mut frames = vec![5.; 1000];
        // Un parón de dos fotogramas seguidos es un solo tirón.
        frames.extend([60., 45.]);
        frames.extend([5.; 500]);
        frames.push(40.);
        // Escena más pesada: baja a 60 FPS poco a poco y se queda ahí.
        frames.extend((0..200).map(|i| 5. + i as f32 * 0.058));
        frames.extend([16.6; 600]);
        assert_eq!(Stats::of(&frames).unwrap().stutters, 2);
        assert_eq!(stutters(&[]), 0);
    }

    #[test]
    fn a_capped_game_is_steady() {
        let capped: Vec<f32> = (0..900).map(|i| 6.1 + (i % 3) as f32 * 0.1).collect();
        assert!(steady(&capped) > 0.95);
        let free: Vec<f32> = (0..900).map(|i| 6. + (i % 40) as f32 * 0.12).collect();
        assert!(steady(&free) < 0.5);
        assert_eq!(steady(&[]), 0.);
    }

    #[test]
    fn the_line_covers_the_whole_measure() {
        let mut frames = vec![10.; 500];
        frames.extend([20.; 250]);
        let line = series(&frames, 10);
        assert!(line.len() >= 9);
        assert!((line[1] - 100.).abs() < 1. && (line[8] - 50.).abs() < 1.);
        assert!(series(&[], 10).is_empty());
        assert_eq!(tail(&frames, 200.).len(), 10);
    }
}
