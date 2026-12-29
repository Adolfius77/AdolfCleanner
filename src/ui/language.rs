//! Lista de idiomas y cómo añadir uno que no viene con la app.
use super::*;
use crate::{
    i18n::{self, Lang, file},
    state::LanguageNote,
};

const W: f32 = 640.;
const PAD: f32 = 24.;
const HEAD: f32 = 84.;
const COLUMNS: usize = 3;
const CELL: f32 = 42.;
const GAP: f32 = 7.;
const FOOT: f32 = 142.;

impl View<'_> {
    /// Botón de Ajustes con el idioma actual.
    pub(super) fn language_button(&mut self, r: Rect) {
        let c = self.c;
        let hot = self.target(r, Command::Languages);
        let lift = self.glow(r, hot);
        c.fill(r, 10., mix(c.colors.card, c.colors.dim, 0.4 + lift * 0.6));
        c.stroke(r, 10., c.colors.line, 1.);
        let cy = r.y + r.h / 2.;
        c.icon(r.x + 20., cy, GLOBE, 16, c.colors.accent);
        let name = rect(r.x + 38., r.y, r.w - 64., r.h);
        let native = i18n::current().native();
        c.text(name, native, 14, c.colors.text, Bold, Left);
        c.icon(r.x + r.w - 16., cy, RIGHT, 11, c.colors.sub);
    }

    pub(super) fn languages(&mut self, note: &LanguageNote) {
        let c = self.c;
        let colors = c.colors;
        let choices = i18n::choices();
        let rows = choices.len().div_ceil(COLUMNS) as f32;
        let height = HEAD + rows * (CELL + GAP) + FOOT;
        let r = rect((c.w - W) / 2., (c.h - height) / 2., W, height);
        c.panel(r);
        let tile = rect(r.x + PAD, r.y + 20., 42., 42.);
        c.tint(tile, 13., colors.accent, 0.16);
        c.icon(tile.x + 21., tile.y + 21., GLOBE, 20, colors.accent);
        let words = rect(tile.x + 56., r.y + 17., W - 200., 28.);
        c.text(words, "Idioma", 20, colors.text, Heavy, Left);
        let below = rect(words.x, words.y + 27., words.w, 22.);
        c.text(
            below,
            "El cambio es inmediato.",
            14,
            colors.sub,
            Normal,
            Left,
        );
        let close = rect(r.x + W - PAD - 96., r.y + 23., 96., 36.);
        self.button(close, "Listo", Primary, Command::Confirm);
        let wide = (W - 2. * PAD - (COLUMNS - 1) as f32 * GAP) / COLUMNS as f32;
        for (i, lang) in choices.into_iter().enumerate() {
            let (column, row) = ((i % COLUMNS) as f32, (i / COLUMNS) as f32);
            let x = r.x + PAD + column * (wide + GAP);
            let y = r.y + HEAD + row * (CELL + GAP);
            self.language_choice(rect(x, y, wide, CELL), lang);
        }
        self.language_file(rect(r.x, r.y + height - FOOT + 6., W, FOOT - 6.), note);
    }
    fn language_choice(&mut self, r: Rect, lang: Lang) {
        let c = self.c;
        let colors = c.colors;
        let chosen = lang == i18n::current();
        let hot = self.target(r, Command::Language(lang));
        let lift = self.glow(r, hot && !chosen);
        let (fill, ink) = if chosen {
            (colors.active, colors.accent)
        } else {
            (mix(colors.card, colors.dim, lift), colors.text)
        };
        c.fill(r, 10., fill);
        let edge = if chosen { colors.accent } else { colors.line };
        c.stroke(r, 10., edge, if chosen { 1.5 } else { 1. });
        let name = rect(r.x + 14., r.y, r.w - 58., r.h);
        c.plain(name, lang.native(), 14, ink, Bold, Left);
        let end = rect(r.x + r.w - 58., r.y, 46., r.h);
        if chosen {
            c.icon(r.x + r.w - 20., r.y + r.h / 2., CHECK, 13, colors.accent);
        } else if lang == Lang::Own {
            let done = file::own().map_or(0, file::Own::percent);
            let text = i18n::percent(done);
            c.plain(end, &text, 12, colors.sub, Bold, Right);
        }
    }
    /// Añadir otro idioma con un archivo traducido.
    fn language_file(&mut self, r: Rect, note: &LanguageNote) {
        let c = self.c;
        let colors = c.colors;
        let (x, w) = (r.x + PAD, r.w - 2. * PAD);
        c.line(x, r.y, x + w, r.y, colors.line, 1.);
        let title = rect(x, r.y + 12., w, 24.);
        c.text(title, "¿No está el tuyo?", 15, colors.text, Bold, Left);
        let (text, ink) = match note {
            Some((true, text)) => (text.as_str(), colors.accent),
            Some((false, text)) => (text.as_str(), colors.orange),
            None => (
                "Guarda la plantilla, tradúcela con un programa o un asistente y ábrela aquí. Lo que falte se verá en inglés.",
                colors.sub,
            ),
        };
        c.text(rect(x, r.y + 35., w, 40.), text, 14, ink, Wrap, Left);
        let half = (w - 10.) / 2.;
        let row = r.y + 82.;
        for (i, (label, command)) in [
            ("Guardar plantilla", Command::LanguageTemplate),
            ("Abrir traducción", Command::LanguageFile),
        ]
        .into_iter()
        .enumerate()
        {
            let at = rect(x + i as f32 * (half + 10.), row, half, 38.);
            self.button(at, label, Secondary, command);
        }
    }
}
