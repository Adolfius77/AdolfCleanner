//! Ajustes persistentes. La vista solo propone operaciones de una lista cerrada.
//! Primero se muestra la diferencia y se guarda el original antes de escribir.
//! Cada valor se vuelve a leer al confirmar y después de la escritura.
pub mod advice;
mod graphics;
pub mod hardware;
mod native;
pub mod session;
pub mod startup;
#[cfg(test)]
pub(crate) mod tests;

pub use native::Shortcut;
use windows::Win32::System::SystemServices::GUID_MIN_POWER_SAVINGS;

/// Primera compilación de Windows 11.
const WINDOWS_11: u32 = 22_000;
pub fn windows_11() -> bool {
    native::windows_build() >= WINDOWS_11
}

const HIGH: u128 = GUID_MIN_POWER_SAVINGS.to_u128();
/// Modos de energía de Windows 11 (el control deslizante de Configuración).
pub const BEST_PERFORMANCE: u128 = 0xded574b5_45a0_4f42_8737_46345c09c238;
pub const BETTER_PERFORMANCE: u128 = 0x3af9b8d9_7c97_431d_ad78_34a8bfea439f;
pub const BEST_EFFICIENCY: u128 = 0x961cc777_2547_4f9d_8174_7d86181b8a7a;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Setting {
    Capture,
    Reopen,
    Gaming,
    Power,
    Windows,
    Menus,
    MenuDelay,
    Controls,
    Windowed,
    Background,
    Transparency,
    Suggestions,
    WebSearch,
    EndTask,
    StorageSense,
    Keyboard,
    Fades,
    Taskbar,
    Privacy,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    #[default]
    Resources,
    Startup,
    Effects,
    /// Ajustes de las guías y herramientas populares que son seguros y reversibles.
    Light,
    /// Diagnóstico del equipo con recomendaciones.
    Advice,
}
impl Section {
    /// Pestañas de Optimizar PC en el orden en que se muestran.
    pub const TABS: [Section; 5] = [
        Section::Resources,
        Section::Startup,
        Section::Effects,
        Section::Light,
        Section::Advice,
    ];
}
const RESOURCES: [Setting; 4] = [
    Setting::Reopen,
    Setting::Capture,
    Setting::Gaming,
    Setting::Power,
];
const EFFECTS: [Setting; 4] = [
    Setting::Windows,
    Setting::Menus,
    Setting::MenuDelay,
    Setting::Controls,
];
/// Lo que aplica «Optimizar todo»: mejoras sin contrapartidas para casi nadie.
/// Quedan fuera las que cambian el aspecto, el tacto del mouse, las capturas
/// de juego o las notificaciones de las apps en segundo plano.
pub const QUICK: [Setting; 7] = [
    Setting::Gaming,
    Setting::Power,
    Setting::MenuDelay,
    Setting::Windowed,
    Setting::Suggestions,
    Setting::EndTask,
    Setting::StorageSense,
];
/// Página Latencia: primero lo que se nota jugando y después el escritorio.
pub const LAG: [Setting; 10] = [
    Setting::Power,
    Setting::Gaming,
    Setting::Windowed,
    Setting::Controls,
    Setting::Keyboard,
    Setting::MenuDelay,
    Setting::Menus,
    Setting::Fades,
    Setting::Windows,
    Setting::Taskbar,
];
/// Los de Latencia que no tienen tarjeta en Optimizar PC.
const LAG_ONLY: [Setting; 3] = [Setting::Keyboard, Setting::Fades, Setting::Taskbar];
/// Todos los ajustes que AdolfCleanner puede cambiar y restaurar.
const ALL: [&[Setting]; 4] = [&RESOURCES, &EFFECTS, &LIGHT, &LAG_ONLY];
pub const LIGHT: [Setting; 8] = [
    Setting::Windowed,
    Setting::Background,
    Setting::Transparency,
    Setting::Suggestions,
    Setting::WebSearch,
    Setting::Privacy,
    Setting::EndTask,
    Setting::StorageSense,
];
impl Setting {
    pub fn title(self) -> &'static str {
        match self {
            Self::Gaming => "Modo de juego de Windows",
            Self::Capture => "Grabación de juegos",
            Self::Reopen => "Reapertura automática",
            Self::Power => "Plan de energía",
            Self::Windows => "Animaciones de ventanas",
            Self::Menus => "Animaciones de menús",
            Self::MenuDelay => "Retraso de submenús",
            Self::Controls => "Teclado y mouse para jugar",
            Self::Windowed => "Juegos en ventana optimizados",
            Self::Background => "Apps en segundo plano",
            Self::Transparency => "Efectos de transparencia",
            Self::Suggestions => "Sugerencias y anuncios de Windows",
            Self::WebSearch => "Búsqueda web en Inicio",
            Self::EndTask => "Finalizar tarea en la barra",
            Self::StorageSense => "Sensor de almacenamiento",
            Self::Keyboard => "Repetición del teclado",
            Self::Fades => "Fundidos y listas",
            Self::Taskbar => "Animaciones de la barra de tareas",
            Self::Privacy => "Privacidad de Windows",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Gaming => "Windows da preferencia a tus juegos cuando los reconoce.",
            Self::Power => "Alto rendimiento puede consumir más batería y generar más calor.",
            Self::Capture => {
                "Evita que Windows y Xbox Game Bar graben mientras juegas. No podrás guardar clips."
            }
            Self::Reopen => {
                "Evita que Windows vuelva a abrir las apps compatibles de tu sesión anterior."
            }
            Self::Windows => {
                "Quita la transición al minimizar y restaurar ventanas del escritorio."
            }
            Self::Menus => "Abre los menús clásicos sin esperar a que termine la animación.",
            Self::MenuDelay => {
                "Abre los submenús al instante, sin la espera de casi medio segundo."
            }
            Self::Controls => {
                "Sin aceleración del mouse ni avisos de Teclas especiales al pulsar Shift."
            }
            Self::Windowed => "Menos retraso en juegos DirectX en ventana o sin bordes.",
            Self::Background => "Las apps de la Tienda cerradas dejan de ejecutarse y avisar.",
            Self::Transparency => "Barra de tareas y menús opacos. Menos trabajo para la GPU.",
            Self::Suggestions => "Sin consejos, apps promocionadas ni instalaciones silenciosas.",
            Self::WebSearch => "Busca solo en tu equipo, sin destacados ni resultados de Bing.",
            Self::EndTask => "Cierra un juego bloqueado con clic derecho en la barra de tareas.",
            Self::StorageSense => {
                "Borra temporales si falta espacio. Papelera y Descargas intactas."
            }
            Self::Keyboard => "Al mantener una tecla, se repite antes y más rápido.",
            Self::Fades => "Listas, selecciones y avisos aparecen sin animación.",
            Self::Privacy => "Sin identificador de publicidad, ofertas según tu uso ni encuestas.",
            Self::Taskbar => {
                "Los botones de la barra cambian sin transición. Se nota al volver a iniciar sesión."
            }
        }
    }
    fn keys(self) -> &'static [Key] {
        match self {
            Self::Gaming => &[Key::Game, Key::GamePermission],
            Self::Capture => &[Key::HistoryCapture, Key::AppCapture, Key::GameDvr],
            Self::Reopen => &[Key::RestartApps],
            Self::Power => &[Key::Scheme],
            Self::Windows => &[Key::Minimize],
            Self::Menus => &[Key::Menu],
            Self::MenuDelay => &[Key::MenuDelay],
            Self::Controls => &[
                Key::PointerAccel,
                Key::StickyHotkey,
                Key::FilterHotkey,
                Key::ToggleHotkey,
            ],
            Self::Windowed => &[Key::SwapEffect],
            Self::Background => &[Key::BackgroundApps],
            Self::Transparency => &[Key::Transparency],
            Self::Suggestions => &[
                Key::SilentApps,
                Key::PaneSuggestions,
                Key::SoftLanding,
                Key::StartSuggestions,
                Key::Tips,
                Key::SettingsContent,
                Key::SettingsSuggested,
                Key::SettingsOffers,
            ],
            Self::WebSearch => &[Key::BingSearch, Key::SearchHighlights],
            Self::EndTask => &[Key::EndTask],
            Self::StorageSense => &[
                Key::SenseOn,
                Key::SenseTemp,
                Key::SenseBin,
                Key::SenseDownloads,
            ],
            Self::Keyboard => &[Key::RepeatDelay, Key::RepeatSpeed],
            Self::Fades => &[Key::ListAnimation, Key::SelectionFade, Key::TipAnimation],
            Self::Taskbar => &[Key::TaskbarMotion],
            Self::Privacy => &[Key::AdvertisingId, Key::Tailored, Key::Surveys],
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
enum Key {
    HistoryCapture,
    RestartApps,
    Game,
    GamePermission,
    Scheme,
    Minimize,
    Menu,
    AppCapture,
    GameDvr,
    MenuDelay,
    PointerAccel,
    StickyHotkey,
    FilterHotkey,
    ToggleHotkey,
    SwapEffect,
    BackgroundApps,
    Transparency,
    SilentApps,
    PaneSuggestions,
    SoftLanding,
    StartSuggestions,
    Tips,
    SettingsContent,
    SettingsSuggested,
    SettingsOffers,
    BingSearch,
    SearchHighlights,
    EndTask,
    SenseOn,
    SenseTemp,
    SenseBin,
    SenseDownloads,
    /// Modo de energía con el equipo enchufado. Se usa si no existe Alto rendimiento.
    PowerMode,
    /// Espera antes de repetir una tecla: de 0 (250 ms) a 3 (1 s).
    RepeatDelay,
    /// Velocidad de repetición: de 0 (la más lenta) a 31.
    RepeatSpeed,
    ListAnimation,
    SelectionFade,
    TipAnimation,
    TaskbarMotion,
    AdvertisingId,
    /// Consejos y ofertas según los datos de diagnóstico.
    Tailored,
    /// Preguntas de Windows sobre qué tal funciona.
    Surveys,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Value {
    Default,
    Flag(bool),
    Scheme(u128),
    /// Milisegundos, o el nivel de la repetición del teclado.
    Number(u32),
}
/// Retraso máximo que Pulso acepta como original. Windows usa 400 ms.
const MAX_DELAY: u32 = 10_000;
const FASTEST_REPEAT: u32 = 31;
/// En algunos equipos Windows guarda un 2 en las experiencias personalizadas: ni
/// sí ni no. Se trata como sin decidir y al deshacer vuelve tal cual.
const UNDECIDED: u32 = 2;
impl Key {
    fn goal(self) -> Value {
        match self {
            Self::Scheme => Value::Scheme(HIGH),
            Self::PowerMode => Value::Scheme(BEST_PERFORMANCE),
            Self::MenuDelay | Self::RepeatDelay => Value::Number(0),
            Self::RepeatSpeed => Value::Number(FASTEST_REPEAT),
            Self::Game
            | Self::GamePermission
            | Self::SwapEffect
            | Self::BackgroundApps
            | Self::EndTask
            | Self::SenseOn
            | Self::SenseTemp => Value::Flag(true),
            _ => Value::Flag(false),
        }
    }
    /// Primera compilación de Windows que entiende el valor.
    fn min_build(self) -> u32 {
        match self {
            // Windows 11 22H2, donde apareció «Optimizaciones para juegos en ventana».
            Self::SwapEffect => 22_621,
            // Windows 11 23H2, con «Finalizar tarea» en la barra de tareas.
            Self::EndTask => 22_631,
            _ => 0,
        }
    }
    /// Valores del registro que pueden no existir.
    fn optional(self) -> bool {
        matches!(
            self,
            Self::Game
                | Self::GamePermission
                | Self::HistoryCapture
                | Self::RestartApps
                | Self::AppCapture
                | Self::GameDvr
                | Self::SwapEffect
                | Self::BackgroundApps
                | Self::Transparency
                | Self::SilentApps
                | Self::PaneSuggestions
                | Self::SoftLanding
                | Self::StartSuggestions
                | Self::Tips
                | Self::SettingsContent
                | Self::SettingsSuggested
                | Self::SettingsOffers
                | Self::BingSearch
                | Self::SearchHighlights
                | Self::EndTask
                | Self::SenseOn
                | Self::SenseTemp
                | Self::SenseBin
                | Self::SenseDownloads
                | Self::TaskbarMotion
                | Self::AdvertisingId
                | Self::Tailored
                | Self::Surveys
        )
    }
    /// Número más alto que Windows puede tener guardado en las claves numéricas.
    fn limit(self) -> Option<u32> {
        match self {
            Self::MenuDelay => Some(MAX_DELAY),
            Self::RepeatDelay => Some(3),
            Self::RepeatSpeed => Some(FASTEST_REPEAT),
            _ => None,
        }
    }
    fn accepts(self, v: Value) -> bool {
        match v {
            Value::Default => self.optional(),
            Value::Flag(_) => {
                self.limit().is_none() && !matches!(self, Self::Scheme | Self::PowerMode)
            }
            // En los modos de energía, el GUID nulo es «Equilibrado».
            Value::Scheme(id) => (self == Self::Scheme && id != 0) || self == Self::PowerMode,
            Value::Number(n) if self == Self::Tailored => n == UNDECIDED,
            Value::Number(n) => self.limit().is_some_and(|max| n <= max),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Failure {
    Read,
    Changed,
    Backup,
    Write,
    Verify,
    Unavailable,
    Busy,
    Partial,
    Unsupported,
}
impl Failure {
    fn message(self) -> &'static str {
        match self {
            Self::Read => "Windows no informó el valor actual",
            Self::Changed => "El valor cambió. Vuelve a revisarlo",
            Self::Backup => "No se pudo verificar el respaldo",
            Self::Write => "Windows rechazó el ajuste",
            Self::Verify => "No se pudo verificar el cambio",
            Self::Unavailable => "Plan no disponible",
            Self::Busy => "Hay otra operación en curso",
            Self::Partial => "Cambio parcial. Revisa el estado y usa Restaurar",
            Self::Unsupported => "Requiere una versión más reciente de Windows 11",
        }
    }
}
type Result<T> = std::result::Result<T, Failure>;
trait System {
    fn current(&self, key: Key) -> Result<Value>;
    fn backup(&self, key: Key) -> Result<Option<Value>>;
    fn save(&mut self, key: Key, value: Option<Value>) -> Result<()>;
    fn set(&mut self, key: Key, value: Value) -> Result<()>;
    fn available(&self, id: u128) -> bool;
    fn scheme_name(&self, id: u128) -> String;
    /// Número de compilación de Windows.
    fn build(&self) -> u32;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Field {
    key: Key,
    now: Value,
    saved: Option<Value>,
}
impl Field {
    fn read(system: &impl System, key: Key) -> Result<Self> {
        if system.build() < key.min_build() {
            return Err(Failure::Unsupported);
        }
        let now = system.current(key)?;
        let saved = system.backup(key)?;
        if !key.accepts(now) {
            return Err(Failure::Read);
        }
        if saved.is_some_and(|v| !key.accepts(v) || v == key.goal()) {
            return Err(Failure::Backup);
        }
        Ok(Self { key, now, saved })
    }
    fn ours(self) -> bool {
        self.now == self.key.goal() && self.saved.is_some()
    }
    fn target(self, undo: bool) -> Option<Value> {
        if undo {
            return if self.ours() { self.saved } else { None };
        }
        // Deja intacta la clave de compatibilidad si Windows no la utiliza.
        if self.key == Key::GamePermission && self.now == Value::Default {
            return None;
        }
        (self.now != self.key.goal()).then(|| self.key.goal())
    }
    fn execute(self, system: &mut impl System, undo: bool) -> Result<()> {
        let Some(target) = self.target(undo) else {
            return Ok(());
        };
        if Self::read(system, self.key)? != self {
            return Err(Failure::Changed);
        }
        if !undo {
            system.save(self.key, Some(self.now))?;
            if system.backup(self.key)? != Some(self.now) {
                return Err(Failure::Backup);
            }
        }
        if system.current(self.key)? != self.now {
            if !undo {
                system.save(self.key, self.saved)?;
            }
            return Err(Failure::Changed);
        }
        let outcome = system.set(self.key, target);
        let actual = system.current(self.key).map_err(|_| Failure::Verify)?;
        if actual != target {
            if !undo {
                system.save(self.key, self.saved)?;
            }
            outcome?;
            return Err(Failure::Verify);
        }
        if undo {
            system.save(self.key, None)?;
        }
        Ok(())
    }
    fn rollback(self, system: &mut impl System, undo: bool) -> Result<()> {
        let Some(target) = self.target(undo) else {
            return Ok(());
        };
        if system.current(self.key)? != target {
            return Err(Failure::Changed);
        }
        if undo {
            system.save(self.key, self.saved)?;
        }
        system.set(self.key, self.now)?;
        if system.current(self.key)? != self.now {
            return Err(Failure::Verify);
        }
        if !undo {
            system.save(self.key, self.saved)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OptionState {
    pub setting: Setting,
    pub status: String,
    pub undo: bool,
    pub enabled: bool,
    pub selected: bool,
    pub ready: bool,
    fields: Vec<Field>,
    pub destination: String,
}
impl OptionState {
    fn inspect(system: &impl System, setting: Setting) -> Self {
        let mut card = Self {
            setting,
            status: String::new(),
            undo: false,
            enabled: false,
            selected: false,
            ready: false,
            fields: vec![],
            destination: String::new(),
        };
        if let Err(err) = card.load(system) {
            card.status = err.message().into();
            card.enabled = false;
            card.ready = false;
        }
        card
    }
    /// Claves de la opción. Sin el plan Alto rendimiento, la tarjeta de energía
    /// usa el modo de energía de Windows 11, igual que el deslizante de Configuración.
    fn keys(&self, system: &impl System) -> &'static [Key] {
        let saved = |k| matches!(system.backup(k), Ok(Some(_)));
        let mode = saved(Key::PowerMode)
            || (!saved(Key::Scheme)
                && !system.available(HIGH)
                && system.current(Key::PowerMode).is_ok());
        if self.setting == Setting::Power && mode {
            &[Key::PowerMode]
        } else {
            self.setting.keys()
        }
    }
    pub fn power_mode(&self) -> bool {
        self.fields.first().is_some_and(|f| f.key == Key::PowerMode)
    }
    pub fn title(&self) -> &'static str {
        if self.power_mode() {
            "Modo de energía"
        } else {
            self.setting.title()
        }
    }
    pub fn description(&self) -> &'static str {
        if self.power_mode() {
            "Máximo rendimiento con el equipo enchufado. Consume más y genera más calor."
        } else {
            self.setting.description()
        }
    }
    fn load(&mut self, system: &impl System) -> Result<()> {
        self.fields = self
            .keys(system)
            .iter()
            .map(|&k| Field::read(system, k))
            .collect::<Result<_>>()?;
        self.undo = self.fields.iter().any(|f| f.ours());
        self.enabled = self.fields.iter().any(|f| f.target(self.undo).is_some());
        self.ready = !self.enabled || self.undo;
        let label = |after: bool| -> String {
            let values: Vec<Value> = self
                .fields
                .iter()
                .map(|&f| {
                    if after {
                        f.target(self.undo).unwrap_or(f.now)
                    } else {
                        f.now
                    }
                })
                .collect();
            match values[0] {
                Value::Scheme(id) => system.scheme_name(id),
                Value::Number(step) if self.setting == Setting::Keyboard => {
                    if values
                        .iter()
                        .zip(&self.fields)
                        .all(|(v, f)| *v == f.key.goal())
                    {
                        "La más rápida".into()
                    } else {
                        format!("{} ms", (step + 1) * 250)
                    }
                }
                Value::Number(0) => "Al instante".into(),
                Value::Number(ms) => format!("{ms} ms"),
                _ => describe(self.setting, &values).into(),
            }
        };
        self.status = label(false);
        self.destination = label(true);
        if self.fields[0].key == Key::Scheme
            && self.enabled
            && let Some(Value::Scheme(id)) = self.fields[0].target(self.undo)
            && !system.available(id)
        {
            return Err(Failure::Unavailable);
        }
        Ok(())
    }
    fn execute(&self, system: &mut impl System) -> Result<()> {
        let fresh = Self::inspect(system, self.setting);
        if !fresh.enabled || fresh.fields != self.fields || self.undo != fresh.undo {
            return Err(Failure::Changed);
        }
        for (i, f) in self.fields.iter().enumerate() {
            if let Err(error) = f.execute(system, self.undo) {
                for previous in self.fields[..i].iter().rev() {
                    previous
                        .rollback(system, self.undo)
                        .map_err(|_| Failure::Partial)?;
                }
                return Err(error);
            }
        }
        Ok(())
    }
}

/// Estado legible de una opción a partir de sus valores.
fn describe(setting: Setting, values: &[Value]) -> &'static str {
    let first = values[0];
    // Varios valores: basta con que uno siga activo. Sin valor o sin decidir,
    // Windows lo activa.
    let any_on = values.iter().any(|v| *v != Value::Flag(false));
    let pick = |on: bool, yes: &'static str, no: &'static str| if on { yes } else { no };
    match setting {
        Setting::Gaming => match (first, values[1]) {
            (Value::Flag(false), _) | (_, Value::Flag(false)) => "Desactivado",
            (Value::Flag(true), _) => "Activado",
            _ => "Predeterminado",
        },
        Setting::Capture if values.iter().all(|v| *v == Value::Default) => "Según Windows",
        Setting::Capture | Setting::Transparency | Setting::WebSearch => {
            pick(any_on, "Activada", "Desactivada")
        }
        Setting::Controls | Setting::Fades => pick(any_on, "Activados", "Desactivados"),
        Setting::Suggestions | Setting::Taskbar => pick(any_on, "Activadas", "Desactivadas"),
        Setting::Reopen | Setting::Windowed => match first {
            Value::Default => "Según Windows",
            Value::Flag(true) => "Activada",
            _ => "Desactivada",
        },
        Setting::Background => pick(first == Value::Flag(true), "Bloqueadas", "Permitidas"),
        Setting::Privacy => pick(any_on, "Compartes datos", "Protegida"),
        Setting::EndTask => pick(first == Value::Flag(true), "Activado", "Desactivado"),
        Setting::StorageSense => {
            let goals = Setting::StorageSense.keys().iter().map(|k| k.goal());
            if values.iter().copied().eq(goals) {
                "Solo temporales"
            } else {
                pick(first == Value::Flag(true), "Activado", "Desactivado")
            }
        }
        _ => pick(first == Value::Flag(true), "Activadas", "Desactivadas"),
    }
}

#[derive(Default)]
pub struct Optimizer {
    pub section: Section,
    pub startup: Vec<startup::Entry>,
    pub cards: Vec<OptionState>,
    pub feedback: Option<(bool, String)>,
    /// Datos del equipo para la sección Tu equipo.
    pub facts: Option<advice::Facts>,
}
#[derive(Clone, Debug)]
pub struct Plan {
    pub entries: Vec<OptionState>,
    pub undo: bool,
}
/// Estado de varios ajustes en este equipo. Solo lee.
pub fn inspect(settings: &[Setting]) -> Vec<OptionState> {
    let system = native::Windows;
    settings
        .iter()
        .map(|&setting| OptionState::inspect(&system, setting))
        .collect()
}
impl Plan {
    /// Los cambios de la lista que se pueden hacer en ese sentido.
    pub fn of<'a>(options: impl Iterator<Item = &'a OptionState>, undo: bool) -> Option<Self> {
        let entries: Vec<_> = options
            .filter(|c| c.enabled && c.undo == undo)
            .cloned()
            .collect();
        (!entries.is_empty()).then_some(Self { entries, undo })
    }
    fn run(&self, system: &mut impl System) -> Vec<(bool, String)> {
        self.entries
            .iter()
            .map(|card| {
                let title = card.title();
                match card.execute(system) {
                    Ok(()) => (true, format!("{title} · {}", card.destination)),
                    Err(e) => (false, format!("{title} · {}", e.message())),
                }
            })
            .collect()
    }
    pub fn lines(&self) -> String {
        self.entries
            .iter()
            .map(|c| format!("{} · {} → {}", c.title(), c.status, c.destination))
            .collect::<Vec<_>>()
            .join("\n")
    }
}
impl Optimizer {
    fn read(&mut self, system: &impl System) {
        let settings: &[Setting] = match self.section {
            Section::Resources => &RESOURCES,
            Section::Effects => &EFFECTS,
            Section::Light => &LIGHT,
            Section::Startup | Section::Advice => &[],
        };
        self.cards = settings
            .iter()
            .map(|&s| OptionState::inspect(system, s))
            .collect();
        self.feedback = None;
    }
    pub fn refresh(&mut self) {
        self.read(&native::Windows);
        #[cfg(test)]
        if let Some(windows) = crate::example::windows() {
            self.read(&windows);
        }
        self.startup = if self.section == Section::Startup {
            startup::list()
        } else {
            Vec::new()
        };
    }
    pub fn select(&mut self, setting: Setting) {
        if let Some(c) = self
            .cards
            .iter_mut()
            .find(|c| c.setting == setting && c.enabled && !c.undo)
        {
            c.selected = !c.selected;
            self.feedback = None;
        }
    }
    pub fn plan(&self, undo: bool, only: Option<Setting>) -> Option<Plan> {
        let entries: Vec<_> = self
            .cards
            .iter()
            .filter(|c| {
                c.enabled
                    && c.undo == undo
                    && (undo || c.selected)
                    && only.is_none_or(|s| c.setting == s)
            })
            .cloned()
            .collect();
        (!entries.is_empty()).then_some(Plan { entries, undo })
    }
    /// Ajustes recomendados que aún faltan, de todas las secciones.
    pub fn quick() -> Option<Plan> {
        Self::global_plan(&native::Windows, &QUICK, false)
    }
    /// Todos los ajustes que AdolfCleanner cambió y puede devolver.
    pub fn restorable() -> Option<Plan> {
        Self::global_plan(&native::Windows, &ALL.concat(), true)
    }
    fn global_plan(system: &impl System, settings: &[Setting], undo: bool) -> Option<Plan> {
        let entries: Vec<_> = settings
            .iter()
            .map(|&s| OptionState::inspect(system, s))
            .filter(|c| c.enabled && c.undo == undo)
            .map(|mut c| {
                c.selected = !undo;
                c
            })
            .collect();
        (!entries.is_empty()).then_some(Plan { entries, undo })
    }
    pub fn apply(&mut self, plan: Plan) -> Vec<String> {
        let Ok(_lease) = native::Lock::fps() else {
            self.feedback = Some((
                false,
                "Finaliza el perfil FPS antes de cambiar estas opciones.".into(),
            ));
            return vec![];
        };
        let Ok(_lock) = native::Lock::acquire() else {
            self.feedback = Some((false, Failure::Busy.message().into()));
            return vec![];
        };
        let results = plan.run(&mut native::Windows);
        self.refresh();
        let count = results.iter().filter(|(ok, _)| *ok).count();
        self.feedback = Some(
            if let Some((_, reason)) = results.iter().find(|(ok, _)| !*ok) {
                (false, format!("{count} de {} · {reason}", results.len()))
            } else {
                let msg = if plan.undo {
                    "Valores restaurados"
                } else {
                    "Cambios guardados"
                };
                (
                    true,
                    format!("{msg} · {count} de {} ajustes verificados", results.len()),
                )
            },
        );
        results.into_iter().map(|(_, message)| message).collect()
    }
}
