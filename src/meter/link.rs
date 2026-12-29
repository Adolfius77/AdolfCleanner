//! Puente entre la app y su copia con permiso de administrador, que es la que
//! escucha los fotogramas. Por él solo viajan duraciones en milisegundos.
use super::{Failure, Sink, trace::Trace};
use crate::turbo::elevate;
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::windows::{fs::OpenOptionsExt, io::FromRawHandle},
    sync::Arc,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        Storage::FileSystem::{
            FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION,
        },
        System::{
            Pipes::*,
            Threading::{
                OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
                WaitForSingleObject,
            },
        },
    },
    core::{GUID, HSTRING, Owned},
};

const ARG: &str = "--medidor";
const CONNECT: Duration = Duration::from_secs(10);
/// Señal de que la copia sigue viva aunque el juego no pinte nada.
const ALIVE: f32 = 0.;

fn path(token: &str) -> String {
    format!(r"\\.\pipe\AdolfCleanner.Medidor.{token}")
}
/// El canal tiene un nombre imposible de adivinar y solo se aceptan cifras
/// hexadecimales, para que la copia con permisos no pueda abrir otra cosa.
fn valid(token: &str) -> bool {
    token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Copia con permisos: escucha y envía. `None` si se abrió la app normal.
pub fn serve(args: &[String]) -> Option<i32> {
    if args.first().map(String::as_str) != Some(ARG) {
        return None;
    }
    let [_, pid, token] = args else {
        return Some(1);
    };
    let sent = pid
        .parse::<u32>()
        .ok()
        .filter(|_| valid(token) && elevate::elevated())
        .and_then(|pid| send(pid, token));
    Some(i32::from(sent.is_none()))
}

fn send(pid: u32, token: &str) -> Option<()> {
    let game = unsafe {
        Owned::new(
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                false,
                pid,
            )
            .ok()?,
        )
    };
    // Quien reciba los datos no puede actuar en nombre de esta copia.
    let mut pipe = OpenOptions::new()
        .write(true)
        .security_qos_flags(SECURITY_IDENTIFICATION.0)
        .open(path(token))
        .ok()?;
    let sink = Arc::new(Sink::default());
    let _trace = Trace::start(pid, sink.clone()).ok()?;
    // Termina al cerrarse el juego o la app que lo pidió.
    while unsafe { WaitForSingleObject(*game, 250) } == WAIT_TIMEOUT && !sink.closed() {
        let mut frames = sink.take();
        frames.push(ALIVE);
        let bytes: Vec<u8> = frames.iter().flat_map(|ms| ms.to_le_bytes()).collect();
        if pipe.write_all(&bytes).is_err() {
            break;
        }
    }
    Some(())
}

/// Pide el permiso y empieza a recibir fotogramas del proceso indicado.
pub fn open(pid: u32, sink: &Arc<Sink>) -> Result<(), Failure> {
    let token = format!(
        "{:032x}",
        GUID::new().map_err(|_| Failure::Unavailable)?.to_u128()
    );
    let pipe = create(&token)?;
    let helper = elevate::launch(&format!("{ARG} {pid} {token}")).map_err(|e| match e {
        crate::turbo::Failure::Cancelled => Failure::Cancelled,
        _ => Failure::Denied,
    })?;
    let start = Instant::now();
    loop {
        // Con el canal en modo inmediato, conectar no se queda esperando.
        let connected = match unsafe { ConnectNamedPipe(*pipe, None) } {
            Ok(()) => false,
            Err(e) => e.code() == ERROR_PIPE_CONNECTED.to_hresult(),
        };
        if connected {
            break;
        }
        let gone = unsafe { WaitForSingleObject(*helper, 50) } == WAIT_OBJECT_0;
        if gone || start.elapsed() > CONNECT {
            return Err(Failure::Unavailable);
        }
    }
    unsafe {
        SetNamedPipeHandleState(*pipe, Some(&PIPE_WAIT), None, None)
            .map_err(|_| Failure::Unavailable)?;
    }
    // SAFETY: `Owned` cede el handle, que pasa a ser del archivo.
    let file = unsafe { File::from_raw_handle(pipe.0) };
    std::mem::forget(pipe);
    let sink = sink.clone();
    std::thread::spawn(move || {
        receive(file, &sink);
        sink.close();
    });
    Ok(())
}

