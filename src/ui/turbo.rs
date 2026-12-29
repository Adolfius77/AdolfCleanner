//! Página Turbo: el plan para este equipo y los ajustes avanzados, con lo que
//! gana y lo que cuesta cada uno antes de tocar nada.
use super::*;
use crate::{
    boost::{Kind, Step},
    mascot::Mood,
    turbo::{Plan, Row, State as Stage, catalog::Risk, elevate},
};

/// Debajo de las pestañas.
const BODY: f32 = TOP + 51.;
const HEAD: f32 = 50.;
const STEP: f32 = 66.;
const INTRO: f32 = 50.;
const CARD: f32 = 104.;
const GAP: f32 = 9.;
const EDGE: f32 = 24.;
const PAGER: f32 = 44.;
const REVIEW: f32 = 590.;

pub(super) fn first_row(s: &State) -> f32 {
    match s.turbo.tab {
        None => BODY + HEAD,
        Some(_) => BODY + INTRO + GAP,
    }
}
pub(super) fn row_height(s: &State) -> f32 {
    match s.turbo.tab {
        None => STEP,
        Some(_) => CARD + GAP,
    }
}
/// Espacio que no usan las filas: el margen y, si no caben todas, las páginas.
pub(super) fn reserved(s: &State, height: f32) -> f32 {
    let room = height - first_row(s) - EDGE;
    if s.total() as f32 * row_height(s) > room {
        EDGE + PAGER
    } else {
        EDGE
    }
}

/// Icono y color de cada paso del plan.
fn step_look(p: &Palette, kind: Kind) -> (&'static str, u32) {
    match kind {
        Kind::Power => ("\u{e83f}", p.orange),
        Kind::Hardware => ("\u{e950}", p.orange),
        Kind::Refresh => ("\u{e7f4}", p.cyan),
        Kind::Screen => (PC, p.cyan),
        Kind::Driver => ("\u{e896}", p.orange),
        Kind::Games => ("\u{e790}", p.pink),
        Kind::Turbo => (ROCKET, p.purple),
        Kind::Lag => (MOUSE, p.cyan),
        Kind::Auto => (GAME, p.accent),
        Kind::Updates => ("\u{e895}", p.orange),
        Kind::Repair => (SHIELD, p.orange),
    }
}
pub(super) fn risk_look(p: &Palette, risk: Risk) -> (&'static str, u32) {
    match risk {
        Risk::Safe => (ROCKET, p.accent),
        Risk::Advanced => (SETTINGS, p.purple),
        Risk::Unsafe => (WARNING, p.red),
        Risk::Repair => (SHIELD, p.orange),
    }
}
fn intro(risk: Risk) -> &'static str {
    match risk {
        Risk::Safe => {
            "Cambios pequeños en Windows y en el controlador. No quitan ninguna protección y se deshacen con un clic."
        }
        Risk::Advanced => {
            "Ayudan en unos equipos y estorban en otros. Actívalos de uno en uno y compáralos con el Medidor."
        }
        Risk::Unsafe => {
            "Quitan protecciones de Windows a cambio de FPS. Solo para un PC dedicado a jugar. Se pueden deshacer."
        }
        Risk::Repair => {
            "Valores de Windows que otro programa cambió y que no ayudan a jugar. Se devuelven a los originales."
        }
    }
}

