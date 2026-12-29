//! Ventana de «Optimizar todo»: qué entra, cómo va y cómo terminó.
use super::*;
use crate::{
    mascot::Mood,
    sweep::{Choice, Group, Outcome, Sweep},
    turbo::elevate,
};

const W: f32 = 632.;
const PAD: f32 = 24.;
const HEAD: f32 = 92.;
const ROW: f32 = 68.;
const GAP: f32 = 7.;
const NOTE: f32 = 23.;
const FOOT: f32 = 76.;

fn look(p: &Palette, group: Group) -> (&'static str, u32) {
    match group {
        Group::Windows => (BOOST, p.accent),
        Group::Turbo => (ROCKET, p.purple),
        Group::Lag => (MOUSE, p.cyan),
        Group::Auto => (GAME, p.accent),
        Group::Games => ("\u{e790}", p.pink),
    }
}
/// Título, frase y ánimo de Adi según cómo vaya el cambio.
fn stage(sweep: &Sweep) -> (&'static str, String, Mood) {
    if !sweep.started() {
        let text = "Elige qué cambiar. Se guarda cada valor anterior para deshacerlo.";
        return ("Optimizar todo", text.into(), Mood::Calm);
    }
    if !sweep.finished() {
        let text = "Si Windows pide permiso de administrador, acéptalo.";
        return ("Aplicando cambios…", text.into(), Mood::Busy);
    }
    if sweep.failed() {
        let text = "Lo demás quedó guardado. Puedes repetirlo cuando quieras.";
        return ("Terminado con avisos", text.into(), Mood::Worried);
    }
    let text = match sweep.count() {
        1 => "1 cambio hecho. Mide un juego para comprobar lo que ganas.".into(),
        n => format!("{n} cambios hechos. Mide un juego para comprobar lo que ganas."),
    };
    ("Tu PC está optimizado", text, Mood::Proud)
}
fn notes(sweep: &Sweep) -> Vec<&'static str> {
    let mut notes = vec![];
    if !sweep.started() {
        if sweep.driver().is_some() && !elevate::elevated() {
            notes.push("Windows pedirá permiso de administrador una sola vez.");
        }
        if !sweep.games().is_empty() {
            notes.push("Cierra los juegos antes de seguir.");
        }
        if sweep.restart() {
            notes.push("Una parte se nota después de reiniciar el equipo.");
        }
    } else if sweep.finished() {
        if sweep.restart() {
            notes.push("Reinicia el equipo para terminar.");
        }
        notes.push("Puedes deshacerlo en Ajustes > Restaurar todo.");
    }
    notes
}

