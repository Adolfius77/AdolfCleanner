//! Prueba del mismo dibujo Direct2D en memoria. No abre ventanas ni modifica
//! preferencias, y todo lo que se ve sale de un equipo de ejemplo.
use super::*;
use crate::{
    batch::Part,
    cleanup::{Action, tests::sample_report},
    disk::{Drive, Group, Tip, View, tests::sample},
    example::Example,
    i18n,
    lag::{self, Lag, Tab, mouse, net},
    meter::{Meter, Phase},
    monitor::Metric,
    optimize::{
        Section,
        advice::{Facts, Gpu},
    },
    programs::{
        Action as Act, Sort, Tab as Apps, Volume,
        tests::{fixture, many_drives, preinstalled},
    },
    state::{Command, Dialog, Page, Restore, State},
    turbo::{Failure, catalog::Risk},
    ui,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Instant,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

fn audit() -> bool {
    static ACTIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ACTIVE.get_or_init(|| std::env::var_os("PULSO_CHECK_FIT").is_some())
}
/// Capturas pedidas con `PULSO_TEST_FRAMES=<carpeta>`: `PULSO_TEST_LOOK` limita
/// el aspecto (`Dark-Es-990,Light-De-1146`) y `PULSO_TEST_STAGES`, las etapas
/// (`14,85`). Sin ellos se guardan todas las etapas en el tamaño mínimo.
fn wanted(name: &str, stage: usize) -> bool {
    let stages = std::env::var("PULSO_TEST_STAGES").unwrap_or_default();
    wanted_look(name)
        && (stages.is_empty() || stages.split(',').any(|s| s.trim().parse() == Ok(stage)))
}
fn wanted_look(name: &str) -> bool {
    let looks = std::env::var("PULSO_TEST_LOOK").unwrap_or_default();
    if looks.is_empty() {
        name.contains("-990x")
    } else {
        looks.split(',').any(|prefix| name.starts_with(prefix))
    }
}

thread_local! {
    /// Textos de la app que no caben ni con la letra más pequeña.
    static CUT: RefCell<BTreeSet<String>> = RefCell::default();
    /// Lo que se dibujó tal cual en cada idioma y si le faltaba traducirse.
    static PLAIN: RefCell<BTreeMap<(u8, String), bool>> = RefCell::default();
}
/// Anota lo que se dibuja con `Canvas::plain`, que es solo para datos.
pub(super) fn check_plain(text: &str, face: Face) {
    if face != Face::Icon {
        let key = (i18n::current() as u8, text.to_string());
        PLAIN.with_borrow_mut(|seen| {
            seen.entry(key)
                .or_insert_with(|| i18n::misses::skipped(text));
        });
    }
}
/// Apps, juegos y tecnologías de los datos de prueba: se escriben igual en todos
/// los idiomas.
const NAMES: [&str; 21] = [
    "Chrome",
    "Code",
    "Correo y Calendario",
    "DirectX 11",
    "DirectX 12",
    "Epic Games",
    "Fortnite",
    "Intel UHD Graphics",
    "League of Legends",
    "NVIDIA GeForce GTX 1050 Ti",
    "NVIDIA Reflex",
    "Overwolf",
    "Películas y TV",
    "Radeon Anti-Lag",
    "Sifu",
    "Spotify",
    "Steam",
    "Ultra",
    "V-Sync",
    "Wallpaper Engine",
    "Windows 10",
];
/// Anota los textos cortados y, si se pide, informa también de los que encogen.
/// Los nombres de usuario que usan `Canvas::plain` quedan fuera.
pub(super) fn check_fit(r: Rect, text: &str, size: Option<f32>) {
    if size == Some(1.) {
        return;
    }
    let (lang, part) = (i18n::current(), size.unwrap_or(0.));
    let Rect { x, y, w, h } = r;
    let note = format!("CLIP {lang:?} {part:.2} {w:.0}x{h:.0} at {x:.0},{y:.0} {text:?}");
    if audit() {
        eprintln!("{note}");
    }
    if size.is_none() {
        CUT.with_borrow_mut(|cut| cut.insert(note));
    }
}

/// Idiomas que se repasan en todos los tamaños y temas.
const MAIN: [i18n::Lang; 2] = [i18n::Lang::Es, i18n::Lang::De];
/// Idioma, tamaño y tema de cada repaso de las pantallas. Los demás idiomas pasan
/// por el tamaño más pequeño, que es donde menos caben los textos. Si se piden
/// aspectos concretos, se puede elegir cualquiera.
fn looks(sizes: [(u32, u32, u32); 4]) -> impl Iterator<Item = (i18n::Lang, (u32, u32, u32), bool)> {
    let any = std::env::var_os("PULSO_TEST_LOOK").is_some();
    let (full, others): (Vec<_>, Vec<_>) = i18n::choices()
        .into_iter()
        .partition(|lang| any || MAIN.contains(lang));
    let full = full.into_iter().flat_map(move |lang| {
        sizes
            .into_iter()
            .flat_map(move |size| [(lang, size, false), (lang, size, true)])
    });
    full.chain(others.into_iter().map(move |lang| (lang, sizes[0], false)))
}

const STAGES: usize = 146;
/// Momentos de la prueba de conexión.
fn net_test(stage: usize) -> net::Test {
    use net::{Phase, Test, Verdict::*};
    let done = |verdict| Test::sample(Some(verdict));
    match stage {
        0 => Test::default(),
        1 => Test::sample(None),
        2 => done(Fine),
        3 => done(Home),
        // El mismo problema con cable tiene otro arreglo.
        4 => {
            let mut test = done(Home);
            test.link.as_mut().unwrap().kind = net::Kind::Cable;
            test
        }
        5 => done(Busy),
        6 => done(Provider),
        7 => done(Offline),
        // Un router que nunca contesta no estropea el resultado.
        8 => {
            let mut test = done(Fine);
            test.router.0.fill(None);
            test
        }
        _ => {
            let mut test = Test::default();
            test.phase = Phase::Failed;
            test
        }
    }
}
/// Momentos de la prueba del mouse, para verlos y traducirlos todos.
const MOUSE_TEST: [mouse::Phase; 9] = {
    use mouse::{Phase::*, Speed};
    [
        Idle,
        Running(940., 0.56),
        Done(Speed(1000)),
        Done(Speed(125)),
        Done(Speed(500)),
        Done(Speed(8000)),
        Still,
        Left,
        Failed,
    ]
};

/// Página Latencia con datos de ejemplo: ni lee ni cambia el equipo.
fn lag_stage(state: &mut State, stage: usize) {
    use crate::turbo::State as Stage;
    let review = |undo| Command::LagReview { undo, only: None };
    match stage {
        100 => {
            state.handle(Command::Go(Page::Lag));
            assert!(state.lag_loading());
        }
        101 => {
            state.lag = Lag::sample();
            state.turbo = crate::turbo::Turbo::sample();
            state.boost = crate::boost::tests::sample();
        }
        102 => {
            state.lag.toggle(lag::Key::Driver("nv-vsync"));
            state.lag.feedback = Some((
                false,
                "Gráfica · Cancelaste el permiso de administrador. No se cambió nada.".into(),
            ));
        }
        103 => state.handle(Command::Step(state.rows as i32)),
        104 => {
            state.handle(Command::LagTab(Tab::System));
            state.lag = Lag::sample();
            state.turbo.rows = lag::tests::rows(Stage::Ready);
            state.handle(review(false));
            assert!(matches!(&state.dialog, Some(Dialog::Lag(plan)) if plan.count() == 13));
        }
        105 => {
            state.handle(Command::Cancel);
            state.lag = Lag::applied();
            state.turbo.rows = lag::tests::rows(Stage::Applied);
            state.lag.feedback = Some((true, "Latencia reducida · 13 ajustes".into()));
        }
        106 => state.handle(review(true)),
        107..=115 => {
            state.handle(Command::Cancel);
            state.handle(Command::LagTab(Tab::Mouse));
            state.lag.mouse.phase = MOUSE_TEST[stage - 107];
            // Con un mouse lento, también la pantalla puede mejorar.
            let facts = state.boost.facts.as_mut().unwrap();
            facts.refresh = Some(if stage == 110 { 240 } else { 144 });
        }
        116 => state.handle(Command::LagTab(Tab::Games)),
        117..=119 => {
            state.handle(Command::Cancel);
            state.handle(Command::LagGame(stage - 117));
            assert!(matches!(state.dialog, Some(Dialog::LagGame(_))));
        }
        120 => {
            state.handle(Command::Cancel);
            state.lag.games.clear();
        }
        // Otra gráfica: sin nada de NVIDIA y con su propio consejo delante.
        121 | 122 => {
            state.lag = Lag::sample();
            state.turbo.rows = lag::tests::rows(Stage::Missing);
            let facts = state.boost.facts.as_mut().unwrap();
            facts.gpus[0].vendor = if stage == 121 { 0x1002 } else { 0x8086 };
            state.handle(Command::LagTab(Tab::System));
        }
        // Más juegos de los que caben en la ventana pequeña.
        123 => {
            state.handle(Command::LagTab(Tab::Games));
            state.lag.games = [Lag::sample().games, Lag::sample().games].concat();
            state.lag.feedback = Some((true, "Latencia reducida · Fortnite".into()));
        }
        // El plan de Turbo cuenta toda la latencia como un solo paso.
        124 => {
            state.lag = Lag::sample();
            state.turbo = crate::turbo::Turbo::sample();
            state.page = Page::Turbo;
            state.offset = 0;
        }
        // Con un cambio en marcha no se puede pulsar nada de la página.
        _ => {
            state.handle(Command::LagTab(Tab::System));
            let plan = state.lag.plan(&state.turbo.rows, false, None);
            state.lag.begin(&plan.unwrap());
        }
    }
}
fn check_lag(state: &mut State, stage: usize, controls: &[ui::Target]) {
    let count = |wanted: fn(&Command) -> bool| controls.iter().filter(|t| wanted(&t.1)).count();
    let reviews = count(|c| matches!(c, Command::LagReview { .. }));
    let toggles = count(|c| matches!(c, Command::LagToggle(_)));
    match stage {
        100 => assert_eq!((reviews, toggles), (0, 0)),
        101 => assert!(reviews >= 2 && toggles >= 5),
        104 | 106 | 117..=119 => {
            assert_eq!(controls.len(), 2);
            assert_eq!(controls[0].1, Command::Cancel);
            assert_eq!(controls[1].1, Command::Confirm);
        }
        // Todo hecho: solo queda deshacer, en grupo o de uno en uno.
        105 => assert!(toggles == 0 && reviews == state.rows.min(13) + 1),
        107..=115 => assert_eq!(count(|c| *c == Command::MouseTest), 1),
        116 => assert_eq!(count(|c| matches!(c, Command::LagGame(_))), 3),
        120 => assert_eq!(count(|c| matches!(c, Command::LagGame(_))), 0),
        // Una entrada en el menú y otra en el plan.
        124 => assert_eq!(count(|c| *c == Command::Go(Page::Lag)), 2),
        125 => {
            assert!(state.lag_busy() && (reviews, toggles) == (0, 0));
            state.lag = Default::default();
            state.turbo = Default::default();
            state.boost = Default::default();
        }
        _ => {}
    }
    assert!(!state.lag.applying() && !state.tuning());
}

/// Las capas DIB y PNG del icono ya compilado en los recursos.
#[test]
fn app_icon_is_drawn_at_every_size() -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        {
            let imaging: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            for size in [16, 20, 24, 32, 40, 48, 50, 60, 64, 80, 96, 128, 256] {
                let icon = crate::window::app_icon(size)?;
                let frame = imaging.CreateBitmapFromHICON(*icon)?;
                let (mut width, mut height) = (0, 0);
                frame.GetSize(&mut width, &mut height)?;
                assert_eq!((width, height), (size as u32, size as u32));
                let mut pixels = vec![0u8; (width * height * 4) as usize];
                frame.CopyPixels(std::ptr::null(), width * 4, &mut pixels)?;
                assert_eq!(pixels[3], 0, "Esquina opaca a {size} px");
                assert!(
                    pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|p| p[3] == 255 && p[0] > 155 && p[2] < 80)
                );
                assert!(
                    pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|p| p[3] == 255 && p[2] > 225)
                );
            }
        }
        CoUninitialize();
    }
    Ok(())
}

