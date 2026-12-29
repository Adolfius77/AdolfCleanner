//! Prueba de la conexión: cuánto tarda en contestar el router y cuánto Internet.
//! Comparándolos se sabe si el lag en línea nace en casa o fuera de ella. Solo se
//! hace cuando el usuario la pide y no manda nada suyo: al router le pregunta como
//! la orden `ping` de Windows y en Internet abre una conexión y la cierra.
use crate::{disk::explorer::Notify, i18n::decimal};
use std::{
    net::{SocketAddr, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::*, NetworkManagement::IpHelper::*, NetworkManagement::Ndis::IfOperStatusUp,
    Networking::WinSock::*,
};

type Address = [u8; 4];
/// Servidor público de Cloudflare. Contesta desde la ciudad más cercana, así que
/// mide la conexión y no la distancia.
const INTERNET: Address = [1, 1, 1, 1];
/// Puertos suyos que contestan. El primero no lo tocan los antivirus, que a veces
/// aceptan ellos mismos las conexiones del segundo y harían parecer Internet
/// instantáneo.
const DOORS: [u16; 2] = [853, 443];
/// Avisos a cada sitio y tiempo entre ellos: unos 12 segundos en total.
pub const SAMPLES: usize = 100;
const PACE: Duration = Duration::from_millis(120);
/// Lo que se espera una respuesta antes de darla por perdida. Es menos del segundo
/// que Windows tarda en repetir un aviso, así que ninguno se cuenta dos veces.
const PATIENCE: Duration = Duration::from_millis(800);
const LIMIT: Duration = Duration::from_secs(25);

/// A partir de aquí el tramo hasta el router ya se nota en la partida.
const HOME_DELAY: f32 = 10.;
const HOME_JITTER: f32 = 4.;
/// Lo mismo para el tramo de Internet.
const FAR_DELAY: f32 = 80.;
const FAR_JITTER: f32 = 10.;
/// Porcentaje de avisos perdidos o tardíos que un juego en línea ya no disimula.
const MISSED: f32 = 3.;
/// Milisegundos de más con los que un aviso llega tarde para el juego.
const LATE: f32 = 40.;
/// Bytes por segundo de otras apps con los que una conexión normal hace cola.
const BUSY_DOWN: u64 = 1 << 20;
const BUSY_UP: u64 = 256 << 10;

/// Respuestas de un sitio, en milisegundos. `None` es un aviso perdido.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trace(pub Vec<Option<f32>>);
impl Trace {
    fn replies(&self) -> impl Iterator<Item = f32> {
        self.0.iter().flatten().copied()
    }
    pub fn answered(&self) -> bool {
        self.replies().next().is_some()
    }
    /// Lo que tarda normalmente. La mediana no se deja engañar por un pico.
    pub fn delay(&self) -> Option<f32> {
        let mut times: Vec<_> = self.replies().collect();
        times.sort_by(f32::total_cmp);
        times.get(times.len() / 2).copied()
    }
    /// Cuánto cambia, de media, entre una respuesta y la siguiente.
    pub fn jitter(&self) -> Option<f32> {
        let times: Vec<_> = self.replies().collect();
        let steps = times.windows(2).map(|pair| (pair[1] - pair[0]).abs());
        (times.len() > 1).then(|| steps.sum::<f32>() / (times.len() - 1) as f32)
    }
    /// Porcentaje de avisos que no volvieron.
    pub fn lost(&self) -> f32 {
        let gone = self.0.iter().filter(|time| time.is_none()).count();
        100. * gone as f32 / self.0.len().max(1) as f32
    }
    /// La respuesta más lenta.
    pub fn peak(&self) -> Option<f32> {
        self.replies().max_by(f32::total_cmp)
    }
    /// ¿Se nota ese pico en la partida?
    pub fn spiky(&self) -> bool {
        self.peak() > self.delay().map(|usual| usual + LATE)
    }
    /// Porcentaje de avisos que se perdieron o llegaron tarde.
    fn missed(&self) -> f32 {
        let limit = self.delay().unwrap_or(0.) + LATE;
        let late = self
            .0
            .iter()
            .filter(|time| time.is_none_or(|ms| ms > limit));
        100. * late.count() as f32 / self.0.len().max(1) as f32
    }
    fn unsteady(&self, delay: f32, jitter: f32) -> bool {
        self.missed() >= MISSED
            || self.delay().is_some_and(|ms| ms > delay)
            || self.jitter().is_some_and(|ms| ms > jitter)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Cable,
    Wifi,
    /// Una VPN, el móvil u otra red sin nombre propio.
    Other,
}
/// Red por la que este equipo sale a Internet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub kind: Kind,
    /// Bits por segundo que admite.
    pub speed: u64,
    router: Option<Address>,
    index: u32,
}
impl Link {
    /// Velocidad como la anuncian los routers: «1 Gbps», «867 Mbps».
    pub fn label(&self) -> String {
        let mega = self.speed as f64 / 1e6;
        if mega >= 1000. {
            let giga = (mega / 100.).round() / 10.;
            format!("{} Gbps", decimal(giga, usize::from(giga.fract() != 0.)))
        } else {
            format!("{} Mbps", mega.round())
        }
    }
}

/// Dónde nace el retraso.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Fine,
    /// Entre el PC y el router.
    Home,
    /// Otra app llena la conexión.
    Busy,
    /// Después del router.
    Provider,
    Offline,
}
impl Verdict {
    /// `traffic` son los bytes por segundo que bajaron y subieron otras apps.
    fn of(router: &Trace, internet: &Trace, traffic: (u64, u64)) -> Self {
        if !internet.answered() {
            return Self::Offline;
        }
        // Todo lo de Internet pasa por el router. Si llega bien, la casa también va
        // bien aunque el router conteste tarde: atiende antes el tráfico que a quien
        // le pregunta.
        if !internet.unsteady(FAR_DELAY, FAR_JITTER) {
            return Self::Fine;
        }
        // Algunos routers no contestan nunca: entonces no se les puede culpar.
        if router.answered() && router.unsteady(HOME_DELAY, HOME_JITTER) {
            return Self::Home;
        }
        if traffic.0 > BUSY_DOWN || traffic.1 > BUSY_UP {
            return Self::Busy;
        }
        Self::Provider
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Idle,
    Running,
    Done(Verdict),
    Failed,
}

enum News {
    Link(Link),
    /// Respuesta del router, si se conoce su dirección, y la de Internet.
    Sample(Option<Option<f32>>, Option<f32>),
    End(Phase),
}
#[derive(Default)]
pub struct Test {
    pub phase: Phase,
    pub link: Option<Link>,
    pub router: Trace,
    pub internet: Trace,
    run: Option<Run>,
}
/// Prueba en marcha. Al soltarla, el hilo que pregunta termina solo.
struct Run {
    stop: Arc<AtomicBool>,
    inbox: Receiver<News>,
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
    /// Parte completada, de 0 a 1.
    pub fn share(&self) -> f32 {
        self.internet.0.len() as f32 / SAMPLES as f32
    }
    pub fn start(&mut self, notify: Notify) {
        // Las pruebas automáticas no usan la red.
        if self.running() || cfg!(test) {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, inbox) = mpsc::channel();
        *self = Self {
            phase: Phase::Running,
            run: Some(Run {
                stop: stop.clone(),
                inbox,
            }),
            ..Default::default()
        };
        thread::spawn(move || {
            ask(&stop, |news| {
                let _ = tx.send(news);
                if let Some(wake) = &notify {
                    wake();
                }
            });
        });
    }
    /// Se detiene o se deja de mirar: lo medido a medias no se enseña.
    pub fn cancel(&mut self) {
        if self.run.take().is_some() {
            *self = Self::default();
        }
    }
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Some(run) = &self.run {
            match run.inbox.try_recv() {
                Ok(News::Link(link)) => self.link = Some(link),
                Ok(News::Sample(router, internet)) => {
                    self.router.0.extend(router);
                    self.internet.0.push(internet);
                }
                Ok(News::End(phase)) => {
                    self.phase = phase;
                    self.run = None;
                }
                Err(TryRecvError::Empty) => return changed,
                Err(TryRecvError::Disconnected) => {
                    self.phase = Phase::Failed;
                    self.run = None;
                }
            }
            changed = true;
        }
        changed
    }
}

