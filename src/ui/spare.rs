//! Ventana para quitar varias apps de Windows a la vez.
use super::*;
use crate::programs::{Action, Pick};

const W: f32 = 640.;
const PAD: f32 = 24.;
const HEAD: f32 = 90.;
const COLUMNS: usize = 2;
const CELL: f32 = 40.;
const GAP: f32 = 6.;
const NOTE: f32 = 32.;
const FOOT: f32 = 64.;

impl View<'_> {
    pub(super) fn spare(&mut self, picks: &[Pick]) {
        let c = self.c;
        let colors = c.colors;
        let rows = picks.len().div_ceil(COLUMNS) as f32 * (CELL + GAP);
        let height = HEAD + rows + NOTE + FOOT;
        let r = rect((c.w - W) / 2., (c.h - height) / 2., W, height);
        c.panel(r);
        let tile = rect(r.x + PAD, r.y + 22., 44., 44.);
        c.tint(tile, 14., colors.accent, 0.13);
        c.icon(tile.x + 22., tile.y + 22., CLEAN, 20, colors.accent);
        let left = tile.x + 58.;
        let room = r.x + W - PAD - left;
        let head = rect(left, r.y + 17., room, 30.);
        c.text(head, "Quitar apps de Windows", 21, colors.text, Heavy, Left);
        let text = "Marca las que no uses. Las que necesitan los juegos no salen aquí.";
        let below = rect(left, r.y + 46., room, 22.);
        c.text(below, text, 14, colors.sub, Normal, Left);
        let wide = (W - PAD * 2. - GAP) / COLUMNS as f32;
        for (i, pick) in picks.iter().enumerate() {
            let x = r.x + PAD + (i % COLUMNS) as f32 * (wide + GAP);
            let y = r.y + HEAD + (i / COLUMNS) as f32 * (CELL + GAP);
            self.spare_cell(rect(x, y, wide, CELL), i, pick);
        }
        let below = r.y + HEAD + rows;
        c.icon(r.x + PAD + 9., below + 14., INFO, 13, colors.muted);
        c.text(
            rect(r.x + PAD + 25., below, W - PAD * 2. - 25., 28.),
            "Se borran con sus datos. Casi todas se pueden volver a instalar desde Microsoft Store.",
            13,
            colors.sub,
            Normal,
            Left,
        );
        let end = r.x + W - PAD;
        let confirm = rect(end - 176., r.y + height - 58., 176., 40.);
        let cancel = rect(confirm.x - 134., confirm.y, 124., 40.);
        self.button(cancel, "Cancelar", Secondary, Command::Cancel);
        let label = match picks.iter().filter(|pick| pick.on).count() {
            0 => {
                c.fill(confirm, 10., colors.dim);
                return c.text(
                    confirm.label(),
                    "Elige algo",
                    14,
                    colors.muted,
                    Bold,
                    Center,
                );
            }
            1 => "Quitar 1 app".into(),
            n => format!("Quitar {n} apps"),
        };
        self.button(confirm, &label, Danger, Command::Confirm);
    }
    fn spare_cell(&mut self, r: Rect, i: usize, pick: &Pick) {
        let c = self.c;
        let colors = c.colors;
        let hot = self.target(r, Command::Program(Action::Pick(i)));
        let lift = self.glow(r, hot);
        c.fill(r, 11., mix(colors.inset, colors.dim, lift * 0.6));
        let edge = if pick.on { colors.accent } else { colors.line };
        c.stroke(r.inset(0.5), 10.5, edge, 1.);
        let mid = r.y + r.h / 2.;
        self.app_icon(r.x + 9., mid, &pick.app.name, &pick.app.icon);
        let ink = if pick.on { colors.text } else { colors.sub };
        let name = rect(r.x + 46., r.y, r.w - 84., r.h);
        c.plain(name, &pick.app.name, 14, ink, Bold, Left);
        let tick = rect(r.x + r.w - 29., mid - 9., 18., 18.);
        if pick.on {
            c.fill(tick, 5., colors.accent);
            c.icon(tick.x + 9., mid, CHECK, 12, colors.on_accent);
        } else {
            c.stroke(tick.inset(0.7), 4.5, colors.muted, 1.4);
        }
    }
}
