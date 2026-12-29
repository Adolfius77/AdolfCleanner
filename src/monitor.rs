//! Lecturas puntuales del sistema. Los gráficos usan solo muestras observadas.
use crate::i18n::{decimal, units};
use std::{collections::VecDeque, path::PathBuf};
use windows::{
    Win32::{
        Foundation::FILETIME,
        Storage::FileSystem::GetDiskFreeSpaceExW,
        System::{SystemInformation::*, Threading::GetSystemTimes},
    },
    core::HSTRING,
};

pub fn ticks(t: FILETIME) -> u64 {
    ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64
}

pub fn windows_dir() -> Option<PathBuf> {
    let mut buf = [0; 1024];
    let n = unsafe { GetWindowsDirectoryW(Some(&mut buf)) } as usize;
    if n == 0 || n >= buf.len() {
        return None;
    }
    Some(String::from_utf16(&buf[..n]).ok()?.into())
}

pub fn size(n: u64) -> String {
    let (mut x, mut step, units) = (n as f64, 0, units());
    while x >= 1024. && step + 1 < units.len() {
        x /= 1024.;
        step += 1;
    }
    let digits = usize::from(x < 10. && step > 0);
    format!("{} {}", decimal(x, digits), units[step])
}

#[derive(Clone, Copy, Default)]
pub struct Capacity {
    pub used: u64,
    pub total: u64,
}
impl Capacity {
    pub fn percent(self) -> f32 {
        100.0 * self.used as f32 / self.total.max(1) as f32
    }
    pub fn free(self) -> u64 {
        self.total.saturating_sub(self.used)
    }
}

/// Media y pico de una lectura a lo largo de un rato.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gauge {
    sum: f32,
    peak: f32,
    count: u32,
}
impl Gauge {
    pub fn add(&mut self, value: Option<f32>) {
        if let Some(v) = value {
            self.sum += v;
            self.peak = self.peak.max(v);
            self.count += 1;
        }
    }
    pub fn average(self) -> Option<f32> {
        (self.count > 0).then(|| self.sum / self.count as f32)
    }
    pub fn peak(self) -> Option<f32> {
        (self.count > 0).then_some(self.peak)
    }
    pub fn count(self) -> u32 {
        self.count
    }
}

#[derive(Clone, Copy)]
struct Times {
    idle: u64,
    total: u64,
}
pub fn total_ticks() -> Option<u64> {
    Times::read().map(|v| v.total)
}

impl Times {
    fn read() -> Option<Self> {
        let (mut idle, mut kernel, mut user) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).ok()? };
        Some(Self {
            idle: ticks(idle),
            total: ticks(kernel) + ticks(user),
        })
    }
    fn load(self, previous: Self) -> Option<f32> {
        let all = self.total.checked_sub(previous.total)?;
        let idle = self.idle.checked_sub(previous.idle)?;
        (all > 0).then(|| 100. * all.saturating_sub(idle) as f32 / all as f32)
    }
}

/// Puntos que guarda cada gráfico: un minuto con lecturas cada segundo.
pub const HISTORY: usize = 60;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Metric {
    Cpu,
    Ram,
    Gpu,
}
impl Metric {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cpu => "Procesador",
            Self::Ram => "Memoria RAM",
            Self::Gpu => "Gráfica",
        }
    }
    pub fn readings(self, m: &Monitor) -> &VecDeque<f32> {
        match self {
            Self::Cpu => &m.cpu_line,
            Self::Ram => &m.mem_line,
            Self::Gpu => &m.gpu_line,
        }
    }
    pub fn current(self, m: &Monitor) -> Option<f32> {
        match self {
            Self::Cpu => m.cpu,
            Self::Ram => m.memory.map(Capacity::percent),
            Self::Gpu => m.gpu,
        }
    }
    pub fn stats(self, m: &Monitor, n: usize) -> Option<(f32, f32)> {
        let line = self.readings(m);
        let count = line.len().min(n);
        if count == 0 {
            return None;
        }
        let (sum, peak) = line
            .iter()
            .rev()
            .take(count)
            .fold((0., 0f32), |(sum, peak), &v| (sum + v, peak.max(v)));
        Some((sum / count as f32, peak))
    }
}