/// Pregunta por turnos al router y a Internet y termina con un veredicto.
fn ask(stop: &AtomicBool, report: impl Fn(News)) {
    let Some(echo) = Echo::open() else {
        return report(News::End(Phase::Failed));
    };
    let Some(link) = link() else {
        return report(News::End(Phase::Done(Verdict::Offline)));
    };
    report(News::Link(link));
    let doors = DOORS.map(|port| SocketAddr::from((INTERNET, port)));
    let Some(server) = doors.into_iter().find(|door| knock(door).is_some()) else {
        return report(News::End(Phase::Done(Verdict::Offline)));
    };
    let (mut router, mut internet) = (Trace::default(), Trace::default());
    let before = traffic(link.index);
    let start = Instant::now();
    while internet.0.len() < SAMPLES && start.elapsed() < LIMIT {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let turn = Instant::now();
        let near = link.router.map(|address| echo.ask(address));
        let far = knock(&server);
        router.0.extend(near);
        internet.0.push(far);
        report(News::Sample(near, far));
        thread::sleep(PACE.saturating_sub(turn.elapsed()));
    }
    let seconds = start.elapsed().as_secs().max(1);
    let after = traffic(link.index);
    let used = (
        after.0.saturating_sub(before.0) / seconds,
        after.1.saturating_sub(before.1) / seconds,
    );
    let verdict = Verdict::of(&router, &internet, used);
    report(News::End(Phase::Done(verdict)));
}

