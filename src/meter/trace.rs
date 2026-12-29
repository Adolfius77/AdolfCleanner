//! Escucha los fotogramas de un proceso con el seguimiento de eventos de
//! Windows, igual que las herramientas profesionales. No abre el juego, no le
//! inyecta nada y no lee su memoria. Windows exige permiso de administrador.
use super::{
    Failure, Sink,
    frames::{Api, Picker},
};
use std::{ffi::c_void, mem::offset_of, sync::Arc, thread::JoinHandle};
use windows::{
    Win32::{
        Foundation::{ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_SUCCESS},
        System::Diagnostics::Etw::*,
    },
    core::{GUID, PCWSTR, PWSTR, w},
};

const NAME: PCWSTR = w!("AdolfCleanner.Medidor");
const DXGI: GUID = GUID::from_u128(0xca11c036_0102_4a2d_a6ad_f03cfed5d3c9);
const D3D9: GUID = GUID::from_u128(0x783aca0a_790e_4d7f_8451_aa850511c6b9);
const KERNEL: GUID = GUID::from_u128(0x802ec45a_1e99_4b83_9920_87c98277ba9d);

/// Proveedor, palabra clave, eventos que interesan y si admite filtrar por
/// proceso. Los identificadores son los que publica PresentMon.
const PROVIDERS: [(&GUID, u64, &[u16], bool); 3] = [
    (&DXGI, 0x8000_0000_0000_0002, &[0x2a, 0x37], true),
    (&D3D9, 0x8000_0000_0000_0002, &[0x01], true),
    (&KERNEL, 0x0800_0001, &[0xb8], false),
];
/// `DXGI_PRESENT_TEST`: el juego solo pregunta si está a pantalla completa.
const PRESENT_TEST: u32 = 1;

/// `EVENT_TRACE_PROPERTIES` seguido del nombre de la sesión.
#[repr(C)]
struct Properties {
    base: EVENT_TRACE_PROPERTIES,
    name: [u16; 64],
}
impl Properties {
    fn new() -> Self {
        let mut p = Self {
            base: Default::default(),
            name: [0; 64],
        };
        p.base.Wnode.BufferSize = size_of::<Self>() as u32;
        p.base.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        // Reloj de alta precisión.
        p.base.Wnode.ClientContext = 1;
        p.base.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
        p.base.BufferSize = 64;
        p.base.MinimumBuffers = 8;
        p.base.MaximumBuffers = 32;
        p.base.FlushTimer = 1;
        p.base.LoggerNameOffset = offset_of!(Self, name) as u32;
        p
    }
}

/// Lista de eventos de `EVENT_FILTER_EVENT_ID` con sitio para dos.
#[repr(C)]
struct Events {
    only: bool,
    reserved: u8,
    count: u16,
    ids: [u16; 2],
}

struct Listener {
    pid: u32,
    picker: Picker,
    sink: Arc<Sink>,
}
impl Listener {
    fn event(&mut self, record: &EVENT_RECORD) {
        let header = &record.EventHeader;
        if header.ProcessId != self.pid {
            return;
        }
        let (api, chain) = match header.ProviderId {
            DXGI => {
                let data = unsafe {
                    std::slice::from_raw_parts(
                        record.UserData.cast::<u8>(),
                        usize::from(record.UserDataLength),
                    )
                };
                let narrow = u32::from(header.Flags) & EVENT_HEADER_FLAG_32_BIT_HEADER != 0;
                match dxgi(data, narrow) {
                    Some(chain) => (Api::Dxgi, chain),
                    None => return,
                }
            }
            D3D9 => (Api::Direct3D9, 0),
            _ => (Api::Kernel, 0),
        };
        if let Some(ms) = self.picker.present(api, chain, header.TimeStamp) {
            self.sink.push(ms);
        }
    }
}

/// Dirección de la imagen que se presenta. `None` si solo era una pregunta.
/// Los datos son un puntero, del tamaño que use el juego, y unas opciones.
fn dxgi(data: &[u8], narrow: bool) -> Option<u64> {
    let size = if narrow { 4 } else { 8 };
    let mut chain = [0; 8];
    chain[..size].copy_from_slice(data.get(..size)?);
    let flags = data.get(size..size + 4)?.try_into().ok()?;
    (u32::from_le_bytes(flags) & PRESENT_TEST == 0).then_some(u64::from_le_bytes(chain))
}

