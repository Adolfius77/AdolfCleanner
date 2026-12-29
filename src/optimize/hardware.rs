//! Comprobaciones del montaje del equipo: lo que quita FPS sin que Windows
//! avise. Solo lee lo que publican la BIOS y el sistema; nada de esto se puede
//! cambiar desde la app, así que se explica qué hacer.
use super::{
    Shortcut,
    advice::{Act, Gpu, Hint, Kind, Level},
};
use windows::{
    Win32::{
        Devices::DeviceAndDriverInstallation::*,
        Foundation::DEVPROPKEY,
        Graphics::Dxgi::*,
        System::{
            ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION},
            SystemInformation::{GetSystemFirmwareTable, RSMB},
        },
    },
    core::{GUID, HSTRING, w},
};

/// Estructura «Memory Device» de SMBIOS.
const MEMORY_DEVICE: u8 = 17;
const DDR3: u8 = 0x18;
const DDR4: u8 = 0x1a;
const DDR5: u8 = 0x22;
/// Velocidades que los fabricantes escriben en el nombre de sus módulos.
const DDR3_SPEEDS: [u32; 5] = [1333, 1600, 1866, 2133, 2400];
const DDR4_SPEEDS: [u32; 19] = [
    2133, 2400, 2666, 2800, 2933, 3000, 3200, 3333, 3400, 3466, 3600, 3733, 3800, 4000, 4133, 4266,
    4400, 4600, 4800,
];
const DDR5_SPEEDS: [u32; 14] = [
    4800, 5200, 5600, 6000, 6200, 6400, 6600, 6800, 7000, 7200, 7600, 7800, 8000, 8400,
];
/// Sin Resizable BAR el procesador solo ve este trozo de la memoria de vídeo.
const SMALL_WINDOW: u64 = 256 << 20;
/// Las gráficas integradas reservan menos memoria de vídeo que esta.
const DEDICATED: u64 = 1 << 30;
const DISPLAY: windows::core::PCWSTR = w!("{4d36e968-e325-11ce-bfc1-08002be10318}");
const INTEL: u32 = 0x8086;

/// Un módulo de memoria, según la BIOS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    pub bytes: u64,
    /// Velocidad que admite y a la que va, en MT/s.
    pub rated: u32,
    pub speed: u32,
    /// Va en una ranura. En muchos portátiles está soldado.
    pub socket: bool,
    /// Controlador y canal en los que está puesto, si la BIOS los dice.
    pub channel: Option<(u8, u8)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hardware {
    pub memory: Vec<Module>,
    /// Líneas PCI Express que usa la gráfica y las que admite.
    pub lanes: Option<(u32, u32)>,
    /// Memoria de vídeo que el procesador ve de una vez.
    pub window: Option<u64>,
    /// La pantalla está conectada a la gráfica integrada y hay otra mejor.
    pub wrong_port: bool,
    /// Windows puede usar el disco cuando falta memoria.
    pub paging: Option<bool>,
}

impl Hardware {
    pub fn read(gpus: &[Gpu]) -> Self {
        let card = gpus.first().and_then(|gpu| card(gpu.vendor));
        Self {
            memory: firmware().map_or(vec![], |table| modules(&table)),
            lanes: card.and_then(|(lanes, _)| lanes),
            window: card.and_then(|(_, window)| window),
            wrong_port: wrong_port(),
            paging: paging(),
        }
    }

    /// Velocidad a la que van los módulos y la que admiten todos ellos.
    pub fn memory_speed(&self) -> Option<(u32, u32)> {
        let now = self.memory.iter().map(|m| m.speed).min()?;
        let rated = self.memory.iter().map(|m| m.rated).min()?;
        (now > 0).then_some((now, rated))
    }
    fn sockets(&self) -> bool {
        !self.memory.is_empty() && self.memory.iter().all(|m| m.socket)
    }
    /// Varios módulos puestos en el mismo canal.
    fn shared_channel(&self) -> bool {
        let first = self.memory.first().and_then(|m| m.channel);
        self.memory.len() > 1 && first.is_some() && self.memory.iter().all(|m| m.channel == first)
    }

