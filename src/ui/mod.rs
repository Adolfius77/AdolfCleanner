mod art;
mod disk;
mod fps;
mod graphics;
mod lag;
mod language;
mod mascot;
mod meter;
pub mod motion;
mod net;
mod optimize;
mod overview;
mod pages;
pub mod paint;
pub(crate) mod palette;
mod play;
mod programs;
mod settings;
mod spare;
mod sweep;
mod tools;
mod turbo;

use crate::{
    cleanup::Action,
    monitor::size,
    process::Mode,
    state::{Command, Dialog, Page, State},
};
use motion::{QUICK, SOFT, mix};
use paint::{Align::*, Face::*, *};
use palette::*;

const NAV: f32 = 206.;
const X: f32 = NAV + 30.;
const TOP: f32 = 87.;
const HOME: &str = "\u{e80f}";
const GAME: &str = "\u{e7fc}";
const BOOST: &str = "\u{e945}";
const PULSE: &str = "\u{e9d9}";
const CLEAN: &str = "\u{e75c}";
const UNINSTALL: &str = "\u{e74d}";
const CLOCK: &str = "\u{e81c}";
const SETTINGS: &str = "\u{e713}";
const ARROW: &str = "\u{e72a}";
const RIGHT: &str = "\u{e76c}";
const LEFT: &str = "\u{e76b}";
const PC: &str = "\u{e7f8}";
const REFRESH: &str = "\u{e72c}";
const INFO: &str = "\u{e946}";
const DISK: &str = "\u{eda2}";
const CHECK: &str = "\u{e73e}";
const FILE: &str = "\u{e8a5}";
const SEARCH: &str = "\u{e721}";
const SHIELD: &str = "\u{ea18}";
const ROCKET: &str = "\u{ec4a}";
const GAUGE: &str = "\u{e916}";
const WARNING: &str = "\u{e7ba}";
const MOUSE: &str = "\u{e962}";
const GLOBE: &str = "\u{e774}";
const ROUTER: &str = "\u{e968}";
const OUTSIDE: &str = "\u{e8a7}";
const DOWNLOAD: &str = "\u{e896}";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Primary,
    /// Acción que se repite en cada fila de una lista: en reposo no compite con
    /// la principal y se enciende al pasar el ratón.
    Soft,
    Secondary,
    Danger,
    Ghost,
}
use Style::*;

/// Pestaña con un contador de lo que hay pendiente dentro.
struct CountTab {
    label: &'static str,
    count: usize,
    tone: u32,
    active: bool,
    command: Command,
}