unsafe extern "system" fn receive(record: *mut EVENT_RECORD) {
    // SAFETY: Windows entrega un registro válido y el contexto es el Listener
    // que el hilo de `ProcessTrace` mantiene vivo mientras dura la escucha.
    unsafe {
        let record = &*record;
        if let Some(listener) = record.UserContext.cast::<Listener>().as_mut() {
            listener.event(record);
        }
    }
}

/// Escucha en marcha. Al soltarla se cierra la sesión de Windows.
pub struct Trace {
    session: CONTROLTRACE_HANDLE,
    consumer: PROCESSTRACE_HANDLE,
    thread: Option<JoinHandle<()>>,
}

fn stop(session: CONTROLTRACE_HANDLE, name: PCWSTR) {
    unsafe {
        let _ = ControlTraceW(
            session,
            name,
            &mut Properties::new().base,
            EVENT_TRACE_CONTROL_STOP,
        );
    }
}

impl Trace {
    pub fn start(pid: u32, sink: Arc<Sink>) -> Result<Self, Failure> {
        let mut session = CONTROLTRACE_HANDLE::default();
        let mut open = || unsafe { StartTraceW(&mut session, NAME, &mut Properties::new().base) };
        let mut code = open();
        if code == ERROR_ALREADY_EXISTS {
            // Una copia anterior se cerró sin terminar su escucha.
            stop(CONTROLTRACE_HANDLE::default(), NAME);
            code = open();
        }
        match code {
            ERROR_SUCCESS => {}
            ERROR_ACCESS_DENIED => return Err(Failure::Denied),
            _ => return Err(Failure::Unavailable),
        }
        let enabled = PROVIDERS
            .iter()
            .filter(|&&(id, keyword, events, by_process)| {
                enable(session, id, keyword, events, by_process.then_some(pid))
            })
            .count();
        let listener = Box::into_raw(Box::new(Listener {
            pid,
            picker: Picker::default(),
            sink: sink.clone(),
        }));
        let mut name: Vec<u16> = unsafe { NAME.as_wide() }
            .iter()
            .copied()
            .chain([0])
            .collect();
        let mut source = EVENT_TRACE_LOGFILEW {
            LoggerName: PWSTR(name.as_mut_ptr()),
            Context: listener.cast::<c_void>(),
            ..Default::default()
        };
        source.Anonymous1.ProcessTraceMode =
            PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
        source.Anonymous2.EventRecordCallback = Some(receive);
        let consumer = unsafe { OpenTraceW(&mut source) };
        if enabled == 0 || consumer.Value == u64::MAX {
            stop(session, PCWSTR::null());
            // SAFETY: nadie más llegó a usar el puntero.
            drop(unsafe { Box::from_raw(listener) });
            return Err(Failure::Unavailable);
        }
        let address = listener as usize;
        let thread = std::thread::spawn(move || {
            // Bloquea hasta que se cierra la sesión.
            let _ = unsafe { ProcessTrace(&[consumer], None, None) };
            sink.close();
            // SAFETY: `ProcessTrace` ya no volverá a llamar a `receive`.
            drop(unsafe { Box::from_raw(address as *mut Listener) });
        });
        Ok(Self {
            session,
            consumer,
            thread: Some(thread),
        })
    }
}

fn enable(
    session: CONTROLTRACE_HANDLE,
    provider: &GUID,
    keyword: u64,
    events: &[u16],
    pid: Option<u32>,
) -> bool {
    let mut list = Events {
        only: true,
        reserved: 0,
        count: events.len() as u16,
        ids: [0; 2],
    };
    list.ids[..events.len()].copy_from_slice(events);
    let mut pid = pid;
    let mut filters = vec![EVENT_FILTER_DESCRIPTOR {
        Ptr: (&raw const list) as u64,
        Size: (offset_of!(Events, ids) + size_of_val(events)) as u32,
        Type: EVENT_FILTER_TYPE_EVENT_ID,
    }];
    if let Some(pid) = &mut pid {
        filters.push(EVENT_FILTER_DESCRIPTOR {
            Ptr: (&raw const *pid) as u64,
            Size: size_of::<u32>() as u32,
            Type: EVENT_FILTER_TYPE_PID,
        });
    }
    let parameters = ENABLE_TRACE_PARAMETERS {
        Version: ENABLE_TRACE_PARAMETERS_VERSION_2,
        EnableFilterDesc: filters.as_mut_ptr(),
        FilterDescCount: filters.len() as u32,
        ..Default::default()
    };
    unsafe {
        EnableTraceEx2(
            session,
            provider,
            EVENT_CONTROL_CODE_ENABLE_PROVIDER.0,
            TRACE_LEVEL_INFORMATION as u8,
            keyword,
            0,
            0,
            Some(&parameters),
        ) == ERROR_SUCCESS
    }
}