    /// Consejos sobre el montaje. En un portátil no se puede cambiar la ranura
    /// de la gráfica ni la velocidad de la memoria.
    pub fn hints(&self, laptop: bool, gpu: Option<&Gpu>) -> Vec<Hint> {
        let mut out = vec![];
        let mut add = |kind, level, title, detail: String, action| {
            out.push(Hint {
                kind,
                level,
                title,
                detail,
                action,
            });
        };
        let desktop = !laptop;
        if desktop && self.wrong_port {
            let detail = "El cable está en la placa base y no en la gráfica. Cámbialo de conector: ganarás muchos FPS.";
            add(
                Kind::Port,
                Level::Suggest,
                "Cable de la pantalla",
                detail.into(),
                None,
            );
        }
        if let Some((now, max)) = self.lanes.filter(|_| desktop) {
            let title = "Conexión de la gráfica";
            if now <= 4 && max >= 8 {
                let detail = format!(
                    "Usa {now} de sus {max} líneas PCI Express. Ponla en la ranura más cercana al procesador."
                );
                add(Kind::Lanes, Level::Suggest, title, detail, None);
            } else {
                let detail = format!("{now} líneas PCI Express.");
                add(Kind::Lanes, Level::Good, title, detail, None);
            }
        }
        if let Some((now, rated)) = self.memory_speed().filter(|_| desktop && self.sockets()) {
            let title = "Velocidad de la RAM";
            if now * 10 < rated * 9 {
                let detail = format!(
                    "Admite {rated} MT/s y va a {now}. Activa XMP o EXPO en la BIOS: suben sobre todo los FPS mínimos."
                );
                add(Kind::Speed, Level::Suggest, title, detail, None);
            } else {
                let detail = format!("{now} MT/s, la de tus módulos.");
                add(Kind::Speed, Level::Good, title, detail, None);
            }
        }
        if self.shared_channel() && self.sockets() {
            let detail = "Los módulos comparten un canal y rinden la mitad. Muévelos a las ranuras que indica el manual de la placa.";
            add(
                Kind::Channel,
                Level::Suggest,
                "Canales de la RAM",
                detail.into(),
                None,
            );
        } else if self.memory.len() == 1 && self.sockets() {
            let detail = "Dos iguales trabajan a la vez. En las pruebas varios juegos ganan cerca de un 10 % de FPS.";
            add(
                Kind::Channel,
                Level::Info,
                "Un solo módulo de RAM",
                detail.into(),
                None,
            );
        }
        if self.paging == Some(false) {
            let detail = "Está desactivada: si un juego llena la RAM, se cierra sin avisar. Deja que Windows la administre.";
            let open = Some(("Abrir", Act::Open(Shortcut::Memory)));
            add(
                Kind::Paging,
                Level::Suggest,
                "Memoria virtual",
                detail.into(),
                open,
            );
        }
        let small = self.window.is_some_and(|bytes| bytes <= SMALL_WINDOW);
        if let Some(gpu) = gpu.filter(|gpu| small && resizable(&gpu.name)) {
            let (level, detail) = if gpu.vendor == INTEL {
                (
                    Level::Suggest,
                    "Está apagado y las gráficas Intel Arc lo necesitan para rendir bien. Actívalo en la BIOS.",
                )
            } else {
                (
                    Level::Info,
                    "Está apagado. Se activa en la BIOS: algunos juegos ganan hasta un 17 % y otros no cambian.",
                )
            };
            add(Kind::Bar, level, "Resizable BAR", detail.into(), None);
        }
        out
    }
}

/// Gráficas de las generaciones que admiten Resizable BAR.
fn resizable(name: &str) -> bool {
    let model = |series: &str| -> Option<u32> {
        let rest = name.split_once(series)?.1.trim_start();
        let end = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        rest[..end].parse().ok()
    };
    let nvidia = model("GeForce RTX").is_some_and(|n| n >= 3000);
    let amd = model("Radeon RX").is_some_and(|n| n >= 6000);
    nvidia || amd || name.contains("Arc")
}

