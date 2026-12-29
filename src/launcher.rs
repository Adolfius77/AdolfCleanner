//! Buscador local de destinos. Las entradas son una lista cerrada de acciones
//! de navegación y vistas previas. El texto de búsqueda nunca se ejecuta.
use crate::{
    i18n,
    monitor::Metric,
    optimize::Section,
    programs::{Action, Tab},
    state::{Command, Page, State},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    Page(Page),
    Options(Section),
    /// La prueba de conexión de Latencia.
    Connection,
    /// Apps de la Store, donde se quitan varias a la vez.
    Spare,
    Quick,
    Drives,
    Files,
    Graph(Metric),
    Review,
}
pub const VISIBLE: usize = 6;
const ROUTES: &[Destination] = &[
    Destination::Page(Page::Library),
    Destination::Page(Page::Fps),
    Destination::Page(Page::Graphics),
    Destination::Page(Page::Turbo),
    Destination::Page(Page::Lag),
    Destination::Connection,
    Destination::Page(Page::Meter),
    Destination::Quick,
    Destination::Drives,
    Destination::Page(Page::Programs),
    Destination::Spare,
    Destination::Options(Section::Advice),
    Destination::Page(Page::Processes),
    Destination::Files,
    Destination::Graph(Metric::Cpu),
    Destination::Graph(Metric::Ram),
    Destination::Graph(Metric::Gpu),
    Destination::Options(Section::Resources),
    Destination::Options(Section::Startup),
    Destination::Options(Section::Light),
    Destination::Options(Section::Effects),
    Destination::Page(Page::Settings),
    Destination::Page(Page::History),
    Destination::Review,
    Destination::Page(Page::Home),
];
impl Destination {
    pub fn label(self) -> &'static str {
        match self {
            Self::Page(page) => page.label(),
            Self::Connection => "Prueba tu conexión",
            Self::Spare => "Quitar apps de Windows",
            Self::Quick => "Optimizar todo",
            Self::Drives => "Discos",
            Self::Files => "Archivos temporales",
            Self::Graph(m) => m.label(),
            Self::Options(section) => match section {
                Section::Resources => "Rendimiento",
                Section::Advice => "Tu equipo",
                Section::Startup => "Inicio automático",
                Section::Light => "Windows ligero",
                Section::Effects => "Apariencia",
            },
            Self::Review => "Restaurar todo",
        }
    }
    pub fn section(self) -> &'static str {
        match self {
            Self::Page(page) if page.in_games() => "Juegos",
            Self::Page(_) => "Navegación",
            Self::Quick | Self::Review => "Vista previa",
            Self::Files | Self::Drives => "Limpieza",
            Self::Graph(_) => "Monitor",
            Self::Options(_) => "Optimizar PC",
            Self::Connection => "Latencia",
            Self::Spare => "Desinstalar",
        }
    }
    /// Otras palabras con las que se busca. Cada idioma tiene las suyas en su lista.
    fn terms(self) -> &'static str {
        match self {
            Self::Page(Page::Library) => "jugar biblioteca abrir iniciar steam epic riot ubisoft",
            Self::Page(Page::Fps) => "jugar gaming partida fps resolución pantalla prioridad",
            Self::Page(Page::Programs) => {
                "quitar borrar eliminar programas aplicaciones desinstalador geek restos"
            }
            Self::Page(Page::Graphics) => {
                "fps calidad detalle sombras texturas resolución unreal fortnite gta"
            }
            Self::Page(Page::Turbo) => {
                "fps plan tweaks avanzado seguro inseguro riesgo nvidia vbs uac hags reparar"
            }
            Self::Page(Page::Lag) => {
                "input lag retraso latencia respuesta mouse ratón hercios hz sondeo reflex vsync teclado"
            }
            Self::Page(Page::Meter) => {
                "medir contador fotogramas benchmark comparar antes después prueba"
            }
            Self::Connection => "ping internet wifi red router cable lag online jitter perdidos",
            Self::Spare => "bloatware debloat preinstaladas sobran varias programas",
            Self::Quick => "rápido acelerar mejorar boost un clic",
            Self::Drives => "unidad limpiar espacio carpetas grandes almacenamiento ssd",
            Self::Files => "limpiar basura eliminar caché espacio papelera temp",
            Self::Graph(Metric::Cpu) => "uso rendimiento procesador cpu",
            Self::Graph(Metric::Ram) => "uso rendimiento memoria ram",
            Self::Graph(Metric::Gpu) => "uso rendimiento gráfica gpu vídeo",
            Self::Options(Section::Advice) => {
                "diagnóstico hardware ram xmp controlador batería consejos"
            }
            Self::Options(Section::Resources) => "energía capturas grabación modo de juego plan",
            Self::Options(Section::Startup) => "arranque iniciar sesión abrir solo lento",
            Self::Options(Section::Light) => {
                "widgets tareas segundo plano privacidad publicidad anuncios"
            }
            Self::Options(Section::Effects) => "ratón mouse teclado animaciones visual",
            Self::Review => "deshacer recuperar revertir volver original",
            Self::Page(Page::Processes) => "segundo plano procesos programas prioridad cerrar",
            Self::Page(Page::History) => "historial registro cambios",
            Self::Page(Page::Settings) => {
                "preferencias configuración mascota adi idioma tema oscuro claro language actualizar versión nueva descarga"
            }
            _ => "inicio principal",
        }
    }
    fn matches(self, query: &str) -> bool {
        let source = fold(&format!(
            "{} {} {} {} {}",
            self.label(),
            i18n::tr(self.label()),
            i18n::tr(self.section()),
            self.terms(),
            i18n::tr(self.terms())
        ));
        query.split_whitespace().all(|word| source.contains(word))
    }
    pub fn open(self, s: &mut State) {
        match self {
            Self::Page(p) => s.handle(Command::Go(p)),
            Self::Options(section) => {
                s.handle(Command::Go(Page::Optimize));
                s.handle(Command::Section(section));
            }
            Self::Connection => {
                s.handle(Command::Go(Page::Lag));
                s.handle(Command::LagTab(crate::lag::Tab::Net));
            }
            Self::Spare => {
                s.handle(Command::Go(Page::Programs));
                s.handle(Command::Program(Action::Tab(Tab::Store)));
            }
            Self::Quick => s.handle(Command::QuickOptimize),
            Self::Review => s.handle(Command::RestoreAll),
            Self::Graph(metric) => s.handle(Command::Graph(metric)),
            Self::Drives | Self::Files => {
                s.disks = self == Self::Drives;
                s.handle(Command::Go(Page::Cleanup));
                if self == Self::Files && s.saved && !s.busy() {
                    s.handle(Command::Scan(false));
                }
            }
        }
    }
}
/// Minúsculas sin acentos, para que se encuentre lo mismo escrito con prisa. Los
/// alfabetos que no son el latino se quedan como están.
pub(crate) fn fold(s: &str) -> String {
    /// Cada letra y sus variantes en los idiomas que usan el alfabeto latino.
    const PLAIN: [(char, &str); 17] = [
        ('a', "áàâäãåąăāạảấầẩẫậắằẳẵặ"),
        ('c', "çćčĉ"),
        ('d', "ďđð"),
        ('e', "éèêëęěēėẹẻẽếềểễệ"),
        ('g', "ğģĝ"),
        ('i', "íìîïıįīịỉĩ"),
        ('k', "ķ"),
        ('l', "łľĺļ"),
        ('n', "ñńňņ"),
        ('o', "óòôöõøőōơọỏốồổỗộớờởỡợ"),
        ('r', "řŕ"),
        ('s', "śšşșŝß"),
        ('t', "ťţț"),
        ('u', "úùûüůűūųưụủũứừửữự"),
        ('w', "ŵ"),
        ('y', "ýÿỳỵỷỹ"),
        ('z', "źżž"),
    ];
    s.to_lowercase()
        .chars()
        // La «İ» turca en minúscula lleva el punto como un carácter aparte.
        .filter(|&c| c != '\u{307}')
        .map(|c| {
            let plain = PLAIN.iter().find(|(_, forms)| forms.contains(c));
            plain.map_or(c, |&(letter, _)| letter)
        })
        .collect()
}
pub struct Finder {
    pub text: String,
    pub results: Vec<Destination>,
    pub index: usize,
    pub top: usize,
}
impl Default for Finder {
    fn default() -> Self {
        Self {
            text: String::new(),
            results: ROUTES.to_vec(),
            index: 0,
            top: 0,
        }
    }
}
impl Finder {
    pub fn type_char(&mut self, c: char) {
        if c == '\u{8}' {
            self.text.pop();
        } else if c.is_control() || self.text.chars().count() >= 45 {
            return;
        } else {
            self.text.push(c);
        }
        let query = fold(&self.text);
        self.results = ROUTES
            .iter()
            .copied()
            .filter(|route| route.matches(&query))
            .collect();
        self.index = 0;
        self.top = 0;
    }
    pub fn step(&mut self, delta: i32) {
        if self.results.is_empty() {
            return;
        }
        self.index = (self.index as i32 + delta).rem_euclid(self.results.len() as i32) as usize;
        self.top = self
            .top
            .min(self.index)
            .max((self.index + 1).saturating_sub(VISIBLE));
    }
    pub fn selected(&self) -> Option<Destination> {
        self.results.get(self.index).copied()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn localized_routes_and_shortcuts() {
        let mut q = Finder::default();
        for c in "inicio auto".chars() {
            q.type_char(c);
        }
        assert_eq!(q.selected(), Some(Destination::Options(Section::Startup)));
        q.type_char('x');
        assert!(q.selected().is_none());
        q.type_char('\u{8}');
        assert_eq!(q.results.len(), 1);
        let mut q = Finder::default();
        "version nueva".chars().for_each(|c| q.type_char(c));
        assert_eq!(q.selected(), Some(Destination::Page(Page::Settings)));
        assert_eq!(fold("RATÓN ÜBER"), "raton uber");
        assert_eq!(fold("İnput Gecikmesi Łącze"), "input gecikmesi lacze");
        assert_eq!(fold("Очистка"), "очистка");
    }
    /// Los jugadores la llaman «input lag» en cualquier idioma.
    #[test]
    fn latency_is_found_by_its_usual_name() {
        for lang in i18n::choices() {
            i18n::set(lang);
            let mut q = Finder::default();
            "input lag".chars().for_each(|c| q.type_char(c));
            assert_eq!(q.selected(), Some(Destination::Page(Page::Lag)), "{lang:?}");
        }
        i18n::set(i18n::Lang::Es);
    }
    #[test]
    fn keyboard_wraps_and_keeps_selection_visible() {
        let mut q = Finder::default();
        q.step(-1);
        assert_eq!(q.top + VISIBLE, q.results.len());
        q.step(1);
        assert_eq!((q.index, q.top), (0, 0));
        q.type_char('f');
        q.type_char('p');
        q.type_char('s');
        assert_eq!(q.selected(), Some(Destination::Page(Page::Fps)));
    }
}
