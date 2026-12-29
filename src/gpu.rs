//! Uso de la GPU con los contadores de rendimiento de Windows, los mismos que
//! muestra el Administrador de tareas. Solo lee datos y no necesita permisos.
use std::collections::HashMap;
use windows::{
    Win32::System::Performance::{
        PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
        PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
        PdhOpenQueryW,
    },
    core::{PCWSTR, w},
};

/// Temperatura de la GPU principal, la misma que muestra el Administrador de
/// tareas. Windows la ofrece en controladores WDDM 2.4 o posteriores.
pub struct Thermal {
    adapter: u32,
}

/// Abre la GPU con más memoria dedicada. Hay que cerrarla con `close`.
fn open_main() -> Option<u32> {
    use windows::Wdk::Graphics::Direct3D::{D3DKMT_OPENADAPTERFROMLUID, D3DKMTOpenAdapterFromLuid};
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1,
    };
    let factory = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }.ok()?;
    let luid = (0..16)
        .map_while(|i| unsafe { factory.EnumAdapters1(i) }.ok())
        .filter_map(|a| unsafe { a.GetDesc1() }.ok())
        .filter(|d| d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0 && d.VendorId != 0x1414)
        .max_by_key(|d| d.DedicatedVideoMemory)?
        .AdapterLuid;
    let mut open = D3DKMT_OPENADAPTERFROMLUID {
        AdapterLuid: luid,
        hAdapter: 0,
    };
    unsafe { D3DKMTOpenAdapterFromLuid(&mut open) }
        .is_ok()
        .then_some(open.hAdapter)
}
fn close(adapter: u32) {
    use windows::Wdk::Graphics::Direct3D::{D3DKMT_CLOSEADAPTER, D3DKMTCloseAdapter};
    let _ = unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: adapter }) };
}

/// Programación de GPU acelerada por hardware: si está en marcha, o `None` si
/// la gráfica o su controlador no la admiten.
pub fn scheduler() -> Option<bool> {
    use windows::Wdk::Graphics::Direct3D::{
        D3DKMT_QUERYADAPTERINFO, D3DKMTQueryAdapterInfo, KMTQAITYPE_WDDM_2_7_CAPS,
    };
    const SUPPORTED: u32 = 1;
    const ENABLED: u32 = 2;
    let adapter = open_main()?;
    let mut caps = 0u32;
    let mut query = D3DKMT_QUERYADAPTERINFO {
        hAdapter: adapter,
        Type: KMTQAITYPE_WDDM_2_7_CAPS,
        pPrivateDriverData: (&raw mut caps).cast(),
        PrivateDriverDataSize: size_of::<u32>() as u32,
    };
    let read = unsafe { D3DKMTQueryAdapterInfo(&mut query) }.is_ok();
    close(adapter);
    (read && caps & SUPPORTED != 0).then_some(caps & ENABLED != 0)
}

impl Thermal {
    /// `None` si el controlador no da la temperatura.
    pub fn open() -> Option<Self> {
        let thermal = Self {
            adapter: open_main()?,
        };
        thermal.read().map(|_| thermal)
    }

    /// Grados Celsius. Un cero indica que el controlador no informa del valor.
    pub fn read(&self) -> Option<f32> {
        use windows::Wdk::Graphics::Direct3D::{
            D3DKMT_ADAPTER_PERFDATA, D3DKMT_QUERYADAPTERINFO, D3DKMTQueryAdapterInfo,
            KMTQAITYPE_ADAPTERPERFDATA,
        };
        let mut data = D3DKMT_ADAPTER_PERFDATA::default();
        let mut query = D3DKMT_QUERYADAPTERINFO {
            hAdapter: self.adapter,
            Type: KMTQAITYPE_ADAPTERPERFDATA,
            pPrivateDriverData: (&raw mut data).cast(),
            PrivateDriverDataSize: size_of::<D3DKMT_ADAPTER_PERFDATA>() as u32,
        };
        if unsafe { D3DKMTQueryAdapterInfo(&mut query) }.is_err() {
            return None;
        }
        celsius(data.Temperature)
    }
}

impl Drop for Thermal {
    fn drop(&mut self) {
        close(self.adapter);
    }
}

/// Windows da décimas de grado. Fuera de 1–150 °C la lectura no es fiable.
fn celsius(deci: u32) -> Option<f32> {
    let c = deci as f32 / 10.;
    (1. ..=150.).contains(&c).then_some(c)
}