impl View<'_> {
    pub(super) fn sweep(&mut self, sweep: &Sweep) {
        let c = self.c;
        let colors = c.colors;
        let notes = notes(sweep);
        let rows = sweep.choices.len() as f32 * (ROW + GAP);
        let height = HEAD + rows + notes.len() as f32 * NOTE + FOOT;
        let (x, y) = ((c.w - W) / 2., ((c.h - height) / 2.).max(10.));
        let r = rect(x, y, W, height);
        c.panel(r);
        let glow = if colors.dark { 0.3 } else { 0.12 };
        c.halo(r, 16., (x + 60., y), (W * 0.6, 170.), (BRAND.0, glow));
        let (title, text, mood) = stage(sweep);
        let tile = rect(x + PAD, y + 23., 44., 44.);
        c.vivid(tile, 14., BRAND, 0.);
        c.icon(tile.x + 22., tile.y + 22., ROCKET, 20, WHITE);
        let mut room = W - PAD * 2. - 58.;
        if self.state.prefs.mascot {
            c.adi_still(x + W - 58., y + 82., 0.62, mood);
            room -= 76.;
        }
        let left = tile.x + 58.;
        let head = rect(left, y + 18., room, 30.);
        c.text(head, title, 21, colors.text, Heavy, Left);
        let below = rect(left, y + 47., room, 22.);
        c.text(below, &text, 14, colors.sub, Normal, Left);
        let mut at = y + HEAD;
        for choice in &sweep.choices {
            self.sweep_row(rect(x + PAD, at, W - PAD * 2., ROW), sweep, *choice);
            at += ROW + GAP;
        }
        for note in notes {
            c.icon(x + PAD + 9., at + 13., INFO, 13, colors.muted);
            let line = rect(x + PAD + 25., at + 2., W - PAD * 2. - 25., NOTE);
            c.text(line, note, 13, colors.sub, Normal, Left);
            at += NOTE;
        }
        self.sweep_buttons(rect(x + PAD, y + height - 60., W - PAD * 2., 42.), sweep);
    }
    fn sweep_row(&mut self, r: Rect, sweep: &Sweep, choice: Choice) {
        let c = self.c;
        let colors = c.colors;
        let hot = !sweep.started() && self.target(r, Command::Include(choice.group));
        let lift = self.glow(r, hot);
        c.fill(r, 13., mix(colors.inset, colors.dim, lift * 0.6));
        c.stroke(r.inset(0.5), 12.5, colors.line, 1.);
        let (glyph, hue) = look(colors, choice.group);
        let tone = if choice.on { hue } else { colors.muted };
        let mid = r.y + r.h / 2.;
        let tile = rect(r.x + 14., mid - 19., 38., 38.);
        c.tint(tile, 12., tone, 0.14);
        c.icon(tile.x + 19., mid, glyph, 17, tone);
        let end = r.x + r.w - 16.;
        let outcome = sweep.outcome(choice);
        let mut detail = choice.group.detail();
        let mut ink = colors.sub;
        if !sweep.started() {
            self.switch(end, mid, choice.on, hot);
        } else {
            let (glyph, tone) = match outcome {
                Outcome::Skipped => ("\u{e738}", colors.muted),
                Outcome::Waiting => ("\u{e712}", colors.accent),
                Outcome::Done => (CHECK, colors.accent),
                Outcome::Failed(problem) => {
                    (detail, ink) = (problem, colors.orange);
                    (WARNING, colors.orange)
                }
            };
            c.tint(rect(end - 32., mid - 15., 30., 30.), 15., tone, 0.15);
            c.icon(end - 17., mid, glyph, 14, tone);
        }
        let left = tile.x + 52.;
        let room = end - 54. - left;
        let title = choice.group.title();
        let wide = c.measure(&crate::i18n::tr(title), 15, Bold);
        // Con una sola línea, el texto se queda junto a su título.
        let single = c.measure(&crate::i18n::tr(detail), 13, Normal) <= room;
        let (head, body) = if single {
            (mid - 23., rect(left, mid + 1., room, 20.))
        } else {
            (mid - 31., rect(left, mid - 8., room, 38.))
        };
        let strong = if choice.on { colors.text } else { colors.sub };
        let words = rect(left, head, wide.min(room) + 2., 23.);
        c.text(words, title, 15, strong, Bold, Left);
        c.text(body, detail, 13, ink, Wrap, Left);
        let count = match (choice.group, choice.count) {
            (Group::Auto, _) => return,
            (Group::Games, 1) => "1 juego".into(),
            (Group::Games, n) => format!("{n} juegos"),
            (_, 1) => "1 ajuste".into(),
            (_, n) => format!("{n} ajustes"),
        };
        self.chip(left + wide + 10., head + 1., left + room, &count, tone);
    }
    fn sweep_buttons(&mut self, r: Rect, sweep: &Sweep) {
        let c = self.c;
        let end = r.x + r.w;
        if !sweep.started() {
            let confirm = rect(end - 190., r.y, 190., r.h);
            let cancel = rect(confirm.x - 134., r.y, 124., r.h);
            self.button(cancel, "Cancelar", Secondary, Command::Cancel);
            let label = match sweep.count() {
                0 => {
                    c.fill(confirm, 10., c.colors.dim);
                    let ink = c.colors.muted;
                    return c.text(confirm.label(), "Elige algo", 14, ink, Bold, Center);
                }
                1 => "Aplicar 1 cambio".into(),
                n => format!("Aplicar {n} cambios"),
            };
            return self.button(confirm, &label, Primary, Command::Confirm);
        }
        let close = rect(end - 124., r.y, 124., r.h);
        if sweep.finished() {
            let meter = rect(close.x - 170., r.y, 160., r.h);
            self.button(meter, "Medir mis FPS", Secondary, Command::Go(Page::Meter));
            self.button(close, "Cerrar", Primary, Command::Confirm);
        } else {
            self.button(close, "Cerrar", Secondary, Command::Cancel);
        }
    }
}
