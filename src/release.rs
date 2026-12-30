//! Aviso de versión nueva. Una vez al día se mira en GitHub cuál es la última
//! publicada y se compara con esta. No se baja nada ni se manda ningún dato del
//! equipo, y de la respuesta solo se usa el número: la página que abre la app está
//! escrita aquí.
use crate::{disk::explorer::Notify, play::recent, preferences};
use std::{
    ffi::c_void,
    fmt,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::Networking::WinHttp::*,
    core::{PCWSTR, w},
};

/// Página de descarga. GitHub la lleva siempre a la última versión, así que el
/// número se sabe por la dirección en la que acaba.
pub const PAGE: PCWSTR = w!("https://github.com/Adolfius77/AdolfCleanner/releases/latest");
const SITE: PCWSTR = w!("github.com");
const PATH: PCWSTR = w!("/Adolfius77/AdolfCleanner/releases/latest");
/// Lo que va delante del número en esa dirección.
const TAG: &str = "/releases/tag/v";

/// Al abrir la app se espera un poco, para no competir con el arranque.
const SETTLE: Duration = Duration::from_secs(10);
/// Espera tras un intento sin respuesta, por ejemplo sin conexión.
const RETRY: Duration = Duration::from_secs(3600);
/// Milisegundos que puede tardar cada paso de la consulta.
const PATIENCE: i32 = 10_000;

const NEWEST: PCWSTR = w!("UltimaVersion");
const ASKED: PCWSTR = w!("UltimaConsulta");

/// Número de una versión, como 0.9.4. Va en una sola cifra, que se puede comparar
/// y guardar tal cual.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u32);
impl Version {
    /// Bits que ocupa cada una de las tres partes.
    const PART: u32 = 10;

    /// La de esta app.
    fn own() -> Option<Self> {
        Self::parse(env!("CARGO_PKG_VERSION"))
    }
    /// Solo admite tres números separados por puntos, como los publica el proyecto.
    fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.');
        let mut code = 0;
        for _ in 0..3 {
            let part = parts.next()?;
            if !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let number: u32 = part.parse().ok().filter(|n| *n < 1 << Self::PART)?;
            code = code << Self::PART | number;
        }
        parts.next().is_none().then_some(Self(code))
    }
}
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let part = |place: u32| self.0 >> (place * Self::PART) & ((1 << Self::PART) - 1);
        write!(f, "{}.{}.{}", part(2), part(1), part(0))
    }
}

/// Lo que se sabe de la última versión y cuándo toca volver a mirar.
pub struct Watch {
    newest: Option<Version>,
    /// Día en que GitHub contestó por última vez.
    asked: Option<u32>,
    /// No se pregunta antes de este momento.
    next: Instant,
    job: Option<Receiver<Option<Version>>>,
}
impl Watch {
    pub fn load() -> Self {
        Self {
            newest: preferences::read(NEWEST).map(Version),
            asked: preferences::read(ASKED),
            next: Instant::now() + SETTLE,
            job: None,
        }
    }
    /// La última versión publicada, si es más nueva que esta app.
    pub fn newer(&self) -> Option<Version> {
        self.newest
            .filter(|version| Some(*version) > Version::own())
    }
    /// Se sabe desde hace poco que no hay otra más nueva.
    pub fn up_to_date(&self) -> bool {
        self.newer().is_none() && self.asked.is_some_and(|day| day.abs_diff(today()) <= 1)
    }
    /// Hoy todavía no se sabe y ya se puede preguntar.
    pub fn due(&self) -> bool {
        self.job.is_none() && self.asked != Some(today()) && Instant::now() >= self.next
    }
    /// Pregunta en otro hilo, que puede tardar si la conexión va mal.
    pub fn ask(&mut self, notify: Notify) {
        // Las pruebas automáticas no usan la red.
        if cfg!(test) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(landing().and_then(|address| number(&address)));
            if let Some(wake) = notify {
                wake();
            }
        });
    }
    /// Recoge la respuesta. Devuelve si la hubo.
    pub fn poll(&mut self) -> bool {
        let Some(job) = &self.job else {
            return false;
        };
        let answer = match job.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => None,
            Ok(answer) => answer,
        };
        self.job = None;
        let Some(version) = answer else {
            self.next = Instant::now() + RETRY;
            return false;
        };
        self.remember(version, today());
        true
    }
    fn remember(&mut self, version: Version, day: u32) {
        self.newest = Some(version);
        self.asked = Some(day);
        // Las pruebas no escriben en el registro del usuario.
        if !cfg!(test) {
            preferences::write(NEWEST, version.0);
            preferences::write(ASKED, day);
        }
    }
}

/// Días desde 1970 según el reloj del equipo.
fn today() -> u32 {
    (recent::now() / 86_400) as u32
}

/// Versión a la que lleva la página de descarga.
fn number(address: &str) -> Option<Version> {
    let (_, number) = address.rsplit_once(TAG)?;
    Version::parse(number)
}