#[derive(Clone, Copy)]
pub struct Target(pub Rect, pub Command);
struct View<'a> {
    c: &'a Canvas,
    state: &'a State,
    pointer: (f32, f32),
    focus: Option<usize>,
    modal: bool,
    targets: Vec<Target>,
    w: f32,
}
pub fn draw(
    c: &Canvas,
    state: &mut State,
    pointer: (f32, f32),
    focus: Option<usize>,
) -> Vec<Target> {
    let colors = c.colors;
    let (from, height) = match state.page {
        Page::Cleanup if state.disks => (disk::first_row(state), disk::row_height(state)),
        Page::Cleanup => (211., 54.),
        Page::Optimize if state.optimizer.section == crate::optimize::Section::Advice => {
            (176., 66.)
        }
        Page::Optimize => (241., 56.),
        Page::Fps if state.fps.picker => (177., 56.),
        Page::Fps => (328., 44.),
        Page::Processes => (232., 60.),
        Page::Graphics => (graphics::FIRST, graphics::ROW),
        Page::Programs => (programs::FIRST, programs::ROW),
        Page::Library => (play::FIRST, play::ROW),
        Page::History => (147., 55.),
        Page::Turbo => (turbo::first_row(state), turbo::row_height(state)),
        Page::Lag => (lag::first_row(), lag::row_height(state, c.h)),
        Page::Meter => (meter::FIRST, meter::ROW),
        _ => (0., 1.),
    };
    let reserved = match state.page {
        Page::Cleanup if state.disks => 66.,
        Page::Cleanup => 150.,
        Page::Graphics => 91.,
        Page::Turbo => turbo::reserved(state, c.h),
        Page::Lag => lag::reserved(state, c.h),
        Page::Meter => meter::RESERVED,
        Page::Programs => 93.,
        Page::Optimize if state.optimizer.section == crate::optimize::Section::Advice => 74.,
        Page::Optimize => 95.,
        Page::Fps if state.fps.picker => 135.,
        Page::Fps => 158.,
        _ => 82.,
    };
    state.rows = ((c.h - from - reserved) / height).floor().max(1.) as usize;
    state.clamp();
    let mut v = View {
        c,
        state,
        pointer,
        focus,
        modal: state.dialog.is_some(),
        targets: vec![],
        w: c.w - X - 30.,
    };
    v.shell();
    // Cada página entra con un fundido y un leve desplazamiento hacia arriba.
    let sub = (
        state.optimizer.section,
        state.disks,
        state.disk.view,
        state.fps.picker,
        state.turbo.tab,
        state.lag.tab,
    );
    let enter = c.motion.appear(("page", state.page, sub), SOFT);
    c.layer(enter, (1. - enter) * 14., || match state.page {
        Page::Home => v.overview(),
        Page::Optimize => v.optimize(),
        Page::Turbo => v.turbo(),
        Page::Lag => v.lag(),
        Page::Meter => v.meter(),
        Page::Fps => v.fps(),
        Page::Processes => v.processes(),
        Page::Programs => v.programs(),
        Page::Library => v.library(),
        Page::Graphics => v.graphics(),
        Page::Cleanup if state.disks => v.disks(),
        Page::Cleanup => v.clean(),
        Page::History => v.history(),
        Page::Settings => v.settings(),
    });
    if let Some(d) = &state.dialog {
        v.modal = false;
        let shown = c.motion.appear(("dialog", std::mem::discriminant(d)), SOFT);
        c.layer(shown, 0., || v.dialog(d));
    }
    if let Some(Target(r, _)) = v.focus.and_then(|i| v.targets.get(i)) {
        c.stroke(r.inset(-3.), 9., colors.accent, 1.5);
    }
    v.targets
}

/// Destello de cuatro puntas con lados curvos, centrado en (`cx`, `cy`).
fn sparkle(cx: f32, cy: f32, r: f32) -> Vec<(f32, f32)> {
    let tips = [(0., -1.), (1., 0.), (0., 1.), (-1., 0.)];
    let mut points = Vec::with_capacity(4 * 8);
    for i in 0..4 {
        let (ax, ay) = tips[i];
        let (bx, by) = tips[(i + 1) % 4];
        // Curva cuadrática con el control cerca del centro: lados cóncavos.
        let (qx, qy) = ((ax + bx) * 0.14, (ay + by) * 0.14);
        for j in 0..8 {
            let t = j as f32 / 8.;
            let u = 1. - t;
            let px = u * u * ax + 2. * u * t * qx + t * t * bx;
            let py = u * u * ay + 2. * u * t * qy + t * t * by;
            points.push((cx + px * r, cy + py * r));
        }
    }
    points
}