/// Más instancias que esto indica datos anómalos y la lectura se descarta.
const MAX_ITEMS: u32 = 8192;

pub struct Meter {
    query: PDH_HQUERY,
    engines: PDH_HCOUNTER,
    memory: PDH_HCOUNTER,
}

impl Meter {
    pub fn open() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != 0 {
            return None;
        }
        let mut meter = Self {
            query,
            engines: PDH_HCOUNTER::default(),
            memory: PDH_HCOUNTER::default(),
        };
        let ok = unsafe {
            PdhAddEnglishCounterW(
                query,
                w!("\\GPU Engine(*)\\Utilization Percentage"),
                0,
                &mut meter.engines,
            ) == 0
                && PdhAddEnglishCounterW(
                    query,
                    w!("\\GPU Adapter Memory(*)\\Dedicated Usage"),
                    0,
                    &mut meter.memory,
                ) == 0
        };
        // Drop cierra la consulta si algún contador no existe en este equipo.
        ok.then_some(meter)
    }

    /// Porcentaje de uso y memoria de vídeo dedicada en uso, en bytes.
    pub fn sample(&mut self) -> (Option<f32>, Option<u64>) {
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return (None, None);
        }
        let load = values(self.engines).map(|items| busiest_engine(&items));
        let used = values(self.memory)
            .and_then(|items| items.iter().map(|(_, v)| *v).reduce(f64::max))
            .map(|v| v.max(0.) as u64);
        (load, used)
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}

/// Valores válidos de cada instancia del contador.
fn values(counter: PDH_HCOUNTER) -> Option<Vec<(String, f64)>> {
    let (mut bytes, mut count) = (0u32, 0u32);
    let rc = unsafe {
        PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, None)
    };
    if rc != PDH_MORE_DATA || count == 0 || count > MAX_ITEMS {
        return None;
    }
    // u64 asegura la alineación de los elementos dentro del búfer.
    let mut buffer = vec![0u64; (bytes as usize).div_ceil(8)];
    let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    let rc = unsafe {
        PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, Some(items))
    };
    if rc != 0 || count > MAX_ITEMS {
        return None;
    }
    let slice = unsafe { std::slice::from_raw_parts(items, count as usize) };
    Some(
        slice
            .iter()
            .filter(|i| i.FmtValue.CStatus == 0)
            .filter_map(|i| {
                let name = unsafe { i.szName.to_string() }.ok()?;
                Some((name, unsafe { i.FmtValue.Anonymous.doubleValue }))
            })
            .collect(),
    )
}

/// Como el Administrador de tareas: se suma el uso de cada motor entre todos
/// los procesos y la GPU marca el del motor más ocupado.
fn busiest_engine(items: &[(String, f64)]) -> f32 {
    let mut engines: HashMap<&str, f64> = HashMap::new();
    for (name, value) in items {
        // «pid_1234_luid_..._eng_0_engtype_3D»: el motor es lo que sigue al pid.
        let engine = name.find("_luid_").map_or(name.as_str(), |i| &name[i..]);
        *engines.entry(engine).or_default() += value.max(0.);
    }
    engines.values().copied().fold(0., f64::max).min(100.) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temperature_comes_in_tenths() {
        assert_eq!(super::celsius(545), Some(54.5));
        assert_eq!(super::celsius(0), None);
        assert_eq!(super::celsius(9999), None);
    }
    /// Lectura real de este equipo: `cargo test -- --ignored temperature_of_this_pc`.
    #[test]
    #[ignore]
    fn temperature_of_this_pc() {
        let t = Thermal::open().and_then(|t| t.read());
        println!("GPU: {t:?} °C");
    }
    #[test]
    fn busiest_engine_sums_processes() {
        let item = |pid: u32, eng: u32, v: f64| {
            (
                format!("pid_{pid}_luid_0x0_0x1_phys_0_eng_{eng}_engtype_3D"),
                v,
            )
        };
        let items = [item(1, 0, 30.), item(2, 0, 25.), item(3, 1, 40.)];
        assert_eq!(busiest_engine(&items), 55.);
        assert_eq!(busiest_engine(&[item(1, 0, 90.), item(2, 0, 30.)]), 100.);
        assert_eq!(busiest_engine(&[]), 0.);
    }
}