/// Partes del repaso de las pantallas. Cada una es una prueba y corren a la vez.
macro_rules! shares {
    ($($share:literal $name:ident,)*) => {
        const SHARES: usize = [$($share),*].len();
        $(#[test]
        fn $name() -> Result<()> {
            every_screen($share)
        })*
    };
}
shares![
    0 optimization_layout_and_confirmation_1,
    1 optimization_layout_and_confirmation_2,
    2 optimization_layout_and_confirmation_3,
    3 optimization_layout_and_confirmation_4,
    4 optimization_layout_and_confirmation_5,
    5 optimization_layout_and_confirmation_6,
    6 optimization_layout_and_confirmation_7,
    7 optimization_layout_and_confirmation_8,
];

/// Dibuja todas las pantallas en los idiomas, tamaños y temas de una parte, pulsa
/// lo que ofrecen y comprueba que no falta ni se corta ningún texto.
fn every_screen(share: usize) -> Result<()> {
    let _example = Example::start();
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let imaging: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let mut state = State::new();
            state.handle(Command::Go(Page::Optimize));
            // El idioma se fija sin guardarlo.
            let sizes = [
                (990u32, 674u32, 96u32),
                (1146, 762, 96),
                (1485, 1011, 144),
                (1440, 900, 96),
            ];
            for (lang, (width, height, dpi), dark) in looks(sizes).skip(share).step_by(SHARES) {
                i18n::set(lang);
                if state.prefs.dark != dark {
                    state.handle(Command::ToggleDark);
                }
                assert_eq!(state.prefs.dark, dark);
                let mode = if dark { "Dark" } else { "Light" };
                let look = format!("{mode}-{lang:?}-{width}x{height}");
                // Al pedir capturas o aspectos solo se dibujan los elegidos.
                let captures = std::env::var_os("PULSO_TEST_FRAMES").is_some();
                let chosen = captures || std::env::var_os("PULSO_TEST_LOOK").is_some();
                if chosen && !wanted_look(&look) {
                    continue;
                }
                // Los idiomas que solo comprueban sus textos componen las mismas
                // pantallas, pero sobre un punto: pintar los píxeles es lo que tarda.
                let paints = captures || MAIN.contains(&lang) && !audit();
                let (across, down) = if paints { (width, height) } else { (1, 1) };
                let bmp = imaging.CreateBitmap(
                    across,
                    down,
                    &GUID_WICPixelFormat32bppPBGRA,
                    WICBitmapCacheOnLoad,
                )?;
                let rt = factory
                    .CreateWicBitmapRenderTarget(&bmp, &D2D1_RENDER_TARGET_PROPERTIES::default())?;
                let mut c = Canvas::from_render_target(rt, width, height)?;
                // Las capturas muestran el estado final de cada transición.
                c.motion.still = true;
                for stage in 0..STAGES {
                    match stage {
                        0 => {
                            state.handle(Command::Go(Page::Optimize));
                            state.handle(Command::Section(Section::Resources));
                        }
                        3 => state.handle(Command::Section(Section::Startup)),
                        4 => state.handle(Command::Section(Section::Effects)),
                        5 => {
                            state.handle(Command::Go(Page::Cleanup));
                            state.disks = false;
                            state.report = Some(sample_report());
                            state.selected.clear();
                        }
                        6 => state.handle(Command::SelectAll),
                        7 => state.handle(Command::Ask(Action::Remove)),
                        8 => {
                            state.handle(Command::Cancel);
                            state.handle(Command::Go(Page::Settings));
                        }
                        9 => {
                            state.handle(Command::Go(Page::Optimize));
                            state.handle(Command::Section(Section::Startup));
                            state.handle(Command::Startup(0));
                        }
                        10 => {
                            state.handle(Command::Go(Page::Fps));
                            state.handle(Command::Refresh);
                            assert!(state.fps.active.is_none() && !state.fps.lower);
                        }
                        11 => state.handle(Command::ChooseApps),
                        12 => {
                            state.handle(Command::ChooseApps);
                            state.handle(Command::ToggleHd);
                            state.handle(Command::ReviewFps);
                        }
                        13 => {
                            state.handle(Command::Refresh);
                            state.open_fps_command();
                        }
                        14 => {
                            state.report = None;
                            state.selected.clear();
                            state.handle(Command::Go(Page::Home));
                        }
                        15 => {
                            state.handle(Command::Go(Page::Cleanup));
                            state.handle(Command::Disks);
                            let report = sample();
                            state.disk.drives = vec![
                                report.drive.clone(),
                                Drive {
                                    letter: 'D',
                                    label: "HDD".into(),
                                    total: 1 << 40,
                                    free: 300 << 30,
                                },
                            ];
                            state.disk.selected = 'T';
                            state.disk.reports = vec![report];
                            state.disk.picked.clear();
                        }
                        16 => state.handle(Command::DiskView(View::Folders)),
                        17 => state.handle(Command::DiskOpen(1)),
                        18 => {
                            state.handle(Command::DiskView(View::Files));
                            state.handle(Command::DiskToggle(0));
                            state.handle(Command::DiskToggle(2));
                        }
                        19 => state.handle(Command::DiskRecycle),
                        20 => {
                            state.handle(Command::Cancel);
                            state.handle(Command::DiskView(View::Advice));
                            state.handle(Command::DiskClean(None));
                        }
                        21 => {
                            state.handle(Command::Cancel);
                            state.disk.reports.clear();
                        }
                        22 => {
                            state.handle(Command::Go(Page::Optimize));
                            state.handle(Command::Section(Section::Light));
                            let open: Vec<_> = state
                                .optimizer
                                .cards
                                .iter()
                                .filter(|c| c.enabled && !c.undo)
                                .map(|c| c.setting)
                                .collect();
                            for setting in open.into_iter().take(2) {
                                state.handle(Command::Pick(setting));
                            }
                        }
                        23 => state.handle(Command::Review {
                            undo: false,
                            only: None,
                        }),
                        24 => {
                            state.handle(Command::Cancel);
                            state.handle(Command::Section(Section::Advice));
                            assert!(state.optimizer.facts.is_some());
                        }
                        // Portátil modesto con Windows 10: todos los avisos a la vez.
                        25 => {
                            state.optimizer.facts = Some(Facts {
                                gpus: vec![Gpu {
                                    name: "Intel UHD Graphics".into(),
                                    vendor: 0x8086,
                                    vram: 128 << 20,
                                }],
                                screen: Some((1920, 1080, 60)),
                                refresh: Some(144),
                                driver: Some((2023, 5, 2)),
                                today: Some((2026, 12, 15)),
                                hags: Some(false),
                                discord: Some(true),
                                battery: Some(true),
                                ram: Some(8 << 30),
                                build: 19_045,
                                ..Default::default()
                            });
                        }
                        // Restaurar todo con datos de prueba: no toca el equipo.
                        26 => {
                            state.handle(Command::Go(Page::Settings));
                            state.dialog = Some(Dialog::Restore(Restore {
                                plan: None,
                                games: crate::games::tests::sample(),
                                startup: vec![],
                                gpus: 2,
                                apps: 1,
                                turbo: vec![],
                            }));
                        }
                        27 => {
                            state.handle(Command::Go(Page::Home));
                            let sweep = crate::sweep::tests::full();
                            state.dialog = Some(Dialog::Sweep(Box::new(sweep)));
                        }
                        28 => state.handle(Command::Find),
                        29 | 32 => {
                            if stage == 32 {
                                state.handle(Command::Cancel);
                                state.handle(Command::Find);
                            }
                            let Some(Dialog::Search(search)) = state.dialog.as_mut() else {
                                panic!("buscador")
                            };
                            let term = if stage == 32 { "xxyzz" } else { "inicio auto" };
                            for ch in term.chars() {
                                search.type_char(ch);
                            }
                            assert_eq!(search.results.len(), usize::from(stage == 29));
                        }
                        30 => {
                            state.handle(Command::Cancel);
                            state.handle(Command::Graph(Metric::Cpu));
                        }
                        31 => {
                            state.handle(Command::Graph(Metric::Ram));
                            state.handle(Command::WindowSize(15));
                            assert!(matches!(
                                state.dialog,
                                Some(Dialog::Details(Metric::Ram, 15))
                            ));
                        }
                        33 => {
                            state.handle(Command::Cancel);
                            state.handle(Command::OrderBy(crate::state::AppOrder::Cpu));
                        }
                        34 => {
                            state.handle(Command::OrderBy(crate::state::AppOrder::Ram));
                            state.handle(Command::Go(Page::Settings));
                            state.handle(Command::Find);
                            let Some(Dialog::Search(search)) = state.dialog.as_mut() else {
                                panic!("buscador")
                            };
                            for ch in "gpu".chars() {
                                search.type_char(ch);
                            }
                            state.handle(Command::Confirm);
                            assert!(matches!(
                                state.dialog,
                                Some(Dialog::Details(Metric::Gpu, 60))
                            ));
                        }
                        35 => {
                            state.handle(Command::Cancel);
                            assert_eq!(state.page, Page::Settings);
                            state.handle(Command::Route(crate::launcher::Destination::Files));
                            assert!(!state.disks && state.page == Page::Cleanup);
                        }
                        36 => {
                            state.programs = fixture();
                            state.handle(Command::Go(Page::Programs));
                        }
                        37 => state.handle(Command::Program(Act::Inspect(0))),
                        38 => {
                            state.handle(Command::Cancel);
                            for ch in "bruma".chars() {
                                state.handle(Command::Program(Act::Type(ch)));
                            }
                            assert_eq!(state.total(), 1);
                        }
                        39 => state.handle(Command::Program(Act::Inspect(1))),
                        40 => {
                            state.handle(Command::Cancel);
                            state.handle(Command::Program(Act::Tab(Apps::Store)));
                            state.handle(Command::Program(Act::Inspect(9)));
                        }
                        41 => {
                            state.handle(Command::Cancel);
                            state.handle(Command::Program(Act::Tab(Apps::Traces)));
                            state.handle(Command::Program(Act::Cleanup(10)));
                        }
                        42 => {
                            state.handle(Command::Cancel);
                            state.handle(Command::Program(Act::Tab(Apps::Desktop)));
                            state.handle(Command::Program(Act::Sort(Sort::Size)));
                            assert_eq!(state.programs.filtered[0], 6);
                        }
                        43 => state.handle(Command::Program(Act::Inspect(2))),
                        44 => {
                            state.handle(Command::Cancel);
                            state.handle(Command::Program(Act::Type('z')));
                            assert_eq!(state.total(), 0);
                        }
                        45 => {
                            state.handle(Command::Program(Act::Clear));
                            state.handle(Command::Program(Act::Export));
                            assert!(matches!(state.dialog, Some(Dialog::ExportApps)));
                        }
                        46 => state.handle(Command::Cancel),
                        47 => {
                            state.programs = fixture();
                            state.offset = 2;
                            state.handle(Command::Program(Act::Volume(Volume::Drive('D'))));
                            assert_eq!(state.offset, 0);
                            assert_eq!(state.total(), 4);
                            state.handle(Command::Program(Act::Inspect(0)));
                            assert!(state.dialog.is_none());
                        }
                        48 => state.handle(Command::Program(Act::Export)),
                        49 => {
                            state.handle(Command::Cancel);
                            state.handle(Command::Program(Act::Volume(Volume::Unknown)));
                            assert_eq!(state.total(), 1);
                        }
                        50 => state.handle(Command::Program(Act::Tab(Apps::Store))),
                        51 => {
                            state.programs = many_drives();
                            state.handle(Command::Program(Act::DrivePage(true)));
                        }
                        52 => state.handle(Command::Program(Act::Volume(Volume::Drive('Z')))),
                        53 => state.handle(Command::Program(Act::Volume(Volume::Drive('C')))),
                        54 => state.handle(Command::Program(Act::Inspect(0))),
                        55 => state.handle(Command::Cancel),
                        56 => {
                            state.page = Page::Graphics;
                            state.offset = 0;
                            state.notice = None;
                            state.library.games = crate::games::tests::sample();
                            state.handle(Command::Preset(crate::games::Preset::Balanced));
                        }
                        57 => state.handle(Command::ReviewGame(0)),
                        58 => {
                            state.handle(Command::Cancel);
                            state.handle(Command::Preset(crate::games::Preset::Fast));
                            state.handle(Command::ReviewGame(0));
                        }
                        59 => {
                            state.handle(Command::Cancel);
                            state.handle(Command::ReviewGame(2));
                        }
                        60 => {
                            state.handle(Command::Cancel);
                            state.handle(Command::ReviewGame(3));
                            assert!(state.dialog.is_none());
                            state.handle(Command::ReviewGame(1));
                        }
                        61 => {
                            state.handle(Command::Cancel);
                            state.library.games.clear();
                        }
                        62 => state.handle(Command::Go(Page::Processes)),
                        63 => state.handle(Command::Go(Page::History)),
                        64 => {
                            state.handle(Command::Go(Page::Home));
                            state.logged("No hay cambios de AdolfCleanner que restaurar.".into());
                        }
                        65 => {
                            state.handle(Command::Go(Page::Cleanup));
                            state.handle(Command::Disks);
                            let report = sample();
                            state.disk.drives = vec![report.drive.clone()];
                            state.disk.selected = report.drive.letter;
                            state.disk.reports = vec![report];
                            state.disk.picked.clear();
                            state.handle(Command::DiskView(View::Files));
                            assert!(!state.all_selected());
                        }
                        66 => {
                            state.handle(Command::SelectAll);
                            assert!(state.all_selected());
                            state.handle(Command::ToggleDark);
                            assert_eq!(state.prefs.dark, !dark);
                            c.begin(width, height, dpi, !dark)?;
                            ui::draw(&c, &mut state, (-1., -1.), None);
                            c.end()?;
                            assert!(state.all_selected() && c.colors.dark != dark);
                            state.handle(Command::ToggleDark);
                        }
                        67 => {
                            state.handle(Command::DiskView(View::Advice));
                            state.handle(Command::DiskClean(Some(Tip::RecycleBin)));
                            assert!(matches!(state.dialog, Some(Dialog::DiskClean(_, _))));
                        }
                        68..=71 => {
                            state.handle(Command::Cancel);
                            let groups = &mut state.disk.reports[0].groups;
                            *groups = [
                                Tip::Browsers,
                                Tip::AppCaches,
                                Tip::OldDownloads,
                                Tip::Updates,
                                Tip::Crashes,
                                Tip::Unused,
                                Tip::Games,
                                Tip::Windows,
                                Tip::Paging,
                                Tip::Programs,
                                Tip::Temp,
                                Tip::RecycleBin,
                                Tip::Shaders,
                            ]
                            .into_iter()
                            .map(|tip| Group {
                                tip,
                                bytes: 1 << 24,
                                files: 8,
                            })
                            .collect();
                            state.offset = (stage - 68) * 4;
                        }
                        // Nota de salud con datos de prueba: no lee el equipo.
                        72 => {
                            state.handle(Command::Go(Page::Home));
                            state.health = Some(crate::health::Checks {
                                pending: 3,
                                startup: 5,
                                suggestions: 1,
                            });
                        }
                        73 => state.handle(Command::Health),
                        74 => {
                            state.handle(Command::Cancel);
                            let recap = crate::fps::recap::Recap::sample();
                            state.dialog = Some(Dialog::Played(Box::new(recap)));
                        }
                        // Biblioteca con juegos de prueba: no lee los lanzadores.
                        76 => {
                            state.handle(Command::Go(Page::Library));
                            use crate::play::{Installed, Store};
                            state.installed = vec![
                                Installed::sample("Apex Legends", Store::Steam),
                                Installed::sample("Fortnite", Store::Epic),
                                Installed::sample("League of Legends", Store::Riot),
                                Installed::sample("R.E.P.O.", Store::Steam),
                                Installed::sample("Stardew Valley", Store::Steam),
                                Installed::sample("VALORANT", Store::Riot),
                                Installed::sample("Terraria", Store::Steam),
                            ];
                            let now = crate::play::recent::now();
                            state.installed[2].last = now - 600;
                            state.installed[0].last = now - 3 * 86_400;
                        }
                        77 => {
                            state.waiting =
                                Some(crate::state::Waiting::sample(state.installed[2].clone()));
                        }
                        78 => {
                            state.waiting = None;
                            state.handle(Command::Go(Page::History));
                        }
                        // Sin Command::Go: no se buscan los juegos reales del equipo.
                        80 => {
                            state.handle(Command::Go(Page::Home));
                            state.prefs.mascot = true;
                            state.handle(Command::Poke);
                        }
                        81 => {
                            state.handle(Command::Go(Page::Settings));
                            state.notice = None;
                            // GitHub contesta que esta es la última versión.
                            state.release.answer(Some(env!("CARGO_PKG_VERSION")));
                            assert!(state.release.poll() && state.release.up_to_date());
                        }
                        82 => state.handle(Command::ToggleMascot),
                        84 => {
                            state.journal.clear();
                            state.handle(Command::Go(Page::History));
                        }
                        83 => {
                            state.handle(Command::Go(Page::Home));
                            state.changes.push(crate::process::Change::sample(
                                crate::process::App::sample(9, "Fortnite.exe", 1 << 30, true),
                            ));
                            state.handle(Command::Poke);
                        }
                        79 => {
                            state.page = Page::Graphics;
                            state.offset = 0;
                        }
                        // Turbo y Medidor con un equipo de ejemplo.
                        85 => {
                            state.page = Page::Turbo;
                            state.notice = None;
                            state.offset = 0;
                            state.turbo = crate::turbo::Turbo::sample();
                            state.boost = crate::boost::tests::sample();
                            state.library.games = crate::games::tests::sample();
                        }
                        86..=89 => {
                            let risk = Risk::TABS[stage - 85].unwrap();
                            state.handle(Command::TurboTab(Some(risk)));
                            assert_eq!(state.turbo.tab, Some(risk));
                        }
                        90 => {
                            state.handle(Command::TurboTab(Some(Risk::Unsafe)));
                            state.handle(Command::TurboReview(None));
                            assert!(state.dialog.is_none());
                            state.handle(Command::TurboReview(Some("sec-vbs")));
                        }
                        91 => state.handle(Command::AcceptRisk),
                        92 => {
                            state.handle(Command::Cancel);
                            state.handle(Command::TurboTab(Some(Risk::Safe)));
                            state.handle(Command::TurboReview(None));
                        }
                        93 => {
                            state.handle(Command::Cancel);
                            state.page = Page::Meter;
                            state.offset = 0;
                            state.meter = Default::default();
                        }
                        94 => state.meter = Meter::sample(Phase::Waiting(Instant::now())),
                        95 => state.meter = Meter::sample(Phase::Recording),
                        96 => state.meter = Meter::sample(Phase::Idle),
                        97 => {
                            state.handle(Command::Go(Page::Home));
                            state.notice = None;
                        }
                        98 => {
                            state.page = Page::Graphics;
                            state.handle(Command::ReviewGames);
                            assert!(matches!(state.dialog, Some(Dialog::GraphicsAll(_))));
                        }
                        99 => {
                            let mut recap = crate::fps::recap::Recap::sample();
                            recap.fps = state.meter.report.clone();
                            state.dialog = Some(Dialog::Played(Box::new(recap)));
                        }
                        100..=125 => lag_stage(&mut state, stage),
                        126 => {
                            state.handle(Command::Go(Page::Settings));
                            state.handle(Command::Languages);
                        }
                        127..=129 => {
                            let mut sweep = crate::sweep::tests::full();
                            sweep.toggle(crate::sweep::Group::Lag);
                            sweep.start();
                            let good = (true, String::new());
                            let bad = (false, Failure::Cancelled.text().to_string());
                            if stage > 127 {
                                sweep.answer(Part::Windows, &good);
                                let last = if stage == 128 { &bad } else { &good };
                                sweep.answer(Part::Driver, last);
                            }
                            assert_eq!(sweep.finished(), stage > 127);
                            state.handle(Command::Go(Page::Home));
                            state.dialog = Some(Dialog::Sweep(Box::new(sweep)));
                        }
                        // Un sobremesa mal montado: avisos que se arreglan con un cable o en la BIOS.
                        130 => {
                            state.handle(Command::Cancel);
                            state.handle(Command::Go(Page::Optimize));
                            state.handle(Command::Section(Section::Advice));
                            let facts = state.optimizer.facts.as_mut().unwrap();
                            facts.battery = None;
                            facts.hardware = crate::optimize::hardware::tests::sample();
                            facts.hardware.wrong_port = true;
                            facts.hardware.paging = Some(false);
                        }
                        131..=140 => {
                            state.handle(Command::Cancel);
                            state.handle(Command::Go(Page::Lag));
                            state.handle(Command::LagTab(lag::Tab::Net));
                            state.lag.net = net_test(stage - 131);
                        }
                        // Apps de Windows que sobran: el acceso y la lista.
                        141 => {
                            state.lag.net = Default::default();
                            state.programs = preinstalled();
                            state.handle(Command::Go(Page::Programs));
                            state.handle(Command::Program(Act::Tab(Apps::Store)));
                        }
                        142 => state.handle(Command::Program(Act::Spare)),
                        // Actividad de varios días.
                        143 => {
                            state.handle(Command::Cancel);
                            state.journal.clear();
                            state.logged("Optimizar todo · 12 cambios".into());
                            state.journal.add_past(
                                "2026-11-30 21:14",
                                "6 apps · Se quitaron las apps elegidas.",
                            );
                            state.journal.add_past(
                                "2026-09-08 09:05",
                                "Perfil FPS automático · League of Legends",
                            );
                            state.notice = None;
                            state.handle(Command::Go(Page::History));
                        }
                        // Ha salido una versión nueva de la app.
                        144 => {
                            state.release.answer(Some("88.10.20"));
                            assert!(state.release.poll() && state.news().is_some());
                            state.mascot = crate::mascot::Mascot::with_news();
                            state.handle(Command::Go(Page::Home));
                        }
                        145 => state.handle(Command::Go(Page::Settings)),
                        75 => {
                            state.handle(Command::Cancel);
                            state.handle(Command::Go(Page::Fps));
                            state.logged(
                                "Perfil FPS automático · League of Legends · 3 apps como la última vez"
                                    .into(),
                            );
                        }
                        _ => {}
                    }
                    if width == 990 && !dark && audit() {
                        eprintln!("stage {lang:?} {stage}");
                    }
                    c.begin(width, height, dpi, state.prefs.dark)?;
                    let pointer = if stage == 31 {
                        (c.w * 0.57, c.h * 0.59)
                    } else {
                        (-1., -1.)
                    };
                    let controls = ui::draw(&c, &mut state, pointer, None);
                    c.end()?;
                    assert_eq!(c.colors.dark, dark);
                    assert_eq!(
                        controls
                            .iter()
                            .filter(|t| t.1 == Command::ToggleDark)
                            .count(),
                        usize::from(state.dialog.is_none())
                    );
                    if stage == 64 {
                        assert!(controls.iter().any(|t| t.1 == Command::Find));
                        assert!(controls.iter().any(|t| t.1 == Command::Refresh));
                    }
                    let release = Command::Open(crate::optimize::Shortcut::Release);
                    if stage == 8 {
                        assert!(controls.iter().any(|t| t.1 == release));
                        assert!(controls.iter().any(|t| t.1 == Command::ToggleUpdates));
                    }
                    if stage == 0 {
                        let cached = c.brand.borrow();
                        let (px, Some(bitmap)) = cached.as_ref().unwrap() else {
                            panic!("No se pudo dibujar la marca")
                        };
                        assert_eq!(*px, (40. * c.scale).round() as i32);
                        assert_eq!(bitmap.GetPixelSize().width, *px as u32);
                    }
                    if stage == 29 {
                        assert!(!c.widths.borrow().keys().any(|k| k.0 == "inicio auto"));
                    }
                    for (i, t) in controls.iter().enumerate() {
                        let r = t.0;
                        assert!(
                            r.x >= 0.
                                && r.y >= 0.
                                && r.x + r.w <= c.w + 0.1
                                && r.y + r.h <= c.h + 0.1
                        );
                        for u in controls.iter().skip(i + 1) {
                            let b = u.0;
                            assert!(
                                r.x + r.w <= b.x
                                    || b.x + b.w <= r.x
                                    || r.y + r.h <= b.y
                                    || b.y + b.h <= r.y,
                                "{:?} vs {:?}",
                                t.1,
                                u.1
                            );
                        }
                    }
                    let name = format!("{look}-{stage}");
                    if let Some(dir) = std::env::var_os("PULSO_TEST_FRAMES")
                        && wanted(&name, stage)
                    {
                        let mut buffer = vec![0u8; (4 * width * height) as usize];
                        bmp.CopyPixels(std::ptr::null(), 4 * width, &mut buffer)?;
                        let file = std::path::PathBuf::from(dir).join(name + ".bgra");
                        std::fs::write(file, buffer).unwrap();
                    }
                    match stage {
                        0 => {
                            for t in controls {
                                if let Command::Pick(_) = t.1 {
                                    state.handle(t.1);
                                }
                            }
                        }
                        1 if state.optimizer.cards.iter().any(|c| c.selected) => {
                            let cmd = controls
                                .iter()
                                .find(|t| matches!(t.1, Command::Review { undo: false, .. }))
                                .unwrap();
                            state.handle(cmd.1);
                            assert!(state.dialog.is_some());
                        }
                        19 | 20 => {
                            state.handle(Command::Find);
                            assert!(!matches!(state.dialog, Some(Dialog::Search(_))));
                            assert!(state.dialog.is_some());
                            assert_eq!(controls.len(), 2);
                        }
                        15 => assert!(controls.iter().any(|t| t.1 == Command::DiskClean(None))),
                        72 => assert!(controls.iter().any(|t| t.1 == Command::Health)),
                        73 => {
                            assert!(matches!(state.dialog, Some(Dialog::Health)));
                            assert!(controls.iter().any(|t| matches!(t.1, Command::Route(_))));
                        }
                        74 => assert_eq!(controls.len(), 1),
                        76 => {
                            let play = controls
                                .iter()
                                .filter(|t| matches!(t.1, Command::Play(_)))
                                .count();
                            assert_eq!(
                                play,
                                state.rows.min(7),
                                "{lang:?} {width} {dark} {:?} {}",
                                state.dialog.is_some(),
                                state.offset
                            );
                            assert!(controls.iter().any(|t| t.1 == Command::Go(Page::Fps)));
                        }
                        77 => {
                            assert!(controls.iter().any(|t| t.1 == Command::StopWaiting));
                            assert!(!controls.iter().any(|t| matches!(t.1, Command::Play(_))));
                        }
                        78 => assert!(controls.iter().any(|t| t.1 == Command::CopyDiagnostic)),
                        80 => assert!(controls.iter().any(|t| t.1 == Command::Poke)),
                        81 => assert!(controls.iter().any(|t| t.1 == Command::ToggleMascot)),
                        83 => {
                            assert!(controls.iter().any(|t| t.1 == Command::Poke));
                            state.changes.clear();
                        }
                        82 => {
                            assert!(!state.prefs.mascot);
                            state.prefs.mascot = true;
                        }
                        79 => assert!(controls.iter().any(|t| t.1 == Command::Go(Page::Library))),
                        85 => {
                            assert!(controls.iter().any(|t| t.1 == Command::PlayHd));
                            let steps = state.plan().len();
                            assert!(steps >= 6 && steps >= state.rows.min(steps));
                        }
                        86 | 89 => {
                            assert!(controls.iter().any(|t| t.1 == Command::TurboReview(None)));
                        }
                        // Los de riesgo nunca se activan en grupo.
                        87 | 88 => {
                            assert!(!controls.iter().any(|t| t.1 == Command::TurboReview(None)));
                        }
                        90 => {
                            let all: Vec<_> = controls.iter().map(|t| t.1).collect();
                            assert_eq!(all, [Command::Cancel, Command::AcceptRisk]);
                            // Sin aceptar el riesgo, confirmar no aplica nada.
                            state.handle(Command::Confirm);
                            assert!(matches!(state.dialog, Some(Dialog::Turbo(_, false))));
                        }
                        91 => assert_eq!(controls.len(), 3),
                        92 => assert_eq!(controls.len(), 2),
                        93 | 96 => {
                            let measure = |t: &&ui::Target| matches!(t.1, Command::Measure(_));
                            assert_eq!(
                                controls.iter().filter(measure).count(),
                                state.rows.min(state.apps.len())
                            );
                        }
                        94 | 95 => {
                            assert!(controls.iter().any(|t| t.1 == Command::StopMeter));
                            assert!(!controls.iter().any(|t| matches!(t.1, Command::Measure(_))));
                        }
                        97 => assert!(controls.iter().any(|t| t.1 == Command::Go(Page::Turbo))),
                        98 => assert_eq!(controls.len(), 2),
                        99 => {
                            assert_eq!(controls.len(), 1);
                            state.handle(Command::Cancel);
                            state.turbo = Default::default();
                            state.boost = Default::default();
                            state.meter = Default::default();
                            state.library.games.clear();
                        }
                        100..=125 => check_lag(&mut state, stage, &controls),
                        126 => {
                            let choices = i18n::choices();
                            for lang in choices {
                                assert!(controls.iter().any(|t| t.1 == Command::Language(lang)));
                            }
                            assert!(controls.iter().any(|t| t.1 == Command::LanguageTemplate));
                            state.handle(Command::Cancel);
                        }
                        14 | 33 => {
                            assert!(controls.iter().any(|t| t.1 == Command::Find));
                            assert_eq!(
                                controls
                                    .iter()
                                    .filter(|t| matches!(t.1, Command::Graph(_)))
                                    .count(),
                                3
                            );
                        }
                        28 | 29 | 32 => assert!(
                            controls
                                .iter()
                                .all(|t| matches!(t.1, Command::Cancel | Command::Route(_)))
                        ),
                        30 | 31 => assert_eq!(controls.len(), 7),
                        36 | 38 | 42 => assert!(
                            controls
                                .iter()
                                .any(|t| matches!(t.1, Command::Program(Act::Inspect(_))))
                        ),
                        47 => assert!(
                            controls
                                .iter()
                                .any(|t| t.1 == Command::Program(Act::Volume(Volume::Drive('C'))))
                        ),
                        48 => assert!(matches!(state.dialog, Some(Dialog::ExportApps))),
                        56 => {
                            assert_eq!(
                                controls
                                    .iter()
                                    .filter(|t| matches!(t.1, Command::ReviewGame(_)))
                                    .count(),
                                3
                            );
                            assert!(!controls.iter().any(|t| t.1 == Command::ReviewGame(3)));
                        }
                        57..=60 => {
                            assert!(matches!(state.dialog, Some(Dialog::Graphics(_))));
                            assert_eq!(controls.len(), 2);
                            assert_eq!(controls[0].1, Command::Cancel);
                            assert_eq!(controls[1].1, Command::Confirm);
                        }
                        51 => assert!(
                            controls
                                .iter()
                                .any(|t| t.1 == Command::Program(Act::Volume(Volume::Drive('D'))))
                        ),
                        52 => assert!(
                            controls
                                .iter()
                                .any(|t| t.1 == Command::Program(Act::DrivePage(false)))
                        ),
                        37 | 39 | 40 | 41 | 43 | 54 => {
                            assert!(matches!(state.dialog, Some(Dialog::Program(_))));
                            assert_eq!(controls.len(), 2);
                            assert_eq!(controls[0].1, Command::Cancel);
                            assert_eq!(controls[1].1, Command::Confirm);
                            assert!(!state.programs.busy());
                        }
                        18 => assert!(controls.iter().any(|t| t.1 == Command::DiskRecycle)),
                        27 => {
                            let blocks = |t: &&ui::Target| matches!(t.1, Command::Include(_));
                            assert_eq!(controls.iter().filter(blocks).count(), 5);
                            assert_eq!(controls.len(), 7);
                            state.handle(Command::Cancel);
                            assert!(!state.tuning() && state.dialog.is_none());
                            state.handle(Command::Refresh);
                        }
                        131..=140 => {
                            let tests = controls.iter().filter(|t| t.1 == Command::NetTest);
                            assert_eq!(tests.count(), 1);
                        }
                        141 => {
                            assert!(controls.iter().any(|t| t.1 == Command::Program(Act::Spare)))
                        }
                        142 => {
                            // Una casilla por app, y nada se quita sin confirmar.
                            assert_eq!(controls.len(), 17 + 2);
                            state.handle(Command::Program(Act::Pick(0)));
                            assert!(matches!(&state.dialog, Some(Dialog::Spare(p)) if !p[0].on));
                            state.handle(Command::Program(Act::Export));
                            assert!(matches!(state.dialog, Some(Dialog::Spare(_))));
                            state.handle(Command::Cancel);
                            assert!(state.dialog.is_none() && !state.programs.busy());
                        }
                        143 => assert!(controls.iter().any(|t| t.1 == Command::ClearHistory)),
                        // El aviso lleva a Ajustes, y allí está la descarga.
                        144 | 145 => {
                            let settings = Command::Go(Page::Settings);
                            assert_eq!(controls.iter().filter(|t| t.1 == settings).count(), 2);
                            assert_eq!(controls.iter().any(|t| t.1 == release), stage == 145);
                            if stage == 145 {
                                state.release = crate::release::Watch::blank();
                            }
                        }
                        127..=129 => {
                            assert_eq!(controls.len(), if stage == 127 { 1 } else { 2 });
                            state.handle(Command::Cancel);
                        }
                        2 | 7 | 9 | 12 | 13 | 23 | 26 if state.dialog.is_some() => {
                            assert_eq!(controls.len(), 2);
                            assert_eq!(controls[0].1, Command::Cancel);
                            state.handle(Command::Cancel);
                            assert!(!state.tuning());
                            assert!(state.fps.active.is_none());
                            state.handle(Command::Refresh);
                        }
                        5 | 6 => assert!(controls.iter().any(|t| t.1 == Command::SelectAll)),
                        _ => {}
                    }
                }
            }
            i18n::set(i18n::Lang::Es);
        }
        CoUninitialize();
    }
    let mut missing = i18n::misses::take();
    // El selector escribe cada idioma con su propio nombre.
    let languages = i18n::choices().into_iter().map(i18n::Lang::native);
    let names: Vec<_> = NAMES.into_iter().chain(languages).collect();
    missing.retain(|text| !names.contains(&text.as_str()));
    assert!(missing.is_empty(), "Sin traducción: {missing:#?}");
    let mut plain = PLAIN.take();
    plain.retain(|(_, text), skipped| *skipped && !names.contains(&text.as_str()));
    assert!(plain.is_empty(), "Dibujados sin traducir: {plain:#?}");
    let cut = CUT.take();
    assert!(cut.is_empty(), "Textos cortados: {cut:#?}");
    Ok(())
}