impl View<'_> {
    /// Color que cambia con suavidad. `slot` distingue fondo, texto e icono
    /// de un mismo control.
    fn tone(&self, r: Rect, slot: u8, target: u32) -> u32 {
        let k = (
            self.c.colors.dark,
            self.state.page,
            r.x.to_bits(),
            r.y.to_bits(),
            r.w.to_bits(),
            slot,
        );
        self.c.motion.color(k, target, QUICK)
    }
    /// Intensidad del resaltado al pasar el ratón, de 0 a 1.
    fn glow(&self, r: Rect, hot: bool) -> f32 {
        let k = ("glow", r.x.to_bits(), r.y.to_bits(), r.w.to_bits());
        self.c.motion.ease(k, if hot { 1. } else { 0. }, QUICK)
    }
    fn target(&mut self, r: Rect, cmd: Command) -> bool {
        if self.modal {
            return false;
        }
        self.targets.push(Target(r, cmd));
        r.contains(self.pointer)
    }
    fn button(&mut self, r: Rect, s: &str, style: Style, cmd: Command) {
        let colors = self.c.colors;
        let hot = self.target(r, cmd);
        let lift = self.glow(r, hot);
        let ink = match style {
            Primary | Danger => {
                let hues = if style == Primary { BRAND } else { DANGER };
                self.c.vivid(r, 10., hues, lift);
                WHITE
            }
            Soft => {
                self.c.fill(r, 10., colors.active);
                self.c.edge(r.inset(0.5), 9.5, colors.accent, (0.42, 0.2));
                if lift > 0.01 {
                    self.c.layer(lift, 0., || self.c.vivid(r, 10., BRAND, lift));
                }
                mix(colors.accent, WHITE, lift)
            }
            Secondary => {
                self.c
                    .fill(r, 10., mix(colors.dim, colors.track, lift * 0.7));
                self.c.rim(r, 10.);
                colors.text
            }
            Ghost => {
                self.c.tint(r, 10., colors.dim, lift);
                colors.sub
            }
        };
        self.c.text(r.label(), s, 14, ink, Bold, Center);
    }
    /// Botón que abre algo fuera de la app. Sin `cmd` se dibuja, pero no se pulsa.
    fn outside(&mut self, r: Rect, text: &str, cmd: Option<Command>) {
        let c = self.c;
        let colors = c.colors;
        let hot = cmd.is_some_and(|cmd| self.target(r, cmd));
        let rest = mix(colors.card, colors.dim, 0.4);
        let fill = self.tone(r, 0, if hot { colors.dim } else { rest });
        let ink = self.tone(r, 1, if hot { colors.accent } else { colors.text });
        let mark = self.tone(r, 2, if hot { colors.accent } else { colors.muted });
        c.fill(r, 10., fill);
        c.stroke(r, 10., colors.line, 1.);
        c.text(
            rect(r.x + 14., r.y, r.w - 42., r.h),
            text,
            14,
            ink,
            Bold,
            Left,
        );
        c.icon(r.x + r.w - 20., r.y + r.h / 2. + 1., OUTSIDE, 13, mark);
    }
    fn action(&mut self, r: Rect, text: &str, icon: &str, cmd: Command) {
        let hot = self.target(r, cmd);
        let lift = self.glow(r, hot);
        self.c.primary(r, 11., lift);
        self.label_arrow(r, text, icon, lift, WHITE);
    }
    /// Texto centrado con su icono a la derecha, que se adelanta un poco al
    /// pasar el ratón. El hueco del texto acaba antes del icono: en ningún
    /// idioma llega a tocarlo.
    fn label_arrow(&self, r: Rect, text: &str, icon: &str, lift: f32, ink: u32) {
        self.c.text(
            rect(r.x + 10., r.y, r.w - 48., r.h),
            text,
            15,
            ink,
            Bold,
            Center,
        );
        let x = r.x + r.w - 24. + lift * 3.;
        self.c.icon(x, r.y + r.h / 2., icon, 14, ink);
    }
    /// Botón blanco para la acción principal de una portada.
    fn cover_button(&mut self, r: Rect, text: &str, cmd: Command) {
        let hot = self.target(r, cmd);
        let lift = self.glow(r, hot);
        self.c.halo(
            rect(r.x - 20., r.y - 14., r.w + 40., r.h + 34.),
            20.,
            (r.x + r.w / 2., r.y + r.h * 0.7),
            (r.w * 0.62, r.h),
            (0x9fc4ff, 0.35 + 0.3 * lift),
        );
        self.c.fill(r, 12., mix(WHITE, 0xe3eaff, lift));
        self.label_arrow(r, text, ARROW, lift, art::DEEP);
    }
    /// Superficie translúcida para los controles de una portada.
    fn glass(&mut self, r: Rect, cmd: Command) -> f32 {
        let hot = self.target(r, cmd);
        let lift = self.glow(r, hot);
        self.c.tint(r, 12., WHITE, 0.12 + 0.09 * lift);
        self.c.edge(r.inset(0.5), 11.5, WHITE, (0.42, 0.14));
        lift
    }
    fn icon_button(&mut self, r: Rect, glyph: &str, cmd: Command) {
        let colors = self.c.colors;
        let hot = self.target(r, cmd);
        let lift = self.glow(r, hot);
        self.c.fill(r, 10., mix(colors.card, colors.dim, lift));
        self.c.rim(r, 10.);
        self.c.icon(
            r.x + r.w / 2.,
            r.y + r.h / 2.,
            glyph,
            15,
            mix(colors.sub, colors.accent, lift),
        );
    }
    fn tab(&mut self, r: Rect, title: &str, selected: bool, enabled: bool, cmd: Command) {
        let colors = self.c.colors;
        let hot = enabled && !selected && self.target(r, cmd);
        let lift = self.glow(r, hot);
        if selected {
            let raised = if colors.dark { colors.dim } else { colors.card };
            self.c
                .tint(rect(r.x, r.y + 1.5, r.w, r.h), 9., colors.shadow, 0.1);
            self.c.fill(r, 9., raised);
            self.c.rim(r, 9.);
        } else {
            self.c.tint(r, 9., colors.dim, lift * 0.8);
        }
        let ink = if selected {
            colors.accent
        } else {
            mix(colors.sub, colors.text, lift)
        };
        self.c.text(r, title, 14, ink, Bold, Center);
    }
    /// Fila de pestañas de una página, cada una a la medida de su texto.
    fn count_tabs(&mut self, tabs: &[CountTab]) {
        let c = self.c;
        let colors = c.colors;
        let badge = |count: usize| if count > 0 { 24. } else { 0. };
        let widths: Vec<f32> = tabs
            .iter()
            .map(|tab| c.measure(&crate::i18n::tr(tab.label), 14, Bold))
            .collect();
        let natural: f32 = widths
            .iter()
            .zip(tabs)
            .map(|(text, tab)| text + badge(tab.count))
            .sum();
        let count = tabs.len() as f32;
        let pad = ((self.w - 8. - natural) / count).clamp(12., 34.);
        let strip = rect(X, TOP, natural + pad * count + 8., 40.);
        self.tab_strip(strip);
        let mut x = strip.x + 4.;
        for (tab, text) in tabs.iter().zip(widths) {
            let r = rect(x, TOP + 4., text + badge(tab.count) + pad, 32.);
            self.tab(r, "", tab.active, true, tab.command);
            let ink = if tab.active { tab.tone } else { colors.sub };
            let left = rect(r.x + pad / 2., r.y, text + 2., r.h);
            c.text(left, tab.label, 14, ink, Bold, Left);
            if tab.count > 0 {
                let pill = rect(left.x + text + 7., r.y + 7., 18., 18.);
                c.tint(pill, 9., tab.tone, if tab.active { 0.2 } else { 0.13 });
                c.plain(pill, &tab.count.to_string(), 11, tab.tone, Bold, Center);
            }
            x += r.w;
        }
    }
    fn tab_strip(&self, r: Rect) {
        let colors = self.c.colors;
        self.c.fill(r, 13., colors.inset);
        self.c.stroke(r.inset(0.5), 12.5, colors.line, 1.);
    }
    fn logo(&self) {
        let colors = self.c.colors;
        let c = self.c;
        let badge = rect(16., 21., 40., 40.);
        if !c.brand(badge) {
            c.fill(badge, 11., colors.accent);
            c.plain(badge, "AC", 18, colors.on_accent, Heavy, Center);
        }
        let lead = "Adolf";
        let x = 65.;
        c.plain(
            rect(x, 17., NAV - x - 8., 47.),
            lead,
            18,
            colors.text,
            Heavy,
            Left,
        );
        let gap = c.measure(lead, 18, Heavy);
        c.plain(
            rect(x + gap, 17., NAV - x - gap - 8., 47.),
            "Cleanner",
            18,
            colors.accent,
            Heavy,
            Left,
        );
    }
    /// Interruptor común para ajustes, perfil de juego y tema.
    fn switch(&self, right: f32, cy: f32, on: bool, hot: bool) {
        let c = self.c;
        let p = c.colors;
        let t = c.motion.ease(
            ("toggle", self.state.page, right.to_bits(), cy.to_bits()),
            u8::from(on) as f32,
            QUICK,
        );
        let track = rect(right - 40., cy - 11.5, 40., 23.);
        c.fill(
            track,
            11.5,
            mix(p.switch_off, p.control, f32::from(hot) * 0.5),
        );
        if t > 0. {
            let (from, to) = ((track.x, cy), (right, cy));
            c.gradient(track, 11.5, from, to, &[(0., BRAND.0, t), (1., BRAND.1, t)]);
        }
        let x = right - 28.5 + t * 17.;
        c.halo(track, 11.5, (x, cy + 1.5), (13., 13.), (p.shadow, 0.35));
        c.dot(x, cy, 8.5, WHITE);
    }
    fn theme_button(&mut self) {
        let c = self.c;
        let p = c.colors;
        let y = c.h - 149.;
        let r = rect(15., y, NAV - 30., 45.);
        let hot = self.target(r, Command::ToggleDark);
        c.tint(r, 10., p.dim, self.glow(r, hot));
        let mid = y + 22.5;
        c.icon(35., mid, "\u{e708}", 18, p.accent);
        c.text(
            rect(51., y, 88., 45.),
            "Modo oscuro",
            13,
            p.text,
            Bold,
            Left,
        );
        self.switch(NAV - 23., mid, p.dark, hot);
    }
    /// Luces suaves detrás de todo el contenido.
    fn backdrop(&self) {
        let c = self.c;
        let p = c.colors;
        let all = rect(-c.offset, 0., c.w + 2. * c.offset, c.h);
        for (at, size, light) in [
            (
                (c.w * 0.82, -30.),
                (c.w * 0.52, c.h * 0.62),
                (0x5b3df5, 0.24),
            ),
            (
                (c.w * 0.42, -60.),
                (c.w * 0.38, c.h * 0.5),
                (0x2b6cff, 0.20),
            ),
            ((c.w * 0.98, c.h), (c.w * 0.4, c.h * 0.5), (0x1c8dff, 0.12)),
        ] {
            c.halo(all, 0., at, size, (light.0, light.1 * p.aurora));
        }
    }
    fn sidebar(&mut self) {
        let c = self.c;
        let colors = c.colors;
        let s = self.state;
        let bar = rect(-c.offset, 0., NAV + c.offset, c.h);
        c.gradient(
            bar,
            0.,
            (0., 0.),
            (0., c.h),
            &[
                (0., colors.sidebar_top, 0.9),
                (1., colors.sidebar_bottom, 0.96),
            ],
        );
        c.halo(
            bar,
            0.,
            (36., 34.),
            (170., 120.),
            (0x3f6bff, 0.2 * colors.aurora),
        );
        c.gradient(
            rect(NAV - 1., 0., 1., c.h),
            0.,
            (0., 0.),
            (0., c.h),
            &[
                (0., colors.line, 0.2),
                (0.35, colors.line, 1.),
                (1., colors.line, 0.5),
            ],
        );
        self.logo();
        // «Juegos» reúne sus cinco páginas. Con un perfil en marcha lleva
        // directamente a su sesión.
        let games = if s.fps.active.is_some() {
            Page::Fps
        } else {
            Page::Library
        };
        let items = [
            (Page::Home, HOME, 81.),
            (Page::Optimize, BOOST, 127.),
            (Page::Turbo, ROCKET, 173.),
            (Page::Lag, MOUSE, 219.),
            (games, GAME, 265.),
            (Page::Cleanup, CLEAN, 311.),
            (Page::Programs, UNINSTALL, 357.),
            (Page::History, CLOCK, c.h - 248.),
            (Page::Settings, SETTINGS, c.h - 201.),
        ];
        let same = |a: Page, b: Page| a == b || (a.in_games() && b.in_games());
        c.line(25., c.h - 260., NAV - 25., c.h - 260., colors.line, 1.);
        // La marca de la sección activa se desliza hasta su nueva posición.
        if let Some(&(_, _, y)) = items.iter().find(|i| same(i.0, s.page)) {
            let y = c.motion.ease("nav", y, SOFT);
            let r = rect(14., y, NAV - 28., 42.);
            let glow = if colors.dark { 0.34 } else { 0.17 };
            c.gradient(
                r,
                12.,
                (r.x, y),
                (r.x + r.w, y),
                &[(0., BRAND.0, glow), (1., BRAND.1, glow * 0.45)],
            );
            c.edge(r.inset(0.5), 11.5, BRAND.0, (0.5, 0.22));
            c.gradient(
                rect(r.x, y + 11., 3.5, 20.),
                1.75,
                (0., y + 11.),
                (0., y + 31.),
                &[(0., 0x4d93ff, 1.), (1., 0x9a5cff, 1.)],
            );
        }
        for (page, glyph, y) in items {
            let r = rect(14., y, NAV - 28., 42.);
            let hot = self.target(r, Command::Go(page));
            let active = same(page, s.page);
            let lift = self.glow(r, hot && !active);
            c.tint(r, 12., colors.dim, lift * 0.75);
            let (icon, ink) = if active {
                (colors.accent, colors.text)
            } else {
                (
                    mix(colors.muted, colors.accent, lift),
                    mix(colors.sub, colors.text, lift),
                )
            };
            c.icon(41., y + 21., glyph, 18, icon);
            c.text(
                rect(64., y, 119., 42.),
                if page.in_games() {
                    "Juegos"
                } else {
                    page.label()
                },
                15,
                ink,
                if active { Bold } else { Normal },
                Left,
            );
            let busy = match page {
                Page::Cleanup => s.busy() || s.disk.busy(),
                Page::Programs => s.programs.busy(),
                Page::Turbo => s.turbo.busy() && s.page == Page::Turbo,
                Page::Lag => s.page == Page::Lag && (s.lag.busy() || s.lag_busy()),
                _ => {
                    page.in_games()
                        && (s.game().is_some()
                            || s.waiting.is_some()
                            || s.library.busy()
                            || s.meter.active())
                }
            };
            if busy {
                c.dot(176., y + 21., 3.5, colors.accent);
            }
        }
    }
    /// Tarjeta al pie de la barra lateral: lleva al diagnóstico del equipo o, si
    /// hay una versión nueva, a Ajustes, donde se descarga.
    fn corner(&mut self) {
        let c = self.c;
        let colors = c.colors;
        let news = self.state.news();
        let cmd = if news.is_some() {
            Command::Go(Page::Settings)
        } else {
            Command::Route(crate::launcher::Destination::Options(
                crate::optimize::Section::Advice,
            ))
        };
        let r = rect(14., c.h - 81., NAV - 28., 64.);
        let hot = self.target(r, cmd);
        let lift = self.glow(r, hot);
        let (mark, ink, soft, arrow) = if news.is_some() {
            c.vivid(r, 13., BRAND, lift);
            (WHITE, WHITE, art::MIST, WHITE)
        } else {
            c.fill(r, 13., mix(colors.card, colors.dim, lift * 0.8));
            c.rim(r, 13.);
            let arrow = mix(colors.muted, colors.accent, lift);
            (colors.accent, colors.text, colors.muted, arrow)
        };
        let (icon, title) = if news.is_some() {
            (DOWNLOAD, "Versión nueva")
        } else {
            (PC, "Este equipo")
        };
        let middle = r.y + r.h / 2.;
        c.tint(rect(25., middle - 18., 36., 36.), 11., mark, 0.12);
        c.icon(43., middle, icon, 18, mark);
        c.icon(NAV - 32. + lift * 2., middle, RIGHT, 11, arrow);
        c.text(rect(71., r.y + 11., 95., 23.), title, 14, ink, Bold, Left);
        let below = rect(71., r.y + 33., 95., 21.);
        match news {
            Some(version) => c.plain(below, &version.to_string(), 12, soft, Normal, Left),
            None => c.text(below, "Diagnóstico", 12, soft, Normal, Left),
        }
    }
    fn shell(&mut self) {
        let colors = self.c.colors;
        let c = self.c;
        let s = self.state;
        self.backdrop();
        self.sidebar();
        self.theme_button();
        self.corner();
        c.text(
            rect(X, 15., 244., 54.),
            if s.page.in_games() {
                "Juegos"
            } else {
                s.page.label()
            },
            29,
            colors.text,
            Heavy,
            Left,
        );
        let end = X + self.w;
        let refresh = match s.page {
            Page::Optimize => !s.tuning(),
            Page::Programs => !s.programs.busy(),
            Page::Graphics => !s.library.busy(),
            Page::Fps => s.fps.active.is_none(),
            Page::Turbo => !s.turbo.busy() && !s.boost.busy(),
            Page::Lag => !s.lag.busy() && !s.lag_busy() && !s.turbo.busy(),
            Page::Meter => !s.meter.active(),
            Page::Library | Page::Processes => true,
            _ => false,
        };
        if s.page.in_games() {
            return self.games_header(end, refresh);
        }
        if s.notice.is_none() {
            let reserve = match s.page {
                Page::Home | Page::Processes => 163.,
                _ if refresh => 146.,
                Page::Cleanup => {
                    c.measure(&crate::i18n::tr("Nada se borra sin confirmar"), 14, Normal) + 45.
                }
                _ => 0.,
            };
            self.search_button(end - reserve);
        }
        if let Some((msg, _)) = &s.notice {
            let mut right = end;
            if refresh || matches!(s.page, Page::Home | Page::Processes) {
                self.icon_button(rect(end - 37., 23., 37., 37.), REFRESH, Command::Refresh);
                right -= 48.;
            }
            self.icon_button(rect(right - 37., 23., 37., 37.), SEARCH, Command::Find);
            let left = X
                + c.measure(&crate::i18n::tr(s.page.label()), 29, Heavy)
                    .min(244.)
                + 22.;
            self.toast(msg, left, right - 49.);
        } else if refresh {
            let button = rect(end - 132., 23., 132., 37.);
            let hot = self.target(button, Command::Refresh);
            let lift = self.glow(button, hot);
            c.fill(button, 10., mix(colors.card, colors.dim, lift));
            c.rim(button, 10.);
            c.icon(
                button.x + 22.,
                41.5,
                REFRESH,
                15,
                mix(colors.sub, colors.accent, lift),
            );
            c.text(
                rect(button.x + 42., 23., 87., 37.),
                "Actualizar",
                14,
                colors.sub,
                Bold,
                Left,
            );
        } else if matches!(s.page, Page::Home | Page::Processes) {
            // Un latido por cada lectura nueva de los recursos.
            let beat = c.motion.pulse(("live", s.monitor.samples), 8.);
            c.tint(
                rect(
                    end - 139. - beat * 5.,
                    34. - beat * 5.,
                    16. + beat * 10.,
                    16. + beat * 10.,
                ),
                8. + beat * 5.,
                colors.accent,
                0.22 * (1. - beat),
            );
            c.tint(rect(end - 139., 34., 16., 16.), 8., colors.accent, 0.1);
            c.dot(end - 131., 42., 3.5, colors.accent);
            c.text(
                rect(end - 117., 24., 62., 36.),
                "En vivo",
                14,
                colors.sub,
                Normal,
                Left,
            );
            self.icon_button(rect(end - 37., 23., 37., 37.), REFRESH, Command::Refresh);
        } else if s.page == Page::Cleanup {
            let note = "Nada se borra sin confirmar";
            let note_w = c.measure(&crate::i18n::tr(note), 14, Normal) + 4.;
            c.icon(end - note_w - 13., 42., SHIELD, 16, colors.accent);
            c.text(
                rect(end - note_w, 22., note_w, 40.),
                note,
                14,
                colors.sub,
                Normal,
                Right,
            );
        }
    }
    fn pagination(&mut self, y: f32) {
        let colors = self.c.colors;
        let s = self.state;
        let end = X + self.w;
        if s.total() == 0 {
            return;
        }
        self.c.text(
            rect(X + 20., y, 260., 34.),
            &format!(
                "{} – {} de {}",
                s.offset + 1,
                (s.offset + s.rows).min(s.total()),
                s.total()
            ),
            13,
            colors.sub,
            Normal,
            Left,
        );
        if s.offset > 0 {
            self.icon_button(
                rect(end - 99., y, 34., 34.),
                LEFT,
                Command::Step(-(s.rows as i32)),
            );
        }
        if s.offset + s.rows < s.total() {
            self.icon_button(
                rect(end - 55., y, 34., 34.),
                RIGHT,
                Command::Step(s.rows as i32),
            );
        }
    }
}

