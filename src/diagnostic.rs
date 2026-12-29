//! «Copiar diagnóstico»: un texto corto para enviar si algo falla. Incluye
//! versión, Windows, hardware y la actividad reciente; nunca el nombre de
//! usuario ni rutas de archivos. Solo se copia al portapapeles: el usuario
//! decide si lo envía.
use crate::{
    i18n,
    journal::{Journal, Stamp, private},
    monitor::size,
    optimize::advice::Facts,
};
use windows::Win32::{
    Foundation::{GlobalFree, HANDLE, HGLOBAL},
    System::{
        DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
    },
};

/// Formato de texto Unicode del portapapeles (`CF_UNICODETEXT`).
const UNICODE_TEXT: u32 = 13;
/// Líneas de actividad que se incluyen, de la más reciente a la más antigua.
const RECENT: usize = 25;

/// Opciones de la app que ayudan a reproducir un fallo.
pub struct Options {
    /// Nombre del idioma elegido.
    pub language: &'static str,
    pub dark: bool,
    pub auto_fps: bool,
    pub autostart: bool,
}

pub fn report(
    facts: &Facts,
    gpu_temp: Option<f32>,
    options: &Options,
    journal: &Journal,
) -> String {
    let yes = |b: bool| if b { "sí" } else { "no" };
    let mut lines = vec![
        format!("AdolfCleanner {}", env!("CARGO_PKG_VERSION")),
        format!("Windows: {}", facts.build),
    ];
    for gpu in &facts.gpus {
        lines.push(format!("GPU: {} · {}", gpu.name, size(gpu.vram)));
    }
    if let Some(date) = facts.driver {
        lines.push(format!("Controlador de gráficos: {}", i18n::date(date)));
    }
    if let Some(t) = gpu_temp {
        lines.push(format!("Temperatura de la gráfica: {t:.0} °C"));
    }
    if let Some(ram) = facts.ram {
        lines.push(format!("Memoria RAM: {}", size(ram)));
    }
    if let Some((now, rated)) = facts.hardware.memory_speed() {
        let count = facts.hardware.memory.len();
        lines.push(format!("Módulos de RAM: {count} · {now} de {rated} MT/s"));
    }
    if let Some((now, max)) = facts.hardware.lanes {
        lines.push(format!("Conexión de la gráfica: PCIe x{now} de x{max}"));
    }
    if let Some((w, h, hz)) = facts.screen {
        let max = facts
            .refresh
            .map_or(String::new(), |r| format!(" (máx. {r} Hz)"));
        lines.push(format!("Pantalla: {w} × {h} · {hz} Hz{max}"));
    }
    if let Some(battery) = facts.battery {
        lines.push(format!("Portátil con batería: {}", yes(battery)));
    }
    lines.push(format!("Idioma: {}", options.language));
    lines.push(format!("Modo oscuro: {}", yes(options.dark)));
    lines.push(format!("Perfil FPS automático: {}", yes(options.auto_fps)));
    lines.push(format!("Iniciar con Windows: {}", yes(options.autostart)));
    lines.push(String::new());
    lines.push("Actividad".into());
    if journal.is_empty() {
        lines.push("Aún no hay actividad.".into());
    }
    let mut lines: Vec<String> = lines
        .iter()
        .map(|line| i18n::tr(line).into_owned())
        .collect();
    let today = Stamp::now();
    for entry in journal.iter().take(RECENT) {
        let day = entry.when.day(today).map(|day| format!("{day}, "));
        let (day, time) = (day.unwrap_or_default(), entry.when.time());
        let text = private(&entry.text);
        lines.push(format!("{day}{time} {}", i18n::tr(&text)));
    }
    lines.join("\r\n")
}

/// Copia `text` al portapapeles de Windows.
pub fn copy(text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let bytes = wide.len() * 2;
    unsafe {
        let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, bytes) else {
            return false;
        };
        let target = GlobalLock(memory).cast::<u16>();
        if target.is_null() {
            let _ = GlobalFree(Some(memory));
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), target, wide.len());
        let _ = GlobalUnlock(memory);
        if OpenClipboard(None).is_err() {
            let _ = GlobalFree(Some(memory));
            return false;
        }
        let _ = EmptyClipboard();
        // Si Windows acepta los datos, el portapapeles pasa a ser su dueño.
        let done = SetClipboardData(UNICODE_TEXT, Some(HANDLE(memory.0))).is_ok();
        let _ = CloseClipboard();
        if !done {
            let _ = GlobalFree(Some(HGLOBAL(memory.0)));
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_has_no_paths() {
        let mut journal = Journal::default();
        journal.add(r"No se pudo borrar C:\Users\Ana\AppData\Local\Temp\x.tmp ahora");
        let options = Options {
            language: "Español",
            dark: true,
            auto_fps: true,
            autostart: false,
        };
        let text = report(&Facts::default(), Some(41.), &options, &journal);
        assert!(text.starts_with("AdolfCleanner "));
        assert!(text.contains("Temperatura de la gráfica: 41 °C"));
        assert!(text.contains("No se pudo borrar (ruta omitida) ahora"));
        assert!(!text.contains("Ana"));
    }
}