/// Módulos instalados, según las tablas de la BIOS.
fn modules(raw: &[u8]) -> Vec<Module> {
    // Ocho bytes de cabecera de Windows antes de la tabla.
    let mut table = raw.get(8..).unwrap_or_default();
    let mut out = vec![];
    while let &[kind, length, ..] = table {
        let length = usize::from(length);
        let Some(texts) = table.get(length..).filter(|_| length >= 4) else {
            break;
        };
        // Tras los datos van sus textos, separados por un cero y con otro al final.
        let Some(end) = texts.windows(2).position(|pair| pair == [0, 0]) else {
            break;
        };
        if kind == MEMORY_DEVICE {
            let words: Vec<_> = texts[..end].split(|b| *b == 0).collect();
            out.extend(module(&table[..length], &words));
        }
        table = &texts[end + 2..];
    }
    out
}

fn module(data: &[u8], texts: &[&[u8]]) -> Option<Module> {
    let byte = |at: usize| data.get(at).copied();
    let short = |at: usize| {
        Some(u32::from(u16::from_le_bytes(
            data.get(at..at + 2)?.try_into().ok()?,
        )))
    };
    let long = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
    // Los textos se citan por su número, desde el uno.
    let text = |at: usize| {
        let index = usize::from(byte(at)?).checked_sub(1)?;
        Some(String::from_utf8_lossy(texts.get(index)?).to_uppercase())
    };
    let bytes = match short(0x0c)? {
        // Ranura vacía o sin datos.
        0 | 0xffff => return None,
        0x7fff => u64::from(long(0x1c)?) << 20,
        size if size & 0x8000 != 0 => u64::from(size & 0x7fff) << 10,
        size => u64::from(size) << 20,
    };
    let speed = |at, extended| match short(at) {
        Some(0xffff) => long(extended),
        other => other,
    };
    let kind = byte(0x12)?;
    let now = speed(0x20, 0x58).unwrap_or(0);
    let known = speed(0x15, 0x54).unwrap_or(0).max(now);
    let printed = text(0x1a).and_then(|part| printed(&part, kind));
    Some(Module {
        bytes,
        rated: known.max(printed.unwrap_or(0)),
        speed: now,
        // Módulos normales y de portátil. La memoria LPDDR siempre va soldada.
        socket: matches!(byte(0x0e), Some(0x09 | 0x0d)) && matches!(kind, DDR3 | DDR4 | DDR5),
        channel: text(0x10)
            .and_then(|slot| channel(&slot))
            .or_else(|| channel(&text(0x11)?)),
    })
}

/// Velocidad escrita en el nombre del módulo. Con XMP apagado, muchas BIOS solo
/// informan de la velocidad básica.
fn printed(part: &str, kind: u8) -> Option<u32> {
    let known: &[u32] = match kind {
        DDR3 => &DDR3_SPEEDS,
        DDR4 => &DDR4_SPEEDS,
        DDR5 => &DDR5_SPEEDS,
        _ => return None,
    };
    let runs = part.split(|c: char| !c.is_ascii_digit());
    let full = runs
        .filter_map(|run| run.get(..4)?.parse().ok())
        .find(|speed| known.contains(speed));
    // Kingston abrevia: KF432 es DDR4 a 3200 y KF560, DDR5 a 6000.
    let short = || {
        let rest = part
            .strip_prefix("KF")
            .or_else(|| part.strip_prefix("HX"))?;
        let digits = rest.get(1..3)?;
        let mut speeds = known.iter().copied();
        speeds.find(|speed| speed.to_string().starts_with(digits))
    };
    full.or_else(short)
}

/// Canal que nombra una ranura: `ChannelA-DIMM0`, `DIMM_B2` o `P0 CHANNEL A`.
fn channel(slot: &str) -> Option<(u8, u8)> {
    let letter = |text: &str| {
        let text = text.trim_start_matches([' ', '_', '-']);
        text.bytes().next().filter(|b| (b'A'..=b'H').contains(b))
    };
    let digit = |text: &str| text.bytes().next().filter(u8::is_ascii_digit);
    // Los procesadores de Intel desde la 12.ª generación tienen dos controladores.
    let controller = slot
        .split_once("CONTROLLER")
        .and_then(|(_, rest)| digit(rest));
    let named = slot
        .split_once("CHANNEL")
        .and_then(|(_, rest)| letter(rest));
    let numbered = || {
        let rest = slot
            .split_once("DIMM")?
            .1
            .trim_start_matches([' ', '_', '-']);
        letter(rest).filter(|_| rest.len() == 2 && digit(&rest[1..]).is_some())
    };
    Some((controller.unwrap_or(b'0'), named.or_else(numbered)?))
}

