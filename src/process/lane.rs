//! Carril para el juego. Mientras dura el Perfil FPS, las apps en segundo plano
//! trabajan en unos pocos núcleos y piden turno después en la gráfica, así que
//! el juego encuentra el resto libre. Son preferencias documentadas por proceso:
//! no necesitan permisos de administrador, no tocan el juego y desaparecen al
//! terminar la sesión o al cerrar la app.
use std::sync::OnceLock;
use windows::{
    Wdk::Graphics::Direct3D::{
        D3DKMT_SCHEDULINGPRIORITYCLASS, D3DKMT_SCHEDULINGPRIORITYCLASS_BELOW_NORMAL,
        D3DKMT_SCHEDULINGPRIORITYCLASS_NORMAL, D3DKMTGetProcessSchedulingPriorityClass,
        D3DKMTSetProcessSchedulingPriorityClass,
    },
    Win32::{
        Foundation::HANDLE,
        System::{
            SystemInformation::{GetSystemCpuSetInformation, SYSTEM_CPU_SET_INFORMATION},
            Threading::{GetCurrentProcess, GetProcessDefaultCpuSets, SetProcessDefaultCpuSets},
        },
    },
};

/// Con menos núcleos el juego necesita que las demás apps terminen pronto.
const MIN_CORES: usize = 4;
/// Más núcleos que estos no hacen falta para apps en segundo plano.
const MAX_SHARED: usize = 4;

/// Un procesador lógico tal como lo describe Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cpu {
    id: u32,
    core: (u16, u8),
    /// 0 en los núcleos de bajo consumo de los procesadores híbridos.
    class: u8,
}

/// Reparto de núcleos de este equipo.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Split {
    /// Procesadores lógicos que usarán las apps en segundo plano.
    shared: Vec<u32>,
    pub reserved: usize,
    pub cores: usize,
}

fn cpus() -> Vec<Cpu> {
    let mut bytes = 0;
    unsafe {
        let me = Some(GetCurrentProcess());
        let _ = GetSystemCpuSetInformation(None, 0, &mut bytes, me, None);
        // u64 alinea las estructuras, que incluyen un campo de 64 bits.
        let mut buffer = vec![0u64; (bytes as usize).div_ceil(8)];
        let start = buffer.as_mut_ptr().cast::<u8>();
        if bytes == 0
            || !GetSystemCpuSetInformation(Some(start.cast()), bytes, &mut bytes, me, None)
                .as_bool()
        {
            return vec![];
        }
        let mut found = vec![];
        let mut at = 0;
        while at + size_of::<SYSTEM_CPU_SET_INFORMATION>() <= bytes as usize {
            let item = &*start.add(at).cast::<SYSTEM_CPU_SET_INFORMATION>();
            if item.Size == 0 {
                break;
            }
            let set = item.Anonymous.CpuSet;
            found.push(Cpu {
                id: set.Id,
                core: (set.Group, set.CoreIndex),
                class: set.EfficiencyClass,
            });
            at += item.Size as usize;
        }
        found
    }
}

/// Un cuarto de los núcleos para las apps: primero los de bajo consumo y,
/// entre iguales, los últimos, porque Windows suele empezar por los primeros.
fn split(cpus: &[Cpu]) -> Split {
    let mut cores: Vec<_> = cpus.iter().map(|c| (c.class, c.core)).collect();
    cores.sort_by_key(|&(class, core)| (class, std::cmp::Reverse(core)));
    cores.dedup();
    let total = cores.len();
    if total < MIN_CORES {
        return Split::default();
    }
    let count = ((total as f32 / 4.).round() as usize).clamp(1, MAX_SHARED);
    let chosen: Vec<_> = cores[..count].iter().map(|&(_, core)| core).collect();
    Split {
        shared: cpus
            .iter()
            .filter(|c| chosen.contains(&c.core))
            .map(|c| c.id)
            .collect(),
        reserved: total - count,
        cores: total,
    }
}

/// El reparto no cambia mientras la app está abierta.
pub fn plan() -> &'static Split {
    static PLAN: OnceLock<Split> = OnceLock::new();
    PLAN.get_or_init(|| split(&cpus()))
}