impl Drop for Trace {
    fn drop(&mut self) {
        stop(self.session, PCWSTR::null());
        unsafe {
            let _ = CloseTrace(self.consumer);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dxgi_payload_depends_on_the_game() {
        let mut wide = 0x1122_3344_5566_7788u64.to_le_bytes().to_vec();
        wide.extend(0u32.to_le_bytes());
        wide.extend(1u32.to_le_bytes());
        assert_eq!(dxgi(&wide, false), Some(0x1122_3344_5566_7788));
        let mut narrow = 0xaabb_ccddu32.to_le_bytes().to_vec();
        narrow.extend(0u32.to_le_bytes());
        assert_eq!(dxgi(&narrow, true), Some(0xaabb_ccdd));
        // Una consulta no cuenta como fotograma y unos datos cortos se ignoran.
        wide[8] = 1;
        assert_eq!(dxgi(&wide, false), None);
        assert_eq!(dxgi(&wide[..6], false), None);
    }

    /// Presenta un número conocido de fotogramas en una ventana propia, fuera
    /// de la pantalla, y comprueba que el medidor cuenta los mismos.
    /// Necesita permiso: `cargo test -- --ignored counts_real_frames`.
    #[test]
    #[ignore]
    fn counts_real_frames() {
        use std::time::{Duration, Instant};
        use windows::Win32::{
            Foundation::HMODULE,
            Graphics::{
                Direct3D::D3D_DRIVER_TYPE_HARDWARE,
                Direct3D11::{
                    D3D11_CREATE_DEVICE_FLAG, D3D11_SDK_VERSION, D3D11CreateDeviceAndSwapChain,
                },
                Dxgi::{Common::*, *},
            },
            UI::WindowsAndMessaging::*,
        };
        let sink = Arc::new(Sink::default());
        let trace = match Trace::start(std::process::id(), sink.clone()) {
            Ok(t) => t,
            Err(e) => {
                println!("Sin permiso para medir: {e:?}");
                return;
            }
        };
        let (mut shown, start);
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("Pulso QA"),
                WS_POPUP,
                -16000,
                -16000,
                320,
                200,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let desc = DXGI_SWAP_CHAIN_DESC {
                BufferDesc: DXGI_MODE_DESC {
                    Width: 320,
                    Height: 200,
                    Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                    ..Default::default()
                },
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                OutputWindow: hwnd,
                Windowed: true.into(),
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                ..Default::default()
            };
            let mut chain = None;
            D3D11CreateDeviceAndSwapChain(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_FLAG(0),
                None,
                D3D11_SDK_VERSION,
                Some(&desc),
                Some(&mut chain),
                None,
                None,
                None,
            )
            .unwrap();
            let chain: IDXGISwapChain = chain.unwrap();
            // El proveedor tarda un instante en activarse dentro del proceso.
            std::thread::sleep(Duration::from_millis(300));
            shown = 0u32;
            start = Instant::now();
            while start.elapsed() < Duration::from_secs(3) {
                // Una consulta por fotograma, que no debe contarse.
                let _ = chain.Present(0, DXGI_PRESENT_TEST);
                chain.Present(0, DXGI_PRESENT(0)).ok().unwrap();
                shown += 1;
                std::thread::sleep(Duration::from_millis(4));
            }
        }
        let expected = shown as f32 / start.elapsed().as_secs_f32();
        drop(trace);
        let frames = sink.take();
        let stats = super::super::frames::Stats::of(&frames).unwrap();
        println!(
            "presentados {shown} · contados {} · reales {expected:.1} FPS · medidos {:.1} FPS · 1 % {:.1}",
            frames.len(),
            stats.average,
            stats.low
        );
        assert!((frames.len() as i64 - i64::from(shown) + 1).abs() <= 2);
        assert!((stats.average / expected - 1.).abs() < 0.02);
        assert!(sink.closed());
    }
}
