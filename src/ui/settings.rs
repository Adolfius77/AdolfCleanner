//! Página de Ajustes: preferencias, versión de la app y privacidad.
use super::*;
use crate::{i18n::decimal, optimize::Shortcut, preferences::INTERVALS};

/// Versión de esta app.
const OWN: &str = env!("CARGO_PKG_VERSION");
const PROMISES: [&str; 3] = [
    "Los análisis son locales. AdolfCleanner no envía tus archivos ni tus métricas a internet.",
    "La prioridad de las aplicaciones se restaura al cerrar AdolfCleanner normalmente.",
    "El resguardo mueve archivos dentro del mismo disco. Solo el borrado libera espacio.",
];
/// Alto de la tarjeta de privacidad.
const PRIVACY: f32 = 64. + PROMISES.len() as f32 * 32.;
/// Alto de una fila cuando sobra sitio.
const ROW: f32 = 61.;

/// Lo que se toca a la derecha de cada fila.
#[derive(Clone, Copy)]
enum Control {
    Intervals,
    Languages,
    Switch(bool, Command),
    Release,
}
use Control::*;

impl View<'_> {
    pub(super) fn settings(&mut self) {
        let c = self.c;
        let s = self.state;
        let version = self.version();
        let rows = [
            (
                "Lecturas en tiempo real",
                "Cada cuánto se leen la CPU, la memoria, la GPU y el disco.",
                Intervals,
            ),
            (
                "Pausar al minimizar",
                "Suspende las lecturas para reducir el consumo de AdolfCleanner.",
                Switch(s.prefs.pause, Command::Pause),
            ),
            ("Idioma", "Elige un idioma o añade el tuyo.", Languages),
            (
                "Iniciar con Windows",
                "Se abre en la bandeja al iniciar sesión, sin mostrar la ventana.",
                Switch(s.autostart, Command::ToggleAutostart),
            ),
            (
                "Perfil FPS automático",
                "Prioriza el juego al abrirlo y lo restaura al cerrarlo. Sigue en la bandeja.",
                Switch(s.auto_fps, Command::ToggleAutoFps),
            ),
            (
                "Mascota",
                "Adi te acompaña en Resumen y avisa si algo necesita atención.",
                Switch(s.prefs.mascot, Command::ToggleMascot),
            ),
            (
                "Avisar de versiones nuevas",
                "Una vez al día mira en GitHub cuál es la última. No envía nada de tu equipo.",
                Switch(s.prefs.updates, Command::ToggleUpdates),
            ),
            (&version.0, &version.1, Release),
        ];
        // En una ventana baja las filas se juntan un poco para que quepa todo.
        let row = ((c.h - TOP - PRIVACY - 40.) / rows.len() as f32).min(ROW);
        let list = rect(X, TOP, self.w, row * rows.len() as f32);
        c.panel(list);
        for (i, (title, detail, control)) in rows.into_iter().enumerate() {
            let r = rect(X, TOP + i as f32 * row, self.w, row);
            if i > 0 {
                c.line(r.x + 24., r.y, r.x + r.w - 24., r.y, c.colors.line, 1.);
            }
            self.setting(r, title, detail, control);
        }
        self.privacy(rect(X, list.y + list.h + 16., self.w, PRIVACY));
    }

    /// Título y explicación de la fila de la versión.
    fn version(&self) -> (String, String) {
        if let Some(version) = self.state.news() {
            return (
                format!("Hay una versión nueva: {version}"),
                format!("Tienes la {OWN}. Baja la nueva, cierra la app y sustituye el archivo."),
            );
        }
        let detail = if self.state.release.up_to_date() {
            "Tienes la última versión."
        } else {
            "Compara este número con el de la página de descarga."
        };
        (format!("Versión {OWN}"), detail.into())
    }

    fn setting(&mut self, r: Rect, title: &str, detail: &str, control: Control) {
        let c = self.c;
        let colors = c.colors;
        let middle = r.y + r.h / 2.;
        let tall = (r.h - 12.).min(40.);
        let place = rect(r.x + r.w - 234., middle - tall / 2., 210., tall);
        match control {
            Intervals => self.intervals(place),
            Languages => self.language_button(place),
            Switch(on, cmd) => self.setting_switch(r, on, cmd),
            Release => self.release_button(place),
        }
        // Los botones ocupan más que los interruptores.
        let taken = if matches!(control, Switch(..)) {
            198.
        } else {
            283.
        };
        // Los dos textos se acercan si la fila es baja.
        let apart = (r.h * 0.4).min(23.) / 2.;
        let line = |y: f32, h: f32| rect(r.x + 24., middle + 1. + y - h / 2., r.w - taken, h);
        c.text(line(-apart, 28.), title, 16, colors.text, Bold, Left);
        c.text(line(apart, 24.), detail, 13, colors.sub, Normal, Left);
    }

    fn intervals(&mut self, r: Rect) {
        for (i, t) in INTERVALS.into_iter().enumerate() {
            let style = if self.state.prefs.interval == t {
                Primary
            } else {
                Secondary
            };
            self.button(
                rect(r.x + i as f32 * 73., r.y, 64., r.h),
                &format!("{} s", decimal(t as f64 / 1000., usize::from(t % 1000 > 0))),
                style,
                Command::Interval(t),
            );
        }
    }

    /// Interruptor que se puede pulsar en toda la fila.
    fn setting_switch(&mut self, r: Rect, on: bool, cmd: Command) {
        let c = self.c;
        let colors = c.colors;
        let hit = rect(r.x + 7., r.y + 3.5, r.w - 14., r.h - 7.);
        let hot = self.target(hit, cmd);
        c.tint(hit, 10., colors.text, 0.035 * self.glow(hit, hot));
        let end = r.x + r.w;
        let middle = r.y + r.h / 2.;
        let (word, ink) = if on {
            ("Activado", colors.accent)
        } else {
            ("Desactivado", colors.muted)
        };
        let label = rect(end - 172., middle - 20., 94., 40.);
        c.text(label, word, 13, ink, Bold, Right);
        self.switch(end - 24., middle, on, hot);
    }

    /// Lleva a la página de descarga. Destaca solo si hay algo que descargar.
    fn release_button(&mut self, r: Rect) {
        let open = Command::Open(Shortcut::Release);
        if self.state.news().is_some() {
            self.action(r, "Descargar", OUTSIDE, open);
        } else {
            self.outside(r, "Buscar versión nueva", Some(open));
        }
    }

    fn privacy(&mut self, r: Rect) {
        let c = self.c;
        let colors = c.colors;
        c.panel(r);
        c.icon(r.x + 34., r.y + 32., SHIELD, 20, colors.accent);
        c.text(
            rect(r.x + 56., r.y + 10., r.w - 260., 42.),
            "Privacidad y seguridad",
            18,
            colors.text,
            Bold,
            Left,
        );
        // Deshace en un paso todo lo que AdolfCleanner cambió en el equipo.
        self.button(
            rect(r.x + r.w - 174., r.y + 12., 150., 38.),
            "Restaurar todo",
            Secondary,
            Command::RestoreAll,
        );
        for (i, line) in PROMISES.iter().enumerate() {
            let y = r.y + 58. + i as f32 * 32.;
            c.dot(r.x + 32., y + 15., 2.6, colors.accent);
            c.text(
                rect(r.x + 51., y, r.w - 74., 30.),
                line,
                14,
                colors.sub,
                Normal,
                Left,
            );
        }
    }
}
