//! Prueba del mouse: cuántas veces por segundo cuenta a Windows que se movió.
//! Escucha solo mientras dura la prueba y con la ventana delante, porque
//! Windows 11 frena los avisos a las apps de fondo. De cada aviso mira únicamente
//! de qué mouse viene: no lee posiciones, botones ni teclas.
use crate::disk::explorer::Notify;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::HWND,
        UI::{Input::*, WindowsAndMessaging::*},
    },
    core::w,
};

/// Cada cuánto se cuentan los avisos que llegaron.
const SLICE: Duration = Duration::from_millis(100);
/// Tramos con movimiento que bastan para decidir, y los mínimos si se acaba el
/// tiempo.
const ENOUGH: usize = 25;
const FEW: usize = 8;
const LIMIT: Duration = Duration::from_secs(15);
/// Con menos avisos por segundo el mouse está quieto o casi.
const MOVING: f32 = 60.;
/// Ritmos con los que se fabrican los mouse, de más a menos retraso.
pub const STANDARD: [u32; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];
/// Una medida se da por igual al ritmo de fábrica si se aleja menos que esto.
const TOLERANCE: f32 = 0.12;

/// Avisos por segundo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Speed(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Slow,
    Fair,
    Fast,
    /// Tantos avisos que el procesador también los nota.
    Extreme,
}
impl Speed {
    /// Milisegundos que puede tardar, como mucho, en contar un movimiento.
    pub fn delay(self) -> f32 {
        1000. / self.0.max(1) as f32
    }
    pub fn level(self) -> Level {
        match self.0 {
            0..400 => Level::Slow,
            400..900 => Level::Fair,
            900..3500 => Level::Fast,
            _ => Level::Extreme,
        }
    }
    /// Ajusta una medida al ritmo de fábrica al que se parece, si hay alguno.
    fn near(rate: f32) -> Self {
        let known = STANDARD
            .into_iter()
            .find(|&s| (rate / s as f32 - 1.).abs() <= TOLERANCE);
        Self(known.unwrap_or(((rate / 10.).round() * 10.) as u32))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Idle,
    /// Avisos por segundo del último tramo y parte completada, de 0 a 1.
    Running(f32, f32),
    Done(Speed),
    /// Se acabó el tiempo sin movimiento suficiente.
    Still,
    /// La ventana dejó de estar delante.
    Left,
    Failed,
}

#[derive(Default)]
pub struct Test {
    pub phase: Phase,
    run: Option<Run>,
}
/// Prueba en marcha. Al soltarla, el hilo que escucha termina solo.
struct Run {
    stop: Arc<AtomicBool>,
    inbox: Receiver<Phase>,
}
impl Drop for Run {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
impl Test {
    pub fn running(&self) -> bool {
        self.run.is_some()
    }
    pub fn start(&mut self, notify: Notify) {
        // Las pruebas automáticas no escuchan el mouse de verdad.
        if self.running() || cfg!(test) {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, inbox) = mpsc::channel();
        self.phase = Phase::Running(0., 0.);
        self.run = Some(Run {
            stop: stop.clone(),
            inbox,
        });
        thread::spawn(move || {
            listen(&stop, |phase| {
                let _ = tx.send(phase);
                if let Some(wake) = &notify {
                    wake();
                }
            });
        });
    }
    /// La detiene quien la empezó.
    pub fn cancel(&mut self) {
        if self.run.take().is_some() {
            self.phase = Phase::Idle;
        }
    }
    /// La ventana perdió el foco: lo que midiera ahora no valdría.
    pub fn leave(&mut self) {
        if self.run.take().is_some() {
            self.phase = Phase::Left;
        }
    }
    pub fn poll(&mut self) -> bool {
        let Some(run) = &self.run else {
            return false;
        };
        let mut changed = false;
        loop {
            self.phase = match run.inbox.try_recv() {
                Ok(phase) => phase,
                Err(TryRecvError::Empty) => return changed,
                Err(TryRecvError::Disconnected) => Phase::Failed,
            };
            changed = true;
            if !matches!(self.phase, Phase::Running(..)) {
                self.run = None;
                return true;
            }
        }
    }
}

/// Avisos de cada mouse en el tramo actual y ritmo de los tramos con movimiento.
#[derive(Default)]
struct Tally {
    now: Vec<(isize, u32)>,
    moving: Vec<f32>,
}
impl Tally {
    fn hear(&mut self, mouse: isize) {
        // Un panel táctil o un programa que mueve el cursor no trae dispositivo.
        if mouse == 0 {
            return;
        }
        match self.now.iter_mut().find(|(id, _)| *id == mouse) {
            Some((_, count)) => *count += 1,
            None => self.now.push((mouse, 1)),
        }
    }
    /// Cierra el tramo y devuelve su ritmo. Con dos mouse cuenta el más activo.
    fn close(&mut self, span: Duration) -> f32 {
        let most = self.now.drain(..).map(|(_, count)| count).max();
        let rate = most.unwrap_or(0) as f32 / span.as_secs_f32();
        if rate >= MOVING {
            self.moving.push(rate);
        }
        rate
    }
    fn share(&self) -> f32 {
        self.moving.len() as f32 / ENOUGH as f32
    }
    /// Un movimiento lento avisa menos, así que decide lo más alto que se repite.
    fn speed(&self, least: usize) -> Option<Speed> {
        if self.moving.len() < least {
            return None;
        }
        let mut rates = self.moving.clone();
        rates.sort_by(f32::total_cmp);
        Some(Speed::near(rates[(rates.len() - 1) * 9 / 10]))
    }
}

/// Cuenta avisos hasta tener bastantes, agotar el tiempo o recibir `stop`.
fn listen(stop: &AtomicBool, report: impl Fn(Phase)) {
    let Ok(_ear) = Ear::open() else {
        return report(Phase::Failed);
    };
    let mut tally = Tally::default();
    // Caben más avisos de los que un mouse de 8000 Hz manda entre dos lecturas.
    let mut buffer = vec![0u64; 8192];
    let start = Instant::now();
    let mut slice = start;
    while !stop.load(Ordering::Relaxed) {
        thread::sleep(Duration::from_millis(5));
        drain(&mut buffer, |mouse| tally.hear(mouse));
        let span = slice.elapsed();
        if span < SLICE {
            continue;
        }
        slice = Instant::now();
        let rate = tally.close(span);
        if let Some(speed) = tally.speed(ENOUGH) {
            return report(Phase::Done(speed));
        }
        if start.elapsed() >= LIMIT {
            return report(tally.speed(FEW).map_or(Phase::Still, Phase::Done));
        }
        report(Phase::Running(rate, tally.share()));
    }
}

/// Ventana invisible que recibe los avisos del mouse mientras existe.
struct Ear(HWND);
impl Ear {
    fn open() -> windows::core::Result<Self> {
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Message"),
                None,
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )?
        };
        let ear = Self(window);
        register(RAWINPUTDEVICE_FLAGS(0), window)?;
        Ok(ear)
    }
}
impl Drop for Ear {
    fn drop(&mut self) {
        let _ = register(RIDEV_REMOVE, HWND::default());
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
fn register(flags: RAWINPUTDEVICE_FLAGS, target: HWND) -> windows::core::Result<()> {
    // Página 1 y uso 2 son «cualquier mouse» en la norma de dispositivos USB.
    let mouse = RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: 2,
        dwFlags: flags,
        hwndTarget: target,
    };
    unsafe { RegisterRawInputDevices(&[mouse], size_of_val(&mouse) as u32) }
}

/// Vacía los avisos pendientes y dice de qué mouse viene cada uno.
fn drain(buffer: &mut [u64], mut hear: impl FnMut(isize)) {
    const HEAD: usize = size_of::<RAWINPUTHEADER>();
    let room = size_of_val(buffer);
    let base = buffer.as_mut_ptr().cast::<u8>();
    loop {
        let mut bytes = room as u32;
        // SAFETY: el búfer está alineado a 8 bytes y `bytes` dice cuánto mide.
        let count = unsafe { GetRawInputBuffer(Some(base.cast()), &mut bytes, HEAD as u32) };
        if count == 0 || count == u32::MAX {
            return;
        }
        let mut at = 0;
        for _ in 0..count {
            if at + HEAD > room {
                return;
            }
            // SAFETY: Windows deja los avisos seguidos y alineados a 8 bytes, y
            // la cabecera de este cae entera dentro del búfer.
            let head = unsafe { base.add(at).cast::<RAWINPUTHEADER>().read() };
            if head.dwType == RIM_TYPEMOUSE.0 {
                hear(head.hDevice.0 as isize);
            }
            at += (head.dwSize as usize).max(HEAD).next_multiple_of(8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Una prueba simulada: avisos por tramo de 100 ms.
    fn measure(slices: impl IntoIterator<Item = u32>) -> Tally {
        let mut tally = Tally::default();
        for count in slices {
            (0..count).for_each(|_| tally.hear(1));
            tally.close(SLICE);
        }
        tally
    }

    #[test]
    fn every_factory_rate_is_recognised() {
        for rate in STANDARD {
            // Ni el reparto entre tramos ni un par de tirones cambian el resultado.
            let steady = rate / 10;
            let slices = (0..ENOUGH as u32 + 2).map(|i| match i {
                3 | 11 => steady / 3,
                _ => steady + i % 2,
            });
            assert_eq!(measure(slices).speed(ENOUGH), Some(Speed(rate)));
        }
        // Un ritmo que no es de fábrica se enseña tal cual, redondeado.
        assert_eq!(Speed::near(703.), Speed(700));
        assert_eq!(Speed::near(905.), Speed(1000));
    }

    #[test]
    fn a_still_mouse_has_no_rate() {
        assert_eq!(measure([0; 60]).speed(FEW), None);
        assert_eq!(measure([4; 60]).share(), 0.);
        // Con poco movimiento se espera, y al final basta con unos tramos.
        let short = measure([100; 10]);
        assert_eq!(short.speed(ENOUGH), None);
        assert_eq!(short.speed(FEW), Some(Speed(1000)));
        assert!((short.share() - 0.4).abs() < 0.001);
    }

    #[test]
    fn touchpads_do_not_count_and_the_busiest_mouse_wins() {
        let mut tally = Tally::default();
        for _ in 0..ENOUGH {
            (0..200).for_each(|_| tally.hear(0));
            (0..12).for_each(|_| tally.hear(7));
            (0..100).for_each(|_| tally.hear(8));
            assert_eq!(tally.close(SLICE).round(), 1000.);
        }
        assert_eq!(tally.speed(ENOUGH), Some(Speed(1000)));
    }

    #[test]
    fn levels_and_delays_match_the_numbers_shown() {
        let level = |hz| Speed(hz).level();
        assert_eq!([level(125), level(250)], [Level::Slow; 2]);
        assert_eq!(level(500), Level::Fair);
        assert_eq!([level(1000), level(2000)], [Level::Fast; 2]);
        assert_eq!([level(4000), level(8000)], [Level::Extreme; 2]);
        assert_eq!(Speed(125).delay(), 8.);
        assert_eq!(Speed(1000).delay(), 1.);
    }

    #[test]
    fn the_test_ends_with_its_page() {
        let mut test = Test::default();
        test.start(None);
        assert!(!test.running() && test.phase == Phase::Idle);
        let (tx, inbox) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        test.run = Some(Run {
            stop: stop.clone(),
            inbox,
        });
        tx.send(Phase::Running(990., 0.5)).unwrap();
        assert!(test.poll() && test.running());
        test.leave();
        assert!(stop.load(Ordering::Relaxed) && test.phase == Phase::Left);
        // Sin una prueba en marcha, parar no borra el último resultado.
        test.phase = Phase::Done(Speed(1000));
        test.cancel();
        test.leave();
        assert_eq!(test.phase, Phase::Done(Speed(1000)));
    }

    /// Escucha el mouse de verdad unos segundos, solo si la consola está delante:
    /// `cargo test -- --ignored rate_of_this_mouse --nocapture`.
    #[test]
    #[ignore = "Hay que mover el mouse"]
    fn rate_of_this_mouse() {
        listen(&AtomicBool::new(false), |phase| println!("{phase:?}"));
    }
}