fn firmware() -> Option<Vec<u8>> {
    unsafe {
        let size = GetSystemFirmwareTable(RSMB, 0, None) as usize;
        // Las tablas reales ocupan unos pocos KB.
        if !(9..=1 << 20).contains(&size) {
            return None;
        }
        let mut table = vec![0u8; size];
        let read = GetSystemFirmwareTable(RSMB, 0, Some(&mut table)) as usize;
        (read == size).then_some(table)
    }
}

/// Líneas PCI Express y memoria visible de la gráfica de ese fabricante. Si hay
/// varias, la que más memoria enseña.
type Card = (Option<(u32, u32)>, Option<u64>);
fn card(vendor: u32) -> Option<Card> {
    let wanted = format!("PCI\\VEN_{vendor:04X}");
    let cards = displays().into_iter().filter(|id| id.starts_with(&wanted));
    let nodes = cards.filter_map(|id| {
        let mut node = 0;
        let found =
            unsafe { CM_Locate_DevNodeW(&mut node, &HSTRING::from(id), CM_LOCATE_DEVNODE_NORMAL) };
        (found == CR_SUCCESS).then_some(node)
    });
    let read = nodes.map(|node| {
        // DEVPKEY_PciDevice_CurrentLinkWidth y DEVPKEY_PciDevice_MaxLinkWidth.
        let lanes = property(node, 10).zip(property(node, 12));
        (lanes, largest_window(node))
    });
    read.max_by_key(|(_, window)| *window)
}
/// Identificadores de las gráficas presentes.
fn displays() -> Vec<String> {
    let flags = CM_GETIDLIST_FILTER_CLASS | CM_GETIDLIST_FILTER_PRESENT;
    let mut size = 0;
    unsafe {
        if CM_Get_Device_ID_List_SizeW(&mut size, DISPLAY, flags) != CR_SUCCESS || size > 65_536 {
            return vec![];
        }
        let mut list = vec![0u16; size as usize];
        if CM_Get_Device_ID_ListW(DISPLAY, &mut list, flags) != CR_SUCCESS {
            return vec![];
        }
        let names = list.split(|c| *c == 0).filter(|name| !name.is_empty());
        names
            .map(|name| String::from_utf16_lossy(name).to_uppercase())
            .collect()
    }
}
fn property(node: u32, pid: u32) -> Option<u32> {
    let key = DEVPROPKEY {
        fmtid: GUID::from_u128(0x3ab22e31_8264_4b4e_9af5_a8d2d8e33e62),
        pid,
    };
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    let mut kind = Default::default();
    let buffer = (&raw mut value).cast();
    let code =
        unsafe { CM_Get_DevNode_PropertyW(node, &key, &mut kind, Some(buffer), &mut size, 0) };
    (code == CR_SUCCESS && size == 4 && value > 0).then_some(value)
}
/// El mayor bloque de direcciones que Windows asignó a la gráfica.
fn largest_window(node: u32) -> Option<u64> {
    const MEMORY: CM_RESTYPE = CM_RESTYPE(1);
    const LARGE_MEMORY: CM_RESTYPE = CM_RESTYPE(7);
    let mut best = None;
    unsafe {
        let mut config = 0;
        if CM_Get_First_Log_Conf(Some(&mut config), node, ALLOC_LOG_CONF) != CR_SUCCESS {
            return None;
        }
        for kind in [MEMORY, LARGE_MEMORY] {
            let mut current = config;
            loop {
                let mut next = 0;
                let more = CM_Get_Next_Res_Des(&mut next, current, kind, None, 0) == CR_SUCCESS;
                if current != config {
                    let _ = CM_Free_Res_Des_Handle(current);
                }
                if !more {
                    break;
                }
                best = best.max(window(next));
                current = next;
            }
        }
        let _ = CM_Free_Log_Conf_Handle(config);
    }
    best
}
/// Los dos tipos de bloque empiezan igual: dos números y las direcciones de
/// principio y fin.
fn window(resource: usize) -> Option<u64> {
    let mut size = 0;
    let mut data = [0u8; 512];
    unsafe {
        let known = CM_Get_Res_Des_Data_Size(&mut size, resource, 0) == CR_SUCCESS;
        if !known || !(24..=data.len() as u32).contains(&size) {
            return None;
        }
        if CM_Get_Res_Des_Data(resource, data.as_mut_ptr().cast(), size, 0) != CR_SUCCESS {
            return None;
        }
    }
    let address = |at: usize| Some(u64::from_le_bytes(data.get(at..at + 8)?.try_into().ok()?));
    address(16)?.checked_sub(address(8)?)?.checked_add(1)
}