#[derive(Default)]
pub struct Monitor {
    last_sample: Option<std::time::Instant>,
    /// Lecturas tomadas hasta ahora. La interfaz lo usa para animar cada punto nuevo.
    pub samples: u64,
    previous: Option<Times>,
    pub cpu: Option<f32>,
    pub memory: Option<Capacity>,
    pub disk: Option<Capacity>,
    pub drive: String,
    pub cpu_line: VecDeque<f32>,
    pub mem_line: VecDeque<f32>,
    /// Uso de la GPU más ocupada y su memoria de vídeo dedicada.
    pub gpu: Option<f32>,
    pub vram: Option<Capacity>,
    pub gpu_line: VecDeque<f32>,
    /// Temperatura de la GPU principal en °C, si el controlador la ofrece.
    pub gpu_temp: Option<f32>,
    meter: Option<crate::gpu::Meter>,
    thermal: Option<Option<crate::gpu::Thermal>>,
    /// Memoria de vídeo de la GPU principal; se lee una sola vez.
    vram_total: Option<Option<u64>>,
}

impl Monitor {
    pub fn sample(&mut self) {
        #[cfg(test)]
        if let Some(example) = crate::example::monitor() {
            *self = example;
            return;
        }
        // Navegar o pulsar F5 dos veces seguidas puede devolver exactamente los mismos
        // contadores del sistema. Conservamos la lectura anterior en ese intervalo.
        if self
            .last_sample
            .is_some_and(|t| t.elapsed().as_millis() < 100)
        {
            return;
        }
        self.last_sample = Some(std::time::Instant::now());
        let now = Times::read();
        self.cpu = now.zip(self.previous).and_then(|(a, b)| a.load(b));
        self.previous = now;
        let mut m = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        self.memory = unsafe { GlobalMemoryStatusEx(&mut m) }
            .ok()
            .map(|_| Capacity {
                used: m.ullTotalPhys.saturating_sub(m.ullAvailPhys),
                total: m.ullTotalPhys,
            });
        if let Some(dir) = windows_dir() {
            self.drive = dir.to_string_lossy().chars().take(2).collect();
            let (mut free, mut total) = (0, 0);
            self.disk = unsafe {
                GetDiskFreeSpaceExW(
                    &HSTRING::from(dir.as_os_str()),
                    Some(&mut free),
                    Some(&mut total),
                    None,
                )
            }
            .ok()
            .map(|_| Capacity {
                used: total.saturating_sub(free),
                total,
            });
        }
        self.sample_gpu();
        self.samples += 1;
        for (history, value) in [
            (&mut self.cpu_line, self.cpu),
            (&mut self.mem_line, self.memory.map(Capacity::percent)),
            (&mut self.gpu_line, self.gpu),
        ] {
            if let Some(v) = value {
                if history.len() >= HISTORY {
                    history.pop_front();
                }
                history.push_back(v);
            }
        }
    }
}

impl Monitor {
    fn sample_gpu(&mut self) {
        let total = *self.vram_total.get_or_insert_with(|| {
            crate::optimize::advice::adapters()
                .first()
                .map(|g| g.vram)
                // Las gráficas integradas apenas tienen memoria propia que mostrar.
                .filter(|&v| v >= 512 << 20)
        });
        if self.meter.is_none() && self.samples == 0 {
            self.meter = crate::gpu::Meter::open();
        }
        self.gpu_temp = self
            .thermal
            .get_or_insert_with(crate::gpu::Thermal::open)
            .as_ref()
            .and_then(crate::gpu::Thermal::read);
        let Some(meter) = self.meter.as_mut() else {
            return;
        };
        let (load, used) = meter.sample();
        // La primera lectura de un contador de tasa no tiene valor todavía.
        self.gpu = load.filter(|_| self.samples > 0);
        self.vram = total.zip(used).map(|(total, used)| Capacity {
            used: used.min(total),
            total,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gauge_ignores_missing_readings() {
        let mut g = Gauge::default();
        assert_eq!(g.average(), None);
        g.add(Some(20.));
        g.add(None);
        g.add(Some(60.));
        assert_eq!((g.average(), g.peak()), (Some(40.), Some(60.)));
    }
    #[test]
    fn statistics_use_only_available_recent_values() {
        let mut m = Monitor::default();
        assert_eq!(Metric::Gpu.stats(&m, 60), None);
        m.cpu_line.extend([95., 15., 20., 40.]);
        assert_eq!(Metric::Cpu.stats(&m, 3), Some((25., 40.)));
        assert_eq!(Metric::Cpu.stats(&m, 60), Some((42.5, 95.)));
        assert_eq!(Metric::Cpu.stats(&m, 0), None);
        assert_eq!(Metric::Ram.stats(&m, 3), None);
    }
    #[test]
    fn cpu_excludes_idle_and_zero_intervals() {
        let a = Times {
            idle: 10,
            total: 20,
        };
        assert_eq!(a.load(a), None);
        assert_eq!(
            Times {
                idle: 85,
                total: 120
            }
            .load(a),
            Some(25.0)
        );
    }
    #[test]
    fn memory_units() {
        assert_eq!(size(1572864), "1.5 MB");
        assert_eq!(size(0), "0 B");
    }
}