/// Logos reales de este equipo, solo lectura:
/// `PULSO_TEST_FRAMES=<carpeta> cargo test -- --ignored real_logos --nocapture`.
#[test]
#[ignore]
fn real_logos() -> Result<()> {
    let Some(dir) = std::env::var_os("PULSO_TEST_FRAMES") else {
        return Ok(());
    };
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let imaging: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let (width, height) = (990u32, 674u32);
            let bmp = imaging.CreateBitmap(
                width,
                height,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapCacheOnLoad,
            )?;
            let rt = factory
                .CreateWicBitmapRenderTarget(&bmp, &D2D1_RENDER_TARGET_PROPERTIES::default())?;
            let mut c = Canvas::from_render_target(rt, width, height)?;
            c.motion.still = true;
            let mut state = State::new();
            state.installed = crate::play::scan_all();
            state.page = Page::Library;
            state.programs.refresh(None);
            while state.programs.busy() {
                std::thread::sleep(std::time::Duration::from_millis(50));
                state.programs.poll();
            }
            for (name, page) in [("library", Page::Library), ("programs", Page::Programs)] {
                state.page = page;
                state.offset = 0;
                for page_no in 0..3 {
                    c.begin(width, height, 96, false)?;
                    ui::draw(&c, &mut state, (-1., -1.), None);
                    c.end()?;
                    let mut buffer = vec![0u8; (4 * width * height) as usize];
                    bmp.CopyPixels(std::ptr::null(), 4 * width, &mut buffer)?;
                    let file = std::path::PathBuf::from(&dir).join(format!(
                        "Light-Es-{width}x{height}-real-{name}-{page_no}.bgra"
                    ));
                    std::fs::write(file, buffer).unwrap();
                    state.offset += state.rows;
                }
            }
            state.page = Page::Programs;
            for wanted in ["League of Legends", "Node.js", "Oracle VirtualBox"] {
                let p = &state.programs;
                let Some(at) = p
                    .filtered
                    .iter()
                    .position(|&i| p.entry(i).is_some_and(|e| e.name.starts_with(wanted)))
                else {
                    continue;
                };
                state.offset = at;
                c.begin(width, height, 96, true)?;
                ui::draw(&c, &mut state, (-1., -1.), None);
                c.end()?;
                let mut buffer = vec![0u8; (4 * width * height) as usize];
                bmp.CopyPixels(std::ptr::null(), 4 * width, &mut buffer)?;
                let file = std::path::PathBuf::from(&dir).join(format!(
                    "Dark-Es-{width}x{height}-real-{}.bgra",
                    &wanted[..4]
                ));
                std::fs::write(file, buffer).unwrap();
            }
            let p = &state.programs;
            let missing: Vec<&str> = p
                .filtered
                .iter()
                .filter_map(|&i| p.entry(i))
                .filter(|e| e.icon.is_empty())
                .map(|e| e.name.as_str())
                .collect();
            println!(
                "programas: {} · sin logo: {} {missing:?}",
                p.filtered.len(),
                missing.len()
            );
        }
        CoUninitialize();
    }
    Ok(())
}