/// Hay una gráfica dedicada sin pantallas y otra integrada que sí las tiene.
fn wrong_port() -> bool {
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return false;
    };
    let cards = (0..16)
        .map_while(|i| unsafe { factory.EnumAdapters1(i) }.ok())
        .filter_map(|adapter| {
            let desc = unsafe { adapter.GetDesc1() }.ok()?;
            let software = desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0;
            if software || desc.VendorId == 0x1414 {
                return None;
            }
            let screen = unsafe { adapter.EnumOutputs(0) }.is_ok();
            Some((desc.DedicatedVideoMemory as u64, screen))
        });
    misplaced(&cards.collect::<Vec<_>>())
}
/// Memoria de vídeo de cada gráfica y si tiene alguna pantalla conectada.
fn misplaced(cards: &[(u64, bool)]) -> bool {
    let dedicated = |&(memory, _): &(u64, bool)| memory >= DEDICATED;
    let (strong, weak): (Vec<_>, Vec<_>) = cards.iter().copied().partition(dedicated);
    !strong.is_empty()
        && strong.iter().all(|(_, screen)| !screen)
        && weak.iter().any(|(_, screen)| *screen)
}

/// Sin archivo de paginación, Windows solo puede repartir la memoria física.
fn paging() -> Option<bool> {
    let mut info = PERFORMANCE_INFORMATION::default();
    let size = size_of::<PERFORMANCE_INFORMATION>() as u32;
    unsafe { GetPerformanceInfo(&mut info, size) }.ok()?;
    Some(info.CommitLimit > info.PhysicalTotal + info.PhysicalTotal / 100)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Tabla de la BIOS con un módulo por entrada: ranura, banco, nombre, tipo,
    /// velocidad que declara y velocidad actual.
    fn table(list: &[(&str, &str, &str, u8, u16, u16)]) -> Vec<u8> {
        let mut out = vec![0u8; 8];
        // Otra estructura cualquiera, sin textos, que hay que saltar.
        out.extend([1, 6, 0, 0, 9, 9, 0, 0]);
        for &(slot, bank, part, kind, rated, now) in list {
            let mut data = vec![0u8; 0x5c];
            data[0] = MEMORY_DEVICE;
            data[1] = 0x5c;
            data[0x0c..0x0e].copy_from_slice(&16_384u16.to_le_bytes());
            data[0x0e] = 0x09;
            data[0x12] = kind;
            data[0x15..0x17].copy_from_slice(&rated.to_le_bytes());
            data[0x20..0x22].copy_from_slice(&now.to_le_bytes());
            // Un texto que falta se cita con el número cero.
            let mut texts = vec![];
            for (at, text) in [(0x10, slot), (0x11, bank), (0x1a, part)] {
                if !text.is_empty() {
                    texts.extend(text.bytes().chain([0]));
                    data[at] = texts.iter().filter(|b| **b == 0).count() as u8;
                }
            }
            if texts.is_empty() {
                texts.push(0);
            }
            out.extend(data);
            out.extend(texts);
            out.push(0);
        }
        // Ranura vacía.
        let mut empty = vec![0u8; 0x5c];
        empty[0] = MEMORY_DEVICE;
        empty[1] = 0x5c;
        out.extend(empty);
        out.extend([0, 0]);
        out
    }
    fn hardware(memory: Vec<Module>) -> Hardware {
        Hardware {
            memory,
            lanes: Some((16, 16)),
            window: Some(SMALL_WINDOW),
            wrong_port: false,
            paging: Some(true),
        }
    }
    /// Equipo con la memoria sin XMP y la gráfica en la ranura equivocada.
    pub(crate) fn sample() -> Hardware {
        let kit = ("DIMM_A2", "", "CMK16GX4M2B3200C16", DDR4, 2133, 2133);
        let other = ("DIMM_B2", "", "CMK16GX4M2B3200C16", DDR4, 2133, 2133);
        Hardware {
            lanes: Some((4, 16)),
            ..hardware(modules(&table(&[kit, other])))
        }
    }
    fn level(h: &Hardware, laptop: bool, gpu: Option<&Gpu>, kind: Kind) -> Option<Level> {
        let hints = h.hints(laptop, gpu);
        hints.iter().find(|h| h.kind == kind).map(|h| h.level)
    }
    fn gpu(name: &str, vendor: u32) -> Gpu {
        Gpu {
            name: name.into(),
            vendor,
            vram: 8 << 30,
        }
    }

    #[test]
    fn memory_below_its_speed_is_reported() {
        let slow = sample();
        assert_eq!(slow.memory.len(), 2);
        assert_eq!(slow.memory[0].bytes, 16 << 30);
        assert_eq!(slow.memory_speed(), Some((2133, 3200)));
        assert_eq!(level(&slow, false, None, Kind::Speed), Some(Level::Suggest));
        // En un portátil no hay nada que tocar.
        assert_eq!(level(&slow, true, None, Kind::Speed), None);
        let xmp = ("DIMM_A2", "", "CMK16GX4M2B3200C16", DDR4, 3200, 3200);
        let fast = hardware(modules(&table(&[xmp])));
        assert_eq!(level(&fast, false, None, Kind::Speed), Some(Level::Good));
        // La placa llega casi a lo que admite: no merece un aviso.
        let near = ("DIMM_A2", "", "", DDR4, 3200, 2933);
        let near = hardware(modules(&table(&[near])));
        assert_eq!(level(&near, false, None, Kind::Speed), Some(Level::Good));
    }

    #[test]
    fn speeds_are_read_from_the_part_number() {
        for (part, kind, speed) in [
            ("F4-3200C16-8GVK", DDR4, Some(3200)),
            ("AX4U320038G16A", DDR4, Some(3200)),
            ("KF432C16BB/8", DDR4, Some(3200)),
            ("HX426C16FB3/8", DDR4, Some(2666)),
            ("KF560C40-16", DDR5, Some(6000)),
            ("F5-6000J3038F16GX2", DDR5, Some(6000)),
            ("TLZGD416G3200HC16", DDR4, Some(3200)),
            // Módulos de equipos de marca: el nombre no dice la velocidad.
            ("M378A1K43CB2-CTD", DDR4, None),
            ("9905744-062.A00G", DDR4, None),
            ("4ATF51264HZ-2G6E1", DDR4, None),
            ("HMCG78MEBUA081N", DDR5, None),
            ("CMK16GX4M2B3200C16", 0x1e, None),
            ("", DDR4, None),
        ] {
            assert_eq!(printed(part, kind), speed, "{part}");
        }
    }

    #[test]
    fn channels_are_read_from_the_slots() {
        for (slot, found) in [
            ("CHANNELA-DIMM0", Some((b'0', b'A'))),
            ("CONTROLLER1-CHANNELA-DIMM0", Some((b'1', b'A'))),
            ("DIMM_B2", Some((b'0', b'B'))),
            ("DIMM A1", Some((b'0', b'A'))),
            ("P0 CHANNEL B", Some((b'0', b'B'))),
            ("DIMM 0", None),
            ("DIMM_FOO", None),
            ("BANK 0", None),
            ("", None),
        ] {
            assert_eq!(channel(slot), found, "{slot}");
        }
        let part = ("", DDR4, 3200, 3200);
        let two = |a: (&'static str, &'static str), b: (&'static str, &'static str)| {
            let list = [a, b].map(|(slot, bank)| (slot, bank, part.0, part.1, part.2, part.3));
            level(
                &hardware(modules(&table(&list))),
                false,
                None,
                Kind::Channel,
            )
        };
        assert_eq!(two(("DIMM_A1", ""), ("DIMM_A2", "")), Some(Level::Suggest));
        assert_eq!(two(("DIMM_A2", ""), ("DIMM_B2", "")), None);
        // En AMD el canal está en el banco.
        assert_eq!(
            two(("DIMM 0", "P0 CHANNEL A"), ("DIMM 0", "P0 CHANNEL B")),
            None
        );
        assert_eq!(two(("DIMM 0", "BANK 0"), ("DIMM 1", "BANK 1")), None);
        let alone = hardware(modules(&table(&[("DIMM_A2", "", "", DDR5, 5600, 5600)])));
        assert_eq!(level(&alone, false, None, Kind::Channel), Some(Level::Info));
    }

    #[test]
    fn damaged_tables_are_ignored() {
        assert!(modules(&[]).is_empty());
        assert!(modules(&[0; 40]).is_empty());
        let mut cut = table(&[("DIMM_A1", "", "", DDR4, 3200, 3200)]);
        cut.truncate(60);
        assert!(modules(&cut).is_empty());
    }

    #[test]
    fn a_badly_connected_card_is_reported() {
        assert!(misplaced(&[(8 << 30, false), (128 << 20, true)]));
        assert!(!misplaced(&[(8 << 30, true), (128 << 20, true)]));
        assert!(!misplaced(&[(128 << 20, true)]));
        assert!(!misplaced(&[(8 << 30, false), (128 << 20, false)]));
        let mut h = sample();
        h.wrong_port = true;
        assert_eq!(level(&h, false, None, Kind::Port), Some(Level::Suggest));
        assert_eq!(level(&h, false, None, Kind::Lanes), Some(Level::Suggest));
        // En los portátiles es lo normal.
        assert_eq!(level(&h, true, None, Kind::Port), None);
        assert_eq!(level(&h, true, None, Kind::Lanes), None);
        // Algunas gráficas solo tienen cuatro líneas.
        h.lanes = Some((4, 4));
        assert_eq!(level(&h, false, None, Kind::Lanes), Some(Level::Good));
    }

    #[test]
    fn resizable_bar_is_only_offered_to_cards_that_have_it() {
        let h = sample();
        let bar = |gpu: &Gpu, h: &Hardware| level(h, false, Some(gpu), Kind::Bar);
        for (name, vendor, wanted) in [
            ("NVIDIA GeForce RTX 3060", 0x10de, Some(Level::Info)),
            ("AMD Radeon RX 6700 XT", 0x1002, Some(Level::Info)),
            (
                "Intel(R) Arc(TM) A770 Graphics",
                INTEL,
                Some(Level::Suggest),
            ),
            ("NVIDIA GeForce GTX 1650", 0x10de, None),
            ("NVIDIA GeForce RTX 2060", 0x10de, None),
            ("AMD Radeon RX 580", 0x1002, None),
        ] {
            assert_eq!(bar(&gpu(name, vendor), &h), wanted, "{name}");
        }
        let on = Hardware {
            window: Some(8 << 30),
            ..sample()
        };
        assert_eq!(bar(&gpu("NVIDIA GeForce RTX 4070", 0x10de), &on), None);
    }

    /// Lo que se lee en este equipo, para compararlo a mano.
    #[test]
    #[ignore = "lee el equipo real"]
    fn hardware_of_this_pc() {
        let gpus = super::super::advice::adapters();
        let found = Hardware::read(&gpus);
        println!("{found:#?}");
        for hint in found.hints(false, gpus.first()) {
            println!("{:?} · {} · {}", hint.level, hint.title, hint.detail);
        }
    }
}