/// Milisegundos que tarda el servidor en aceptar una conexión, que se cierra sin
/// enviar nada. No se usa `ping` porque muchos proveedores descartan parte de esos
/// avisos aunque no pierdan nada más, y la prueba culparía a quien no toca.
fn knock(server: &SocketAddr) -> Option<f32> {
    let start = Instant::now();
    TcpStream::connect_timeout(server, PATIENCE).ok()?;
    Some(start.elapsed().as_secs_f32() * 1000.)
}

/// Canal de Windows para preguntar «¿estás ahí?» sin permisos de administrador.
struct Echo(HANDLE);
impl Echo {
    fn open() -> Option<Self> {
        unsafe { IcmpCreateFile() }.ok().map(Self)
    }
    /// Milisegundos que tarda la respuesta. Windows solo da números enteros, así
    /// que el tiempo se mide aquí para distinguir un router de otro.
    fn ask(&self, address: Address) -> Option<f32> {
        let body = [0u8; 32];
        // Caben la respuesta, el cuerpo y los 8 bytes de más que pide Windows.
        let mut reply = [0u64; 16];
        let start = Instant::now();
        // SAFETY: los dos búferes viven durante la llamada, que es síncrona, y el
        // de respuesta está alineado y mide lo que se declara.
        let count = unsafe {
            IcmpSendEcho(
                self.0,
                u32::from_ne_bytes(address),
                body.as_ptr().cast(),
                body.len() as u16,
                None,
                reply.as_mut_ptr().cast(),
                size_of_val(&reply) as u32,
                PATIENCE.as_millis() as u32,
            )
        };
        let time = start.elapsed().as_secs_f32() * 1000.;
        // SAFETY: Windows escribió al menos una respuesta en un búfer mayor.
        let good =
            count > 0 && unsafe { reply.as_ptr().cast::<ICMP_ECHO_REPLY>().read() }.Status == 0;
        good.then_some(time)
    }
}
impl Drop for Echo {
    fn drop(&mut self) {
        unsafe {
            let _ = IcmpCloseHandle(self.0);
        }
    }
}