fn create(token: &str) -> Result<Owned<HANDLE>, Failure> {
    let pipe = unsafe {
        CreateNamedPipeW(
            &HSTRING::from(path(token)),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            0,
            1 << 16,
            0,
            None,
        )
    };
    if pipe.is_invalid() {
        return Err(Failure::Unavailable);
    }
    Ok(unsafe { Owned::new(pipe) })
}

/// Lee hasta que se cierra el canal o nadie usa ya los datos.
fn receive(mut pipe: impl Read, sink: &Arc<Sink>) {
    let mut buffer = [0u8; 4096];
    let mut kept = 0;
    while !sink.abandoned() {
        let Ok(n @ 1..) = pipe.read(&mut buffer[kept..]) else {
            return;
        };
        let total = kept + n;
        for piece in buffer[..total].as_chunks::<4>().0 {
            let ms = f32::from_le_bytes(*piece);
            if ms.is_finite() && ms > ALIVE && ms <= 1000. {
                sink.push(ms);
            }
        }
        // Un número puede llegar partido en dos lecturas.
        kept = total % 4;
        buffer.copy_within(total - kept..total, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(text: &str) -> Vec<String> {
        text.split(' ').map(str::to_owned).collect()
    }

    #[test]
    fn helper_rejects_anything_unexpected() {
        assert_eq!(serve(&args("--fps")), None);
        for bad in [
            "--medidor",
            "--medidor 12",
            "--medidor 12 corto",
            r"--medidor 12 ..\..\otro",
            "--medidor -1 0123456789abcdef0123456789abcdef",
            "--medidor 12 0123456789abcdef0123456789abcdef extra",
        ] {
            assert_eq!(serve(&args(bad)), Some(1), "{bad}");
        }
        assert!(valid("0123456789abcdef0123456789abcdef"));
        assert!(!valid("0123456789abcdef0123456789abcde/"));
    }

    /// Entrega los datos en trozos de tamaño incómodo.
    struct Chopped(Vec<u8>, usize);
    impl Read for Chopped {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            let n = self.1.min(self.0.len()).min(out.len());
            out[..n].copy_from_slice(&self.0[..n]);
            self.0.drain(..n);
            Ok(n)
        }
    }

    #[test]
    fn split_numbers_arrive_whole() {
        let sent = [16.6f32, ALIVE, 8.3, f32::NAN, -4., 5000., 33.3];
        for size in [1, 3, 4, 7, 4096] {
            let bytes = sent.iter().flat_map(|v| v.to_le_bytes()).collect();
            let sink = Arc::new(Sink::default());
            let _keep = sink.clone();
            receive(Chopped(bytes, size), &sink);
            assert_eq!(sink.take(), [16.6, 8.3, 33.3], "{size}");
        }
    }

    #[test]
    fn the_channel_delivers_and_closes() {
        let token = format!("{:032x}", GUID::new().unwrap().to_u128());
        let pipe = create(&token).unwrap();
        // El mismo nombre no se puede abrir dos veces.
        assert!(create(&token).is_err());
        let name = path(&token);
        let client = std::thread::spawn(move || {
            let mut file = OpenOptions::new()
                .write(true)
                .security_qos_flags(SECURITY_IDENTIFICATION.0)
                .open(name)
                .unwrap();
            file.write_all(&12.5f32.to_le_bytes()).unwrap();
        });
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            match unsafe { ConnectNamedPipe(*pipe, None) } {
                Err(e)
                    if e.code() == ERROR_PIPE_CONNECTED.to_hresult()
                        || e.code() == ERROR_NO_DATA.to_hresult() =>
                {
                    break;
                }
                _ => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        unsafe { SetNamedPipeHandleState(*pipe, Some(&PIPE_WAIT), None, None).unwrap() };
        client.join().unwrap();
        let file = unsafe { File::from_raw_handle(pipe.0) };
        std::mem::forget(pipe);
        let sink = Arc::new(Sink::default());
        let _keep = sink.clone();
        receive(file, &sink);
        assert_eq!(sink.take(), [12.5]);
    }
}