impl View<'_> {
    pub(super) fn turbo(&mut self) {
        self.turbo_tabs();
        match self.state.turbo.tab {
            None => self.turbo_plan(),
            Some(risk) => self.turbo_risk(risk),
        }
    }

    fn turbo_tabs(&mut self) {
        let colors = self.c.colors;
        let turbo = &self.state.turbo;
        let tabs = Risk::TABS.map(|tab| CountTab {
            label: tab.map_or("Tu plan", Risk::label),
            count: tab.map_or(0, |risk| turbo.ready(risk)),
            tone: tab.map_or(colors.accent, |risk| risk_look(colors, risk).1),
            active: turbo.tab == tab,
            command: Command::TurboTab(tab),
        });
        self.count_tabs(&tabs);
    }

    /// Pasos ordenados por ganancia. El primero pendiente es el que destaca.
    fn turbo_plan(&mut self) {
        let c = self.c;
        let colors = c.colors;
        let s = self.state;
        let area = rect(X, BODY, self.w, c.h - BODY - EDGE + 2.);
        c.panel(area);
        let steps = s.plan();
        if steps.is_empty() {
            return self.waiting_note(area, "Buscando mejoras para este equipo…");
        }
        let done = steps.iter().filter(|step| step.done).count();
        c.text(
            rect(X + 20., BODY + 5., self.w * 0.5, 42.),
            "De más a menos ganancia",
            16,
            colors.text,
            Bold,
            Left,
        );
        let end = X + self.w - 20.;
        let share = done as f32 / steps.len() as f32;
        let bar = rect(end - 150., BODY + 23., 150., 6.);
        c.fill(bar, 3., colors.track);
        let filled = c.motion.ease("plan-bar", share, SOFT) * bar.w;
        if filled > 1. {
            c.gradient(
                rect(bar.x, bar.y, filled.max(6.), 6.),
                3.,
                (bar.x, 0.),
                (bar.x + bar.w, 0.),
                &[(0., 0x3fa9ff, 1.), (1., 0x9a5cff, 1.)],
            );
        }
        c.text(
            rect(bar.x - 172., BODY + 5., 160., 42.),
            &format!("{done} de {} listos", steps.len()),
            13,
            colors.sub,
            Normal,
            Right,
        );
        let next = steps.iter().position(|step| !step.done);
        for (i, step) in steps.iter().enumerate().skip(s.offset).take(s.rows) {
            let y = BODY + HEAD + (i - s.offset) as f32 * STEP;
            self.plan_step(y, step, next == Some(i));
        }
        if steps.len() > s.rows {
            self.pagination(c.h - EDGE - PAGER + 6.);
        }
    }
    fn plan_step(&mut self, y: f32, step: &Step, next: bool) {
        let c = self.c;
        let colors = c.colors;
        let end = X + self.w - 18.;
        c.line(X + 18., y, end, y, colors.line, 1.);
        if next {
            // El siguiente paso se ve de un vistazo.
            c.gradient(
                rect(X + 6., y + 4., self.w - 12., STEP - 8.),
                12.,
                (X, y),
                (X + self.w * 0.8, y),
                &[(0., BRAND.0, 0.13), (1., BRAND.1, 0.02)],
            );
        }
        let (glyph, tone) = if step.done {
            (CHECK, colors.accent)
        } else {
            step_look(colors, step.kind)
        };
        let tile = rect(X + 18., y + 14., 38., 38.);
        c.tint(tile, 12., tone, 0.14);
        c.icon(tile.x + 19., tile.y + 19., glyph, 17, tone);
        let button = rect(end - 124., y + 15., 124., 36.);
        let left = X + 70.;
        let room = button.x - left - 14.;
        let title = c.measure(&crate::i18n::tr(step.title), 15, Bold);
        c.text(
            rect(left, y + 7., title.min(room) + 2., 22.),
            step.title,
            15,
            colors.text,
            Bold,
            Left,
        );
        self.chip(left + title + 10., y + 8., button.x - 14., &step.gain, tone);
        // Con una sola línea, el texto se queda junto a su título.
        let single = c.measure(&crate::i18n::tr(&step.detail), 13, Normal) <= room;
        let line = if single {
            rect(left, y + 31., room, 20.)
        } else {
            rect(left, y + 27., room, 36.)
        };
        c.text(line, &step.detail, 13, colors.sub, Wrap, Left);
        if step.done && step.command != Command::PlayHd && step.command != Command::ToggleAutoFps {
            // Lo que ya está hecho se puede revisar, pero no llama la atención.
            return self.button(button, step.button, Ghost, step.command);
        }
        let label = if step.done { "Desactivar" } else { step.button };
        let style = if next { Primary } else { Secondary };
        self.button(button, label, style, step.command);
    }

    /// Etiqueta corta con fondo de color. Devuelve dónde termina, o el mismo
    /// sitio si no cabe entera.
    pub(super) fn chip(&self, x: f32, y: f32, limit: f32, text: &str, tone: u32) -> f32 {
        self.tag(x, y, limit, &crate::i18n::tr(text), tone)
    }
    /// La misma etiqueta con un texto que ya está en el idioma de la app.
    pub(super) fn tag(&self, x: f32, y: f32, limit: f32, text: &str, tone: u32) -> f32 {
        let c = self.c;
        let width = c.measure(text, 12, Bold) + 18.;
        if x + width > limit {
            return x;
        }
        let r = rect(x, y, width, 20.);
        c.tint(r, 10., tone, 0.14);
        c.plain(r, text, 12, tone, Bold, Center);
        x + width
    }

    /// Adi acompaña mientras se lee el equipo.
    pub(super) fn waiting_note(&self, area: Rect, text: &str) {
        let c = self.c;
        let (x, y) = (area.x + area.w / 2., area.y + area.h / 2.);
        if self.state.prefs.mascot {
            c.adi_still(x, y + 8., 0.85, Mood::Busy);
        }
        c.text(
            rect(area.x + 20., y + 22., area.w - 40., 30.),
            text,
            15,
            c.colors.sub,
            Normal,
            Center,
        );
    }

    fn turbo_risk(&mut self, risk: Risk) {
        let c = self.c;
        let s = self.state;
        if !s.turbo.loaded() {
            let area = rect(X, BODY, self.w, c.h - BODY - EDGE);
            c.panel(area);
            return self.waiting_note(area, "Leyendo la configuración…");
        }
        self.risk_intro(risk);
        let rows = s.turbo.visible();
        for (i, row) in rows.iter().skip(s.offset).take(s.rows).enumerate() {
            let y = first_row(s) + i as f32 * (CARD + GAP);
            self.tweak_card(rect(X, y, self.w, CARD), *row);
        }
        if rows.len() > s.rows {
            self.pagination(c.h - EDGE - PAGER + 6.);
            return;
        }
        let free = first_row(s) + rows.len() as f32 * (CARD + GAP);
        if matches!(risk, Risk::Advanced | Risk::Unsafe) && c.h - free > 86. + EDGE {
            self.turbo_advice(rect(X, free, self.w, 86.), risk);
        }
    }

    /// Consejo al final de las pestañas con riesgo.
    fn turbo_advice(&mut self, r: Rect, risk: Risk) {
        let (glyph, title, text) = if risk == Risk::Unsafe {
            (
                SHIELD,
                "Lo que no encontrarás aquí",
                "Apagar Defender, Windows Update o el control de cuentas no da FPS que se puedan medir y deja el equipo expuesto.",
            )
        } else {
            (
                GAUGE,
                "Compruébalo tú",
                "Mide un juego, activa un ajuste y vuelve a medir. Si no ganas, pulsa Deshacer.",
            )
        };
        let meter = ("Abrir Medidor", Command::Go(Page::Meter));
        self.advice_card(r, glyph, title, text, Some(meter));
    }
    /// Consejo con su icono y, si hace falta, un botón.
    pub(super) fn advice_card(
        &mut self,
        r: Rect,
        glyph: &str,
        title: &str,
        text: &str,
        action: Option<(&str, Command)>,
    ) {
        let c = self.c;
        let colors = c.colors;
        c.fill(r, 16., colors.inset);
        c.stroke(r.inset(0.5), 15.5, colors.line, 1.);
        let mid = r.y + r.h / 2.;
        c.tint(
            rect(r.x + 18., mid - 20., 40., 40.),
            13.,
            colors.accent,
            0.12,
        );
        c.icon(r.x + 38., mid, glyph, 18, colors.accent);
        let left = r.x + 72.;
        let mut room = r.w - 72. - 18.;
        if let Some((label, command)) = action {
            let button = rect(r.x + r.w - 154., mid - 19., 136., 38.);
            room = button.x - left - 16.;
            self.button(button, label, Secondary, command);
        }
        // Con una sola línea, el texto se queda junto a su título.
        let single = c.measure(&crate::i18n::tr(text), 13, Normal) <= room;
        let (head, body) = if single {
            (mid - 22., rect(left, mid + 1., room, 20.))
        } else {
            (mid - 31., rect(left, mid - 7., room, 38.))
        };
        c.text(
            rect(left, head, room, 23.),
            title,
            15,
            colors.text,
            Bold,
            Left,
        );
        c.text(body, text, 13, colors.sub, Wrap, Left);
    }

    /// Qué hay en la pestaña o cómo fue el último cambio, y el botón de grupo.
    fn risk_intro(&mut self, risk: Risk) {
        let c = self.c;
        let colors = c.colors;
        let turbo = &self.state.turbo;
        let r = rect(X, BODY, self.w, INTRO);
        let (mut glyph, mut tone) = risk_look(colors, risk);
        let mut text = intro(risk);
        if turbo.busy() {
            text = "Aplicando cambios… Si Windows pide permiso, acéptalo.";
        } else if let Some((ok, message)) = &turbo.feedback {
            text = message;
            (glyph, tone) = if *ok {
                (CHECK, colors.accent)
            } else {
                (INFO, colors.orange)
            };
        }
        c.fill(r, 14., colors.inset);
        c.tint(r, 14., tone, 0.08);
        c.edge(r.inset(0.5), 13.5, tone, (0.4, 0.22));
        c.icon(r.x + 29., r.y + r.h / 2., glyph, 18, tone);
        let ready = turbo.ready(risk);
        let batch = matches!(risk, Risk::Safe | Risk::Repair) && ready > 1 && !turbo.busy();
        let room = r.w - 58. - if batch { 170. } else { 18. };
        c.text(
            rect(r.x + 54., r.y + 4., room, r.h - 8.),
            text,
            13,
            colors.text,
            Wrap,
            Left,
        );
        if batch {
            let label = if risk == Risk::Repair {
                format!("Reparar los {ready}")
            } else {
                format!("Activar los {ready}")
            };
            let button = rect(r.x + r.w - 150., r.y + 7., 140., 36.);
            self.button(button, &label, Primary, Command::TurboReview(None));
        }
    }

    fn tweak_card(&mut self, r: Rect, row: Row) {
        let c = self.c;
        let colors = c.colors;
        let tweak = row.tweak;
        c.panel(r);
        let (glyph, tone) = match row.state {
            Stage::Applied => (CHECK, colors.accent),
            Stage::Already | Stage::Missing => (CHECK, colors.muted),
            Stage::Ready => risk_look(colors, tweak.risk),
        };
        if row.state == Stage::Applied {
            c.edge(r.inset(0.5), 15.5, BRAND.0, (0.9, 0.4));
        }
        let tile = rect(r.x + 18., r.y + 18., 40., 40.);
        c.tint(tile, 13., tone, 0.14);
        let glyph = if row.state == Stage::Missing {
            INFO
        } else {
            glyph
        };
        c.icon(tile.x + 20., tile.y + 20., glyph, 18, tone);
        let button = rect(r.x + r.w - 134., r.y + (r.h - 38.) / 2., 116., 38.);
        let left = r.x + 72.;
        let room = button.x - left - 16.;
        c.text(
            rect(left, r.y + 9., room, 23.),
            tweak.title,
            15,
            colors.text,
            Bold,
            Left,
        );
        c.text(
            rect(left, r.y + 32., room, 38.),
            tweak.detail,
            13,
            colors.sub,
            Wrap,
            Left,
        );
        let chips = r.y + 75.;
        let limit = left + room;
        let ink = if tweak.risk == Risk::Repair {
            colors.orange
        } else {
            colors.cyan
        };
        let mut x = self.chip(left, chips, limit, tweak.gain, ink) + 7.;
        if row.restart {
            x = self.chip(x, chips, limit, "Reinicia para terminar", colors.orange) + 7.;
        } else if tweak.risk != Risk::Repair {
            x = self.chip(x, chips, limit, tweak.proof.label(), colors.muted) + 7.;
        }
        if tweak.restart && !row.restart && row.action().is_some() {
            self.chip(x, chips, limit, "Pide reiniciar", colors.muted);
        }
        let busy = self.state.turbo.busy();
        match row.action() {
            Some(undo) if !busy => {
                let (label, style) = match (undo, tweak.risk) {
                    (true, _) => ("Deshacer", Secondary),
                    (_, Risk::Repair) => ("Reparar", Soft),
                    (_, Risk::Unsafe) => ("Revisar", Danger),
                    _ => ("Activar", Soft),
                };
                self.button(button, label, style, Command::TurboReview(Some(tweak.code)));
            }
            _ => {
                let label = match row.state {
                    _ if busy => "Espera…",
                    Stage::Missing => "No disponible aquí",
                    _ if tweak.risk == Risk::Repair => "Correcto",
                    _ => "Ya está así",
                };
                let note = rect(button.x - 12., button.y, button.w + 16., button.h);
                c.text(note, label, 13, colors.muted, Bold, Center);
            }
        }
    }
}