/// Hoja con todos los estados de Adi en ambos temas:
/// `PULSO_TEST_FRAMES=<carpeta> cargo test -- --ignored adi_moods`.
#[test]
#[ignore]
fn adi_moods() -> Result<()> {
    use crate::mascot::Mood;
    let Some(dir) = std::env::var_os("PULSO_TEST_FRAMES") else {
        return Ok(());
    };
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let imaging: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let (width, height) = (990u32, 674u32);
            let bmp = imaging.CreateBitmap(
                width,
                height,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapCacheOnLoad,
            )?;
            let rt = factory
                .CreateWicBitmapRenderTarget(&bmp, &D2D1_RENDER_TARGET_PROPERTIES::default())?;
            let mut c = Canvas::from_render_target(rt, width, height)?;
            c.motion.still = true;
            for dark in [false, true] {
                c.begin(width, height, 96, dark)?;
                c.fill(rect(0., 0., 990., 674.), 0., c.colors.bg);
                for (i, mood) in [
                    Mood::Calm,
                    Mood::Proud,
                    Mood::Busy,
                    Mood::Playing,
                    Mood::Hot,
                    Mood::Worried,
                    Mood::Asleep,
                ]
                .into_iter()
                .enumerate()
                {
                    let (x, y) = (130. + (i % 4) as f32 * 240., 290. + (i / 4) as f32 * 320.);
                    c.adi_still(x, y, 2., mood);
                }
                c.end()?;
                let mut buffer = vec![0u8; (4 * width * height) as usize];
                bmp.CopyPixels(std::ptr::null(), 4 * width, &mut buffer)?;
                let mode = if dark { "Dark" } else { "Light" };
                let file = std::path::PathBuf::from(&dir)
                    .join(format!("{mode}-Es-{width}x{height}-adi.bgra"));
                std::fs::write(file, buffer).unwrap();
            }
        }
        CoUninitialize();
    }
    Ok(())
}