/// Red que Windows elegiría para llegar a Internet, también con una VPN.
fn link() -> Option<Link> {
    let mut index = 0;
    let target = SOCKADDR_IN {
        sin_family: AF_INET,
        sin_addr: IN_ADDR {
            S_un: IN_ADDR_0 {
                S_addr: u32::from_ne_bytes(INTERNET),
            },
        },
        ..Default::default()
    };
    // SAFETY: `target` es una dirección IPv4 completa.
    if unsafe { GetBestInterfaceEx((&raw const target).cast(), &mut index) } != 0 {
        return None;
    }
    let list = adapters()?;
    let mut at = list.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
    // SAFETY: Windows enlaza la lista dentro de `list`, que sigue viva, y la
    // termina con un puntero nulo.
    while let Some(adapter) = unsafe { at.as_ref() } {
        if unsafe { adapter.Anonymous1.Anonymous.IfIndex } == index
            && adapter.OperStatus == IfOperStatusUp
        {
            return Some(Link {
                kind: match adapter.IfType {
                    IF_TYPE_ETHERNET_CSMACD => Kind::Cable,
                    IF_TYPE_IEEE80211 => Kind::Wifi,
                    _ => Kind::Other,
                },
                speed: adapter.ReceiveLinkSpeed,
                router: router(adapter),
                index,
            });
        }
        at = adapter.Next;
    }
    None
}
fn adapters() -> Option<Vec<u64>> {
    let flags = GAA_FLAG_INCLUDE_GATEWAYS
        | GAA_FLAG_SKIP_ANYCAST
        | GAA_FLAG_SKIP_MULTICAST
        | GAA_FLAG_SKIP_DNS_SERVER;
    let mut bytes = 16u32 << 10;
    // La lista puede crecer entre dos llamadas, así que se intenta varias veces.
    for _ in 0..3 {
        let mut buffer = vec![0u64; (bytes as usize).div_ceil(8)];
        // SAFETY: el búfer está alineado a 8 bytes y mide al menos `bytes`.
        let code = unsafe {
            GetAdaptersAddresses(
                u32::from(AF_INET.0),
                flags,
                None,
                Some(buffer.as_mut_ptr().cast()),
                &mut bytes,
            )
        };
        match WIN32_ERROR(code) {
            ERROR_SUCCESS => return Some(buffer),
            ERROR_BUFFER_OVERFLOW => {}
            _ => return None,
        }
    }
    None
}
/// Dirección IPv4 del router de una red.
fn router(adapter: &IP_ADAPTER_ADDRESSES_LH) -> Option<Address> {
    let mut at = adapter.FirstGatewayAddress;
    // SAFETY: igual que la lista de redes, vive dentro del mismo búfer.
    while let Some(gateway) = unsafe { at.as_ref() } {
        let address = gateway.Address.lpSockaddr;
        if !address.is_null() && unsafe { (*address).sa_family } == AF_INET {
            let address = unsafe { *address.cast::<SOCKADDR_IN>() };
            return Some(unsafe { address.sin_addr.S_un.S_addr }.to_ne_bytes());
        }
        at = gateway.Next;
    }
    None
}
/// Bytes que han bajado y subido por una red desde que se encendió.
fn traffic(index: u32) -> (u64, u64) {
    let mut row = MIB_IF_ROW2 {
        InterfaceIndex: index,
        ..Default::default()
    };
    match unsafe { GetIfEntry2(&mut row) } {
        ERROR_SUCCESS => (row.InOctets, row.OutOctets),
        _ => (0, 0),
    }
}