/// Recurso de WinHTTP. Se cierra al soltarlo.
struct Handle(*mut c_void);
impl Handle {
    fn new(raw: *mut c_void) -> Option<Self> {
        (!raw.is_null()).then_some(Self(raw))
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: el recurso se abrió en `new` y solo se cierra aquí.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// Dirección en la que acaba la página de descarga. Pide solo las cabeceras, sin
/// cookies ni contraseñas, y Windows comprueba que quien contesta es GitHub.
fn landing() -> Option<String> {
    let mut address = [0u16; 512];
    let mut size = size_of_val(&address) as u32;
    let refused = (WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION).to_ne_bytes();
    // SAFETY: cada recurso vive hasta el final del bloque y se suelta en el orden
    // inverso al que se abrió. Las llamadas son síncronas, y a la que devuelve la
    // dirección se le da el tamaño exacto del búfer.
    unsafe {
        let proxy = WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY;
        let session = Handle::new(WinHttpOpen(w!("AdolfCleanner"), proxy, None, None, 0))?;
        WinHttpSetTimeouts(session.0, PATIENCE, PATIENCE, PATIENCE, PATIENCE).ok()?;
        let site = Handle::new(WinHttpConnect(
            session.0,
            SITE,
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ))?;
        let request = Handle::new(WinHttpOpenRequest(
            site.0,
            w!("HEAD"),
            PATH,
            None,
            None,
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_DISABLE_FEATURE,
            Some(&refused),
        )
        .ok()?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        WinHttpQueryOption(
            request.0,
            WINHTTP_OPTION_URL,
            Some(address.as_mut_ptr().cast()),
            &mut size,
        )
        .ok()?;
    }
    let text = address.split(|unit| *unit == 0).next()?;
    String::from_utf16(text).ok()
}

#[cfg(test)]
impl Watch {
    /// Todavía no se ha preguntado nunca.
    pub fn blank() -> Self {
        Self {
            newest: None,
            asked: None,
            next: Instant::now(),
            job: None,
        }
    }
    /// GitHub acaba de contestar. Sin versión, no hubo respuesta.
    pub fn answer(&mut self, version: Option<&str>) {
        let (tx, rx) = mpsc::channel();
        tx.send(version.and_then(Version::parse)).unwrap();
        self.job = Some(rx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_versions_are_read() {
        for good in ["0.9.4", "0.10.0", "1.0.0", "12.345.1023"] {
            assert_eq!(Version::parse(good).unwrap().to_string(), good);
        }
        for bad in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "1..3",
            "+1.2.3",
            "1.2.3-beta",
            " 1.2.3",
            "1.2.1024",
            "1.2.99999999999",
            "v1.2.3",
            "1.2.3/",
            "１.2.3",
        ] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
        assert!(Version::own().is_some());
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        let order = [
            "0.9.3", "0.9.10", "0.10.0", "0.10.1", "1.0.0", "1.0.12", "2.0.0",
        ];
        let versions = order.map(|text| Version::parse(text).unwrap());
        assert!(versions.is_sorted() && versions[0] < versions[1]);
    }

    /// Lo que no sea la dirección de una versión no cuenta, venga de donde venga.
    #[test]
    fn the_number_comes_from_the_landing_page() {
        let at = |path: &str| number(&format!("https://github.com/Adolfius77/{path}"));
        assert_eq!(
            at("AdolfCleanner/releases/tag/v0.9.4"),
            Version::parse("0.9.4")
        );
        // GitHub sigue llevando a la página correcta si el proyecto cambia de nombre.
        assert!(at("Otro/releases/tag/v1.0.0").is_some());
        for other in [
            "AdolfCleanner/releases/latest",
            "AdolfCleanner/releases",
            "AdolfCleanner/releases/tag/v",
            "AdolfCleanner/releases/tag/v0.9.4?a=1",
            "AdolfCleanner/releases/tag/nightly",
        ] {
            assert_eq!(at(other), None, "{other}");
        }
    }

    /// El botón abre la misma página en la que se mira el número.
    #[test]
    fn the_question_goes_to_the_download_page() {
        let text = |wide: PCWSTR| unsafe { wide.to_string() }.unwrap();
        assert_eq!(text(PAGE), format!("https://{}{}", text(SITE), text(PATH)));
    }

    #[test]
    fn it_asks_once_a_day() {
        let mut watch = Watch::blank();
        assert!(watch.due() && !watch.poll());
        watch.answer(Some("99.0.0"));
        assert!(!watch.due() && watch.newer().is_none());
        assert!(watch.poll() && !watch.poll());
        assert_eq!(watch.newer().unwrap().to_string(), "99.0.0");
        assert!(!watch.due() && !watch.up_to_date());
        watch.asked = Some(today() - 1);
        assert!(watch.due());

        // Sin respuesta se conserva lo que se sabía y se espera antes de repetir.
        watch.answer(None);
        assert!(!watch.poll() && !watch.due());
        assert!(watch.newer().is_some());
        watch.next = Instant::now();
        assert!(watch.due());
    }

    #[test]
    fn the_same_or_an_older_version_is_not_news() {
        for known in [env!("CARGO_PKG_VERSION"), "0.0.1"] {
            let mut watch = Watch::blank();
            watch.answer(Some(known));
            assert!(watch.poll() && watch.newer().is_none(), "{known}");
            assert!(watch.up_to_date());
            // Lo que se supo hace días ya no se puede asegurar.
            watch.asked = Some(today() - 2);
            assert!(!watch.up_to_date());
        }
    }

    /// Pregunta de verdad a GitHub:
    /// `cargo test --release github_answers -- --ignored --nocapture`.
    #[test]
    #[ignore = "Usa la red de este equipo"]
    fn github_answers() {
        let start = Instant::now();
        let address = landing().expect("GitHub no contestó");
        let version = number(&address).expect("La dirección no lleva a una versión");
        println!("{address} → {version} en {:?}", start.elapsed());
    }
}