/// Un apartado de la revisión: título, texto y color del título.
type Section = (&'static str, String, u32);

impl View<'_> {
    /// Revisión antes de aplicar: qué hace, qué se gana y qué se pierde.
    pub(super) fn turbo_review(&mut self, plan: &Plan, accepted: bool) {
        let c = self.c;
        let colors = c.colors;
        let single = (plan.tweaks.len() == 1).then(|| plan.tweaks[0]);
        let (glyph, tone) = if plan.undo {
            (REFRESH, colors.accent)
        } else {
            risk_look(colors, plan.risk())
        };
        let title = match (single, plan.undo, plan.risk()) {
            (Some(tweak), ..) => tweak.title.to_string(),
            (None, true, _) => format!("Deshacer {} ajustes", plan.tweaks.len()),
            (None, _, Risk::Repair) => format!("Reparar {} ajustes", plan.tweaks.len()),
            (None, ..) => format!("Activar {} ajustes", plan.tweaks.len()),
        };
        let sections = review_sections(colors, plan);
        let text_w = REVIEW - 60.;
        let heights: Vec<f32> = sections
            .iter()
            .map(|(_, text, _)| {
                let wide = c.measure(&crate::i18n::tr(text), 14, Normal);
                let wrapped = (wide * 1.06 / text_w).ceil().max(1.);
                let lines = wrapped.max(text.lines().count() as f32);
                22. + lines * 20. + 10.
            })
            .collect();
        let notes = review_notes(plan);
        let consent = plan.consent();
        let height = 82.
            + heights.iter().sum::<f32>()
            + notes.len() as f32 * 24.
            + if consent { 58. } else { 8. }
            + 74.;
        let x = (c.w - REVIEW) / 2.;
        let y = ((c.h - height) / 2.).max(12.);
        let r = rect(x, y, REVIEW, height);
        c.panel(r);
        c.halo(
            r,
            16.,
            (x + 60., y),
            (REVIEW * 0.6, 170.),
            (tone, if colors.dark { 0.16 } else { 0.1 }),
        );
        let tile = rect(x + 26., y + 22., 42., 42.);
        c.tint(tile, 13., tone, 0.16);
        c.icon(tile.x + 21., tile.y + 21., glyph, 20, tone);
        c.text(
            rect(x + 82., y + 20., REVIEW - 200., 46.),
            &title,
            20,
            colors.text,
            Heavy,
            Left,
        );
        let label = plan.risk().label();
        let chip = c.measure(&crate::i18n::tr(label), 12, Bold) + 18.;
        self.chip(x + REVIEW - 26. - chip, y + 33., x + REVIEW, label, tone);
        let mut at = y + 82.;
        for ((head, text, ink), h) in sections.iter().zip(&heights) {
            c.text(rect(x + 30., at, text_w, 20.), head, 12, *ink, Bold, Left);
            c.text(
                rect(x + 30., at + 20., text_w, h - 28.),
                text,
                14,
                colors.text,
                Wrap,
                Left,
            );
            at += h;
        }
        for note in &notes {
            c.icon(x + 38., at + 12., INFO, 13, colors.muted);
            c.text(
                rect(x + 54., at, text_w - 24., 24.),
                note,
                13,
                colors.sub,
                Normal,
                Left,
            );
            at += 24.;
        }
        let row = y + height - 62.;
        self.button(
            rect(x + REVIEW - 330., row, 130., 42.),
            "Cancelar",
            Secondary,
            Command::Cancel,
        );
        if consent {
            self.consent(rect(x + 26., at + 8., REVIEW - 52., 42.), accepted);
        }
        let confirm = rect(x + REVIEW - 188., row, 162., 42.);
        let label = match (plan.undo, plan.risk()) {
            (true, _) => "Deshacer",
            (_, Risk::Repair) => "Reparar",
            (_, Risk::Unsafe) => "Quitar protección",
            _ => "Activar",
        };
        if consent && !accepted {
            c.fill(confirm, 10., colors.dim);
            c.text(confirm.label(), label, 14, colors.muted, Bold, Center);
        } else {
            let style = if consent { Danger } else { Primary };
            self.button(confirm, label, style, Command::Confirm);
        }
    }
    fn consent(&mut self, r: Rect, accepted: bool) {
        let c = self.c;
        let colors = c.colors;
        let hot = self.target(r, Command::AcceptRisk);
        let lift = self.glow(r, hot);
        c.fill(r, 11., colors.inset);
        c.tint(r, 11., colors.red, 0.07 + 0.05 * lift);
        c.edge(r.inset(0.5), 10.5, colors.red, (0.5, 0.3));
        let tick = rect(r.x + 14., r.y + 11., 20., 20.);
        if accepted {
            c.vivid(tick, 6., DANGER, 0.);
            c.icon(tick.x + 10., tick.y + 10., CHECK, 12, WHITE);
        } else {
            c.fill(tick, 6., colors.card);
            c.stroke(tick.inset(0.75), 5.5, colors.control, 1.5);
        }
        c.text(
            rect(r.x + 46., r.y, r.w - 58., r.h),
            "Entiendo qué protección pierdo y quiero continuar",
            14,
            colors.text,
            Bold,
            Left,
        );
    }
}