#[cfg(test)]
impl Test {
    /// Prueba terminada o a medias, con datos de ejemplo.
    pub fn sample(verdict: Option<Verdict>) -> Self {
        let far = |i: usize| match i {
            _ if verdict == Some(Verdict::Offline) => None,
            17 | 41 | 72 if verdict != Some(Verdict::Fine) => None,
            55 if verdict != Some(Verdict::Fine) => Some(96.),
            _ => Some(18. + [0., 1.5, 0.4, 6., 0.8][i % 5]),
        };
        let count = if verdict.is_some() { SAMPLES } else { 58 };
        Self {
            phase: verdict.map_or(Phase::Running, Phase::Done),
            link: Some(Link {
                kind: Kind::Wifi,
                speed: 866_700_000,
                router: Some([192, 168, 1, 1]),
                index: 1,
            }),
            router: Trace((0..count).map(|i| Some(2.1 + (i % 4) as f32)).collect()),
            internet: Trace((0..count).map(far).collect()),
            run: None,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn steady(ms: f32) -> Trace {
        Trace(vec![Some(ms); SAMPLES])
    }
    /// Una respuesta normal que salta `jitter` milisegundos en cada aviso.
    fn jumpy(ms: f32, jitter: f32) -> Trace {
        let time = |i: usize| Some(ms + (i % 2) as f32 * jitter);
        Trace((0..SAMPLES).map(time).collect())
    }
    fn losing(ms: f32, every: usize) -> Trace {
        let time = |i: usize| (!i.is_multiple_of(every)).then_some(ms);
        Trace((0..SAMPLES).map(time).collect())
    }

    #[test]
    fn a_trace_is_summed_up_without_being_fooled_by_a_spike() {
        let trace = Trace(vec![Some(10.), Some(12.), None, Some(200.), Some(11.)]);
        assert_eq!(trace.delay(), Some(12.));
        assert_eq!(trace.lost(), 20.);
        assert_eq!(trace.peak(), Some(200.));
        assert!(trace.spiky() && !steady(20.).spiky() && !Trace::default().spiky());
        assert!((trace.jitter().unwrap() - 379. / 3.).abs() < 0.01);
        let empty = Trace(vec![None, None]);
        assert_eq!((empty.delay(), empty.jitter()), (None, None));
        assert!(!empty.answered() && empty.lost() == 100.);
        assert_eq!(Trace::default().lost(), 0.);
    }

    #[test]
    fn the_verdict_says_where_the_delay_starts() {
        let idle = (0, 0);
        let of = |router: &Trace, internet: &Trace| Verdict::of(router, internet, idle);
        assert_eq!(of(&steady(0.4), &steady(15.)), Verdict::Fine);
        // Un router que contesta tarde o a medias, con Internet bien, no es un fallo.
        assert_eq!(of(&jumpy(2., 9.), &steady(15.)), Verdict::Fine);
        assert_eq!(of(&losing(1., 5), &steady(15.)), Verdict::Fine);
        // Un Wi-Fi inestable también estropea Internet: la culpa es de casa.
        assert_eq!(of(&jumpy(2., 9.), &jumpy(20., 30.)), Verdict::Home);
        assert_eq!(of(&losing(1., 10), &losing(20., 10)), Verdict::Home);
        assert_eq!(of(&steady(1.), &jumpy(20., 30.)), Verdict::Provider);
        assert_eq!(of(&steady(1.), &losing(20., 20)), Verdict::Provider);
        assert_eq!(of(&steady(1.), &steady(140.)), Verdict::Provider);
        // Picos sueltos: la variación media es baja, pero cada uno es un salto.
        let mut spikes = steady(20.);
        for i in [10, 40, 70] {
            spikes.0[i] = Some(110.);
        }
        assert!(spikes.jitter().unwrap() < FAR_JITTER);
        assert_eq!(of(&steady(1.), &spikes), Verdict::Provider);
        assert_eq!(of(&steady(1.), &Trace(vec![None; 9])), Verdict::Offline);
    }

    #[test]
    fn other_apps_are_blamed_only_if_the_connection_suffers() {
        let of = |internet: &Trace, traffic| Verdict::of(&steady(1.), internet, traffic);
        assert_eq!(of(&jumpy(20., 40.), (8 << 20, 0)), Verdict::Busy);
        assert_eq!(of(&jumpy(20., 40.), (0, 1 << 20)), Verdict::Busy);
        assert_eq!(of(&steady(20.), (8 << 20, 1 << 20)), Verdict::Fine);
    }

    #[test]
    fn a_silent_router_is_not_blamed() {
        let silent = Trace(vec![None; SAMPLES]);
        assert_eq!(Verdict::of(&silent, &steady(20.), (0, 0)), Verdict::Fine);
    }

    #[test]
    fn speeds_read_like_the_box_of_the_router() {
        let label = |speed| {
            let link = Test::sample(None).link.unwrap();
            Link { speed, ..link }.label()
        };
        assert_eq!(label(1_000_000_000), "1 Gbps");
        assert_eq!(label(2_500_000_000), "2.5 Gbps");
        assert_eq!(label(866_700_000), "867 Mbps");
    }

    #[test]
    fn automatic_tests_never_use_the_network() {
        let mut test = Test::default();
        test.start(None);
        assert!(!test.running() && test.phase == Phase::Idle && !test.poll());
    }

    /// Prueba real: `cargo test -- --ignored net_of_this_pc --nocapture`.
    #[test]
    #[ignore = "Usa la red de este equipo"]
    fn net_of_this_pc() {
        ask(&AtomicBool::new(false), |news| match news {
            News::Link(link) => println!("{:?} · {}", link.kind, link.label()),
            News::Sample(near, far) => println!("{near:.1?} · {far:.1?}"),
            News::End(phase) => println!("{phase:?}"),
        });
    }
}