/// Tiempo de procesador que cuesta dibujar cada página en una ventana real,
/// sin llegar a mostrarla. Solo mide: no cambia nada del equipo.
#[test]
#[ignore = "mide este equipo"]
fn frame_cost() -> Result<()> {
    use windows::Win32::{
        Foundation::FILETIME,
        System::Threading::{GetCurrentProcess, GetProcessTimes},
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP},
    };
    const FRAMES: u32 = 100;
    let cpu = || {
        let mut t = [FILETIME::default(); 4];
        let [made, ended, kernel, user] = &mut t;
        unsafe { GetProcessTimes(GetCurrentProcess(), made, ended, kernel, user) }.unwrap();
        let ms = |f: &FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64;
        (ms(kernel) + ms(user)) / 10_000.
    };
    let (w, h) = (1432, 953);
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let style = WINDOW_EX_STYLE::default();
        let class = w!("STATIC");
        let hwnd = CreateWindowExW(
            style, class, None, WS_POPUP, 0, 0, w as i32, h as i32, None, None, None, None,
        )?;
        {
            let mut c = Canvas::new(hwnd, w, h)?;
            let mut state = State::new();
            state.lag = Lag::sample();
            state.turbo = crate::turbo::Turbo::sample();
            for page in [
                Page::Home,
                Page::Turbo,
                Page::Lag,
                Page::Optimize,
                Page::Fps,
                Page::Settings,
            ] {
                state.handle(Command::Go(page));
                let mut start = 0.;
                for frame in 0..FRAMES + 20 {
                    // Los primeros fotogramas cargan iconos y formatos.
                    if frame == 20 {
                        start = cpu();
                    }
                    c.begin(w, h, 120, true)?;
                    ui::draw(&c, &mut state, (0., 0.), None);
                    c.end()?;
                }
                let cost = (cpu() - start) / f64::from(FRAMES);
                println!("{page:?}: {cost:.2} ms por fotograma");
            }
        }
        DestroyWindow(hwnd)?;
        CoUninitialize();
    }
    Ok(())
}