fn review_sections(p: &Palette, plan: &Plan) -> Vec<Section> {
    let [tweak] = plan.tweaks.as_slice() else {
        let list: Vec<_> = plan
            .tweaks
            .iter()
            .map(|t| format!("· {}", t.title))
            .collect();
        return vec![("Qué se cambia", list.join("\n"), p.muted)];
    };
    if plan.undo {
        let text = "Vuelve el valor que tenías antes de activarlo. Si lo cambiaste después por tu cuenta, se respeta.";
        return vec![("Qué se cambia", text.into(), p.muted)];
    }
    let loss = if tweak.risk == Risk::Unsafe {
        p.red
    } else {
        p.orange
    };
    vec![
        ("Qué hace", tweak.detail.into(), p.muted),
        ("Qué ganas", tweak.gain.into(), p.cyan),
        ("Qué pierdes", tweak.cost.into(), loss),
    ]
}
fn review_notes(plan: &Plan) -> Vec<&'static str> {
    let mut notes = vec![];
    if !plan.undo && plan.risk() != Risk::Repair {
        notes.push("Se guarda el valor actual para poder deshacerlo.");
    }
    if plan.restart() {
        notes.push("Se nota después de reiniciar el equipo.");
    }
    if !elevate::elevated() {
        notes.push("Windows pedirá permiso de administrador.");
    }
    notes
}
