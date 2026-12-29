//! Transiciones de la interfaz. Cada valor animado se identifica por una clave
//! estable (posición del control y propósito) y se acerca a su destino con un
//! suavizado exponencial que no depende de los fotogramas por segundo. Mientras
//! algo se mueve, la ventana pide otro fotograma; en reposo no consume nada.
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    time::Instant,
};

/// Velocidad para el paso del ratón y los cambios de estado de un control.
pub const QUICK: f32 = 22.;
/// Velocidad para entradas de página, diálogos y desplazamientos.
pub const SOFT: f32 = 14.;
/// Un fotograma largo (la ventana estuvo quieta) cuenta como uno normal.
const FIRST: f32 = 1. / 60.;
const LONGEST: f32 = 1. / 20.;

struct Entry {
    value: [f32; 3],
    frame: u32,
}

#[derive(Default)]
pub struct Motion {
    values: RefCell<HashMap<u64, Entry>>,
    frame: Cell<u32>,
    dt: Cell<f32>,
    last: Cell<Option<Instant>>,
    moving: Cell<bool>,
    /// Movimiento de fondo (gráficos, cifras): basta con menos fotogramas.
    drifting: Cell<bool>,
    /// Sin transiciones: pruebas y la opción de Windows de no mostrar animaciones.
    pub still: bool,
}

fn key(k: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    k.hash(&mut h);
    h.finish()
}
fn channels(c: u32) -> [f32; 3] {
    [(c >> 16) as f32, (c >> 8 & 0xff) as f32, (c & 0xff) as f32]
}
fn pack(v: [f32; 3]) -> u32 {
    let ch = |x: f32| x.round().clamp(0., 255.) as u32;
    ch(v[0]) << 16 | ch(v[1]) << 8 | ch(v[2])
}
/// Color intermedio entre `a` (t = 0) y `b` (t = 1).
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let (a, b) = (channels(a), channels(b));
    pack([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t.clamp(0., 1.)))
}

impl Motion {
    /// Empieza un fotograma: calcula el tiempo transcurrido y olvida los
    /// valores que no se dibujaron en el anterior.
    pub fn frame(&self) {
        let now = Instant::now();
        let dt = match self.last.get() {
            Some(t) if self.moving.get() || self.drifting.get() => {
                t.elapsed().as_secs_f32().min(LONGEST)
            }
            _ => FIRST,
        };
        self.last.set(Some(now));
        self.advance(dt);
    }
    fn advance(&self, dt: f32) {
        self.dt.set(dt);
        self.moving.set(false);
        self.drifting.set(false);
        let frame = self.frame.get().wrapping_add(1);
        self.frame.set(frame);
        self.values
            .borrow_mut()
            .retain(|_, e| e.frame.wrapping_add(1) >= frame);
    }
    /// Si una transición de la interfaz sigue en camino: pide fotogramas fluidos.
    pub fn moving(&self) -> bool {
        self.moving.get()
    }
    /// Si solo queda movimiento de fondo, que se dibuja a menos fotogramas.
    pub fn drifting(&self) -> bool {
        self.drifting.get()
    }
    fn step(&self, k: u64, target: [f32; 3], start: [f32; 3], rate: f32, snap: f32) -> [f32; 3] {
        self.advance_value(k, target, start, rate, snap, &self.moving)
    }
    fn advance_value(
        &self,
        k: u64,
        target: [f32; 3],
        start: [f32; 3],
        rate: f32,
        snap: f32,
        flag: &Cell<bool>,
    ) -> [f32; 3] {
        if self.still {
            return target;
        }
        let frame = self.frame.get();
        let mut values = self.values.borrow_mut();
        let e = values.entry(k).or_insert(Entry {
            value: start,
            frame,
        });
        e.frame = frame;
        let f = 1. - (-rate * self.dt.get()).exp();
        let mut done = true;
        for i in 0..3 {
            let gap = target[i] - e.value[i];
            if gap.abs() <= snap {
                e.value[i] = target[i];
            } else {
                e.value[i] += gap * f;
                done = false;
            }
        }
        if !done {
            flag.set(true);
        }
        e.value
    }
    /// Valor que sigue a `target`. Aparece directamente en su destino.
    pub fn ease(&self, k: impl Hash, target: f32, rate: f32) -> f32 {
        let t = [target, 0., 0.];
        self.step(key(k), t, t, rate, 0.002)[0]
    }
    /// Número de fondo que sigue a `target`, con una precisión de `snap` unidades.
    pub fn follow(&self, k: impl Hash, target: f32, rate: f32, snap: f32) -> f32 {
        let t = [target, 0., 0.];
        self.advance_value(key(k), t, t, rate, snap, &self.drifting)[0]
    }
    /// Color que cambia gradualmente hacia `target`.
    pub fn color(&self, k: impl Hash, target: u32, rate: f32) -> u32 {
        let t = channels(target);
        pack(self.step(key(k), t, t, rate, 0.6))
    }
    /// Pasa de 0 a 1 la primera vez que se dibuja la clave: entradas de
    /// páginas, diálogos y puntos nuevos de un gráfico.
    pub fn appear(&self, k: impl Hash, rate: f32) -> f32 {
        self.step(key(k), [1., 0., 0.], [0., 0., 0.], rate, 0.004)[0]
    }
    /// Como `appear`, para movimiento de fondo como un punto nuevo del gráfico.
    pub fn pulse(&self, k: impl Hash, rate: f32) -> f32 {
        self.advance_value(
            key(k),
            [1., 0., 0.],
            [0., 0., 0.],
            rate,
            0.01,
            &self.drifting,
        )[0]
    }
    /// Valor de fondo que sigue a `target`, como el llenado de una barra.
    pub fn drift(&self, k: impl Hash, target: f32, rate: f32) -> f32 {
        let t = [target, 0., 0.];
        self.advance_value(key(k), t, t, rate, 0.004, &self.drifting)[0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_move_smoothly_and_settle() {
        let m = Motion::default();
        let tick = || m.advance(FIRST);
        tick();
        assert_eq!(m.ease("x", 0., QUICK), 0.);
        let mut last = 0.;
        let mut frames = 0;
        loop {
            tick();
            let v = m.ease("x", 1., QUICK);
            assert!(v > last && v <= 1.);
            last = v;
            frames += 1;
            if !m.moving() {
                break;
            }
            assert!(frames < 120, "no se detiene");
        }
        assert_eq!(last, 1.);
        // Un valor que deja de dibujarse se olvida y vuelve directo a su destino.
        tick();
        tick();
        let first = m.appear("x", SOFT);
        assert!(first > 0. && first < 0.5);
    }

    #[test]
    fn colors_mix_by_channel() {
        assert_eq!(mix(0x000000, 0xffffff, 0.5), 0x808080);
        assert_eq!(mix(0x102030, 0x102030, 0.3), 0x102030);
        let still = Motion {
            still: true,
            ..Motion::default()
        };
        still.advance(FIRST);
        assert_eq!(still.appear("page", SOFT), 1.);
        assert_eq!(still.color("c", 0xabcdef, QUICK), 0xabcdef);
    }
}