impl View<'_> {
    /// Cabecera de la sección Juegos: pestañas en lugar del buscador grande.
    fn games_header(&mut self, end: f32, refresh: bool) {
        let colors = self.c.colors;
        let c = self.c;
        let s = self.state;
        let mut right = end;
        if refresh {
            self.icon_button(rect(end - 37., 23., 37., 37.), REFRESH, Command::Refresh);
            right -= 48.;
        }
        self.icon_button(rect(right - 37., 23., 37., 37.), SEARCH, Command::Find);
        right -= 49.;
        let left = X + c.measure(&crate::i18n::tr("Juegos"), 29, Heavy) + 24.;
        let widths: Vec<f32> = Page::GAMES
            .iter()
            .map(|p| c.measure(&crate::i18n::tr(p.label()), 14, Bold))
            .collect();
        let room = right - left - 8.;
        let tabs = widths.len() as f32;
        let pad = ((room - widths.iter().sum::<f32>()) / tabs).clamp(12., 30.);
        let strip_w = widths.iter().sum::<f32>() + pad * tabs + 8.;
        self.tab_strip(rect(left, 22., strip_w, 40.));
        let mut x = left + 4.;
        for (page, w) in Page::GAMES.into_iter().zip(widths) {
            let r = rect(x, 26., w + pad, 32.);
            self.tab(r, page.label(), page == s.page, true, Command::Go(page));
            if (page == Page::Fps && s.fps.active.is_some())
                || (page == Page::Meter && s.meter.active())
            {
                c.dot(r.x + r.w - 9., r.y + 9., 3., colors.accent);
            }
            x += w + pad;
        }
        if let Some((msg, _)) = &s.notice {
            self.toast(msg, left, right);
        }
    }
}