fn assigned(h: HANDLE) -> Option<Vec<u32>> {
    let mut count = 0;
    unsafe {
        // Sin preferencia devuelve éxito y cero elementos.
        if GetProcessDefaultCpuSets(h, None, &mut count).as_bool() {
            return Some(vec![]);
        }
        let mut ids = vec![0; count as usize];
        if count == 0 || !GetProcessDefaultCpuSets(h, Some(&mut ids), &mut count).as_bool() {
            return None;
        }
        ids.truncate(count as usize);
        ids.sort_unstable();
        Some(ids)
    }
}
fn gpu_class(h: HANDLE) -> Option<D3DKMT_SCHEDULINGPRIORITYCLASS> {
    let mut class = D3DKMT_SCHEDULINGPRIORITYCLASS::default();
    unsafe { D3DKMTGetProcessSchedulingPriorityClass(h, &mut class) }
        .is_ok()
        .then_some(class)
}
fn set_gpu(h: HANDLE, class: D3DKMT_SCHEDULINGPRIORITYCLASS) -> bool {
    unsafe { D3DKMTSetProcessSchedulingPriorityClass(h, class) }.is_ok()
        && gpu_class(h) == Some(class)
}

/// Lo que se cambió en una app, para deshacerlo exactamente.
#[derive(Debug, Default)]
pub struct Lane {
    pub cores: bool,
    pub gpu: bool,
}
impl Lane {
    /// Solo actúa sobre apps con los valores normales de Windows: si la app o
    /// el usuario eligieron otros, se respetan.
    pub fn apply(h: HANDLE) -> Self {
        let mut lane = Self::default();
        let shared = &plan().shared;
        if !shared.is_empty() && assigned(h).is_some_and(|now| now.is_empty()) {
            lane.cores = unsafe { SetProcessDefaultCpuSets(h, Some(shared)) }.as_bool();
        }
        if gpu_class(h) == Some(D3DKMT_SCHEDULINGPRIORITYCLASS_NORMAL) {
            lane.gpu = set_gpu(h, D3DKMT_SCHEDULINGPRIORITYCLASS_BELOW_NORMAL);
        }
        lane
    }
    /// Devuelve `false` si queda algo por restaurar.
    pub fn restore(&mut self, h: HANDLE) -> bool {
        if self.cores {
            let ours = assigned(h).is_some_and(|mut now| {
                let mut shared = plan().shared.clone();
                shared.sort_unstable();
                now.sort_unstable();
                now == shared
            });
            if ours && !unsafe { SetProcessDefaultCpuSets(h, None) }.as_bool() {
                return false;
            }
            self.cores = false;
        }
        if self.gpu {
            if gpu_class(h) == Some(D3DKMT_SCHEDULINGPRIORITYCLASS_BELOW_NORMAL)
                && !set_gpu(h, D3DKMT_SCHEDULINGPRIORITYCLASS_NORMAL)
            {
                return false;
            }
            self.gpu = false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine(cores: u8, threads: u32, class: impl Fn(u8) -> u8) -> Vec<Cpu> {
        (0..u32::from(cores) * threads)
            .map(|i| {
                let core = (i / threads) as u8;
                Cpu {
                    id: 256 + i,
                    core: (0, core),
                    class: class(core),
                }
            })
            .collect()
    }

    #[test]
    fn game_keeps_most_cores() {
        let six = split(&machine(6, 2, |_| 0));
        assert_eq!((six.reserved, six.cores), (4, 6));
        // Los dos últimos núcleos, con sus dos hilos cada uno.
        assert_eq!(six.shared, [264, 265, 266, 267]);
        let four = split(&machine(4, 1, |_| 0));
        assert_eq!((four.reserved, four.shared.len()), (3, 1));
        assert_eq!(split(&machine(32, 2, |_| 0)).shared.len(), 8);
    }

    #[test]
    fn small_processors_are_left_alone() {
        assert_eq!(split(&machine(2, 2, |_| 0)), Split::default());
        assert_eq!(split(&[]), Split::default());
    }

    #[test]
    fn hybrid_processors_share_their_efficient_cores() {
        // Seis núcleos rápidos y ocho de bajo consumo.
        let hybrid = split(&machine(14, 1, |core| u8::from(core < 6)));
        assert_eq!(hybrid.shared, [266, 267, 268, 269]);
        assert_eq!(hybrid.reserved, 10);
    }

    #[test]
    fn own_process_round_trip() {
        // Solo afecta a este proceso de prueba y se deshace al momento.
        let me = unsafe { GetCurrentProcess() };
        let before = (assigned(me), gpu_class(me));
        let mut lane = Lane::apply(me);
        println!("carril: {lane:?} · {:?}", plan());
        if lane.cores {
            assert!(assigned(me).is_some_and(|now| !now.is_empty()));
        }
        assert!(lane.restore(me));
        assert_eq!((assigned(me), gpu_class(me)), before);
    }
}