impl View<'_> {
    /// Aviso flotante en la cabecera: entra deslizándose y se va solo a los
    /// pocos segundos. No captura clics, así que no tapa ningún control.
    fn toast(&mut self, msg: &str, left: f32, right: f32) {
        let colors = self.c.colors;
        let c = self.c;
        let warn = warning(msg);
        let tone = if warn { colors.orange } else { colors.accent };
        let text = crate::i18n::tr(msg);
        let room = (right - left).max(120.);
        let w = (c.measure(&text, 13, Bold) + 62.).min(room);
        let lines = if w >= room { 2. } else { 1. };
        let h = 26. + 17. * lines;
        let t = c.motion.appear(("toast", msg), 9.);
        let r = rect(right - w + (1. - t) * 24., 41.5 - h / 2., w, h);
        c.layer(t, 0., || {
            c.sheet(r, 13.);
            c.tint(r, 13., tone, 0.09);
            c.edge(r.inset(0.5), 12.5, tone, (0.6, 0.25));
            c.tint(
                rect(r.x + 10., r.y + h / 2. - 13., 26., 26.),
                13.,
                tone,
                0.16,
            );
            c.icon(
                r.x + 23.,
                r.y + h / 2.,
                if warn { INFO } else { CHECK },
                13,
                tone,
            );
            c.plain(
                rect(r.x + 44., r.y + 4., r.w - 56., h - 8.),
                &text,
                13,
                colors.text,
                if lines > 1. { Wrap } else { Bold },
                Left,
            );
        });
    }
}

/// Los avisos de fallo o de tareas pendientes se muestran en ámbar.
fn warning(msg: &str) -> bool {
    let lower = msg.to_lowercase();
    [
        "no se pudo",
        "no hay",
        "quedan",
        "finaliza",
        "cierra",
        "error",
        "falló",
        "omit",
    ]
    .iter()
    .any(|w| lower.contains(w))
}
