//! Página Latencia: un solo botón para todo el equipo, la prueba del mouse y
//! los juegos con Reflex o V-Sync por corregir.
use super::*;
use crate::{
    games::{Fact, Game},
    i18n::{decimal, tr},
    lag::{
        self, Item, Key, Plan, Tab,
        mouse::{Level, Phase, STANDARD, Speed},
    },
    optimize::advice::{Hint, Kind, Level as Urgency},
    turbo::{State as Stage, elevate},
};

const COVER: f32 = TOP + 51.;
const COVER_H: f32 = 134.;
/// Principio de los botones, contado desde el borde de la portada.
pub(super) const ACTIONS: f32 = 86.;
/// Panel de debajo de la portada.
const LIST: f32 = COVER + COVER_H + 11.;
const PAD: f32 = 6.;
const EDGE: f32 = 24.;
const PAGER: f32 = 38.;
/// Alto mínimo y máximo de un ajuste. Las filas se estiran para llenar el panel.
const ROW: (f32, f32) = (45., 60.);
const GAME_ROW: f32 = 64.;
/// Ancho del final de cada fila, con su interruptor o su estado.
const SIDE: f32 = 122.;
/// Ancho reservado al velocímetro de la portada.
const DIAL: f32 = 184.;
const REVIEW: f32 = 590.;

/// Sitio para las filas entre el principio del panel y el borde de abajo.
fn room(height: f32) -> f32 {
    height - first_row() - EDGE - PAD
}
pub(super) fn first_row() -> f32 {
    LIST + PAD
}
/// Alto de cada fila y si hacen falta páginas para enseñarlas todas.
fn grid(s: &State, height: f32) -> (f32, bool) {
    let total = s.total().max(1) as f32;
    let free = room(height);
    let least = if s.lag.tab == Tab::Games {
        GAME_ROW
    } else {
        ROW.0
    };
    let paged = total * least > free;
    if s.lag.tab == Tab::Games {
        return (GAME_ROW, paged);
    }
    let (space, rows) = if paged {
        let space = free - PAGER;
        (space, (space / least).floor().max(1.))
    } else {
        (free, total)
    };
    // El margen evita que un redondeo deje fuera la última fila.
    ((space / rows - 0.01).min(ROW.1), paged)
}
pub(super) fn row_height(s: &State, height: f32) -> f32 {
    grid(s, height).0
}
/// Espacio que no usan las filas: el margen y, si no caben todas, las páginas.
pub(super) fn reserved(s: &State, height: f32) -> f32 {
    EDGE + PAD + if grid(s, height).1 { PAGER } else { 0. }
}

/// Milisegundos con los decimales justos: «8 ms», «6.1 ms», «0.25 ms».
pub(super) fn ms(value: f32) -> String {
    let text = decimal(value, if value >= 1. { 1 } else { 2 });
    let short = text.trim_end_matches('0').trim_end_matches(['.', ',']);
    format!("{short} ms")
}

/// Título y explicación de cada momento de la prueba del mouse.
fn mouse_words(phase: Phase) -> (&'static str, String) {
    let (title, text) = match phase {
        Phase::Done(speed) => return speed_words(speed),
        Phase::Idle => (
            "Prueba tu mouse",
            "Muévelo en círculos rápidos y verás cuántas veces por segundo avisa.",
        ),
        Phase::Running(..) => (
            "Mueve el mouse en círculos",
            "Rápido y sin parar, hasta que se llene la barra.",
        ),
        Phase::Still => (
            "No se movió lo suficiente",
            "Repite la prueba en círculos rápidos. Los paneles táctiles no cuentan.",
        ),
        Phase::Left => (
            "La prueba se detuvo",
            "La ventana dejó de estar delante. Repítela sin cambiar de ventana.",
        ),
        Phase::Failed => (
            "No se pudo escuchar el mouse",
            "Reinicia AdolfCleanner y vuelve a probar.",
        ),
    };
    (title, text.into())
}
/// Qué significa el resultado y si merece la pena cambiar algo.
fn speed_words(speed: Speed) -> (&'static str, String) {
    let delay = ms(speed.delay());
    match speed.level() {
        Level::Slow => (
            "Tu mouse va lento",
            format!("Tarda hasta {delay} en avisar. Sube los Hz a 1000 en su programa."),
        ),
        Level::Fair => (
            "Tu mouse va bien",
            format!("Tarda hasta {delay} en avisar. Si su programa ofrece 1000 Hz, úsalos."),
        ),
        Level::Fast => (
            "Tu mouse responde rápido",
            format!("Tarda {delay} o menos en avisar. No necesitas subir más."),
        ),
        Level::Extreme => (
            "Tu mouse es de los más rápidos",
            format!("Tarda {delay} en avisar. Si un juego da tirones, baja a 1000 Hz."),
        ),
    }
}
/// Parte del velocímetro que llena un ritmo, hasta 8000 Hz. Cada marca dobla la
/// anterior, porque el retraso se reduce a la mitad.
fn dial(rate: f32) -> f32 {
    if rate < 125. {
        rate / 125. / 7.
    } else {
        (rate / 62.5).log2() / 7.
    }
}

impl View<'_> {
    pub(super) fn lag(&mut self) {
        self.lag_tabs();
        let cover = rect(X, COVER, self.w, COVER_H);
        self.c.aurora(cover);
        let below = rect(X, LIST, self.w, self.c.h - EDGE - LIST);
        match self.state.lag.tab {
            Tab::System => {
                self.lag_cover(cover);
                self.lag_list(below);
            }
            Tab::Mouse => {
                self.mouse_cover(cover);
                let half = ((self.w - 14.) / 2.).floor();
                self.mouse_table(rect(X, LIST, half, below.h));
                self.screen_card(rect(X + half + 14., LIST, self.w - half - 14., below.h));
            }
            Tab::Games => {
                self.sync_cover(cover);
                self.sync_list(below);
            }
            Tab::Net => {
                self.net_cover(cover);
                self.net_panels(below);
            }
        }
    }
    fn lag_tabs(&mut self) {
        let s = self.state;
        let preset = s.lag_preset();
        let tabs = Tab::ALL.map(|tab| CountTab {
            label: tab.label(),
            count: match tab {
                Tab::System if s.lag_loading() => 0,
                Tab::System => s
                    .lag_items()
                    .iter()
                    .filter(|item| s.lag.included(item))
                    .count(),
                Tab::Mouse | Tab::Net => 0,
                Tab::Games => s.lag.games.iter().filter(|g| g.pending(preset)).count(),
            },
            tone: self.c.colors.accent,
            active: s.lag.tab == tab,
            command: Command::LagTab(tab),
        });
        self.count_tabs(&tabs);
    }

    /// Título y frase de una portada, a la izquierda del velocímetro.
    pub(super) fn cover_words(&self, r: Rect, title: &str, text: &str, ink: u32) {
        let c = self.c;
        let width = r.w - DIAL - 26.;
        c.text(
            rect(r.x + 26., r.y + 12., width, 36.),
            title,
            25,
            WHITE,
            Heavy,
            Left,
        );
        c.text(
            rect(r.x + 26., r.y + 46., width - 6., 38.),
            text,
            14,
            ink,
            Wrap,
            Left,
        );
    }
    /// Velocímetro de la portada con su cifra dentro.
    pub(super) fn cover_dial(&self, r: Rect, share: f32, value: &str, unit: &str) {
        let c = self.c;
        let at = (r.x + r.w - DIAL / 2., r.y + 79.);
        let share = c
            .motion
            .follow(("lag-dial", self.state.lag.tab), share, SOFT, 0.004);
        c.gauge(at, 58., share);
        c.plain(
            rect(at.0 - 42., at.1 - 24., 84., 34.),
            value,
            if value.len() > 4 { 22 } else { 25 },
            WHITE,
            Bold,
            Center,
        );
        c.text(
            rect(at.0 - 42., at.1 + 10., 84., 18.),
            unit,
            12,
            art::MIST,
            Bold,
            Center,
        );
    }
    /// Lo último que pasó en la página, o `text` si no hay nada que contar.
    fn cover_result<'t>(&'t self, text: &'t str) -> (&'t str, u32) {
        match &self.state.lag.feedback {
            Some((true, message)) => (message, WHITE),
            Some((false, message)) => (message, DARK.orange),
            None => (text, art::MIST),
        }
    }

    /// Un solo botón para Windows y la gráfica, y otro para volver atrás.
    fn lag_cover(&mut self, r: Rect) {
        let s = self.state;
        let items = s.lag_items();
        let (done, all) = lag::score(&items);
        let chosen = items.iter().filter(|item| s.lag.included(item)).count();
        let applied = items.iter().any(|item| item.stage() == Stage::Applied);
        let loading = s.lag_loading();
        let title = if !loading && done == all {
            "Latencia al mínimo"
        } else {
            "Menos latencia en todo el PC"
        };
        if loading || s.lag_busy() {
            let text = if loading {
                "Leyendo la configuración…"
            } else {
                "Aplicando cambios… Si Windows pide permiso, acéptalo."
            };
            self.cover_words(r, title, text, art::MIST);
            return self.cover_dial(r, 0., "—", "listos");
        }
        let plain = match chosen {
            0 if done == all => {
                format!("Los {all} ajustes de este equipo ya están listos. V-Sync nunca se activa.")
            }
            0 => "Elige en la lista qué quieres cambiar. V-Sync nunca se activa.".into(),
            1 => "1 ajuste hará que todo el PC responda antes. V-Sync nunca se activa.".into(),
            n => {
                format!("{n} ajustes harán que todo el PC responda antes. V-Sync nunca se activa.")
            }
        };
        let (text, ink) = self.cover_result(&plain);
        self.cover_words(r, title, text, ink);
        let share = done as f32 / all.max(1) as f32;
        self.cover_dial(r, share, &format!("{done}/{all}"), "listos");
        let row = r.y + ACTIONS;
        let mut x = r.x + 26.;
        if chosen > 0 {
            let button = rect(x, row, 196., 37.);
            self.cover_button(
                button,
                "Bajar la latencia",
                Command::LagReview {
                    undo: false,
                    only: None,
                },
            );
            x += button.w + 10.;
        }
        if applied {
            let button = rect(x, row, 140., 37.);
            self.glass(
                button,
                Command::LagReview {
                    undo: true,
                    only: None,
                },
            );
            let label = button.label();
            self.c.text(label, "Deshacer todo", 14, WHITE, Bold, Center);
        }
    }
    fn lag_list(&mut self, area: Rect) {
        let c = self.c;
        let s = self.state;
        c.panel(area);
        if s.lag_loading() {
            return self.waiting_note(area, "Leyendo la configuración…");
        }
        let items = s.lag_items();
        let tips = usize::from(s.lag_tip().is_some());
        let height = row_height(s, c.h);
        for i in s.offset..s.total().min(s.offset + s.rows) {
            let y = first_row() + (i - s.offset) as f32 * height;
            let r = rect(X, y, self.w, height);
            if i > s.offset {
                c.line(X + 18., y, X + self.w - 18., y, c.colors.line, 1.);
            }
            match i.checked_sub(tips).and_then(|i| items.get(i)) {
                Some(item) => self.lag_row(r, item),
                None => self.lag_tip(r),
            }
        }
        if s.total() > s.rows {
            self.pagination(c.h - EDGE - PAGER + 1.);
        }
    }
    /// Un ajuste. Si se puede mejorar, toda la fila lo incluye o lo deja fuera.
    fn lag_row(&mut self, r: Rect, item: &Item) {
        let c = self.c;
        let colors = c.colors;
        let s = self.state;
        let stage = item.stage();
        let on = s.lag.included(item);
        let mid = r.y + r.h / 2.;
        let end = r.x + r.w - 20.;
        let mut hot = false;
        if stage == Stage::Ready && !s.lag_busy() {
            let zone = rect(r.x + 7., r.y + 3., r.w - 14., r.h - 6.);
            hot = self.target(zone, Command::LagToggle(item.key()));
            c.tint(zone, 11., colors.dim, self.glow(zone, hot) * 0.55);
        }
        let (glyph, tone) = match (stage, item) {
            (Stage::Applied, _) => (CHECK, colors.accent),
            (Stage::Already, _) => (CHECK, colors.muted),
            (Stage::Missing, _) => (INFO, colors.muted),
            (Stage::Ready, Item::Windows(option)) => {
                let (glyph, tone, _) = optimize::look(colors, option.setting);
                (glyph, tone)
            }
            (Stage::Ready, Item::Driver(row)) => turbo::risk_look(colors, row.tweak.risk),
        };
        let off = stage == Stage::Ready && !on;
        let look = (glyph, if off { colors.muted } else { tone });
        self.lag_words(r, look, item.title(), &item.note(), item.detail());
        let undo = Command::LagReview {
            undo: true,
            only: Some(item.key()),
        };
        let state = match stage {
            Stage::Ready => return self.switch(end, mid, on, hot),
            Stage::Applied if !s.lag_busy() => {
                return self.button(
                    rect(end - 92., mid - 16., 98., 32.),
                    "Deshacer",
                    Ghost,
                    undo,
                );
            }
            Stage::Applied | Stage::Already => "Ya está así",
            Stage::Missing => "No disponible aquí",
        };
        self.lag_state(r, state);
    }
    /// Lo que falta por hacer en el programa de otra gráfica.
    fn lag_tip(&self, r: Rect) {
        if let Some(tip) = self.state.lag_tip() {
            let look = (INFO, self.c.colors.cyan);
            self.lag_words(r, look, tip.title, "Recomendado", tip.detail);
            self.lag_state(r, "Se activa a mano");
        }
    }
    /// Parte izquierda de una fila: icono, nombre, valor y para qué sirve.
    fn lag_words(
        &self,
        r: Rect,
        (glyph, tone): (&str, u32),
        title: &str,
        note: &str,
        detail: &str,
    ) {
        let c = self.c;
        let colors = c.colors;
        let mid = r.y + r.h / 2.;
        let tile = rect(r.x + 18., mid - 16., 32., 32.);
        c.tint(tile, 10., tone, 0.13);
        c.icon(tile.x + 16., mid, glyph, 15, tone);
        let left = tile.x + 45.;
        let width = r.x + r.w - 20. - SIDE - left;
        let wide = c.measure(&tr(title), 15, Bold);
        c.text(
            rect(left, mid - 20., wide.min(width) + 2., 21.),
            title,
            15,
            colors.text,
            Bold,
            Left,
        );
        self.chip(left + wide + 10., mid - 20., left + width, note, tone);
        c.text(
            rect(left, mid + 1., width, 19.),
            detail,
            13,
            colors.sub,
            Normal,
            Left,
        );
    }
    /// Parte derecha de una fila que no ofrece nada que pulsar.
    fn lag_state(&self, r: Rect, text: &str) {
        self.c.text(
            rect(r.x + r.w - 20. - SIDE, r.y, SIDE, r.h),
            text,
            13,
            self.c.colors.muted,
            Bold,
            Right,
        );
    }

    fn mouse_cover(&mut self, r: Rect) {
        let phase = self.state.lag.mouse.phase;
        let (title, text) = mouse_words(phase);
        self.cover_words(r, title, &text, art::MIST);
        let rate = match phase {
            Phase::Running(rate, _) => rate,
            Phase::Done(speed) => speed.0 as f32,
            _ => 0.,
        };
        let value = if rate > 0. {
            format!("{rate:.0}")
        } else {
            "—".into()
        };
        self.cover_dial(r, dial(rate), &value, "Hz");
        if let Phase::Running(_, share) = phase {
            return self.cover_progress(r, share, Command::MouseTest);
        }
        let label = if phase == Phase::Idle {
            "Empezar"
        } else {
            "Repetir"
        };
        let button = rect(r.x + 26., r.y + ACTIONS, 152., 37.);
        self.cover_button(button, label, Command::MouseTest);
    }
    /// Botón para detener una prueba y la parte que lleva hecha.
    pub(super) fn cover_progress(&mut self, r: Rect, share: f32, stop: Command) {
        let c = self.c;
        let (x, row) = (r.x + 26., r.y + ACTIONS);
        let button = rect(x, row, 116., 37.);
        self.glass(button, stop);
        c.text(button.label(), "Detener", 14, WHITE, Bold, Center);
        let bar = rect(button.x + button.w + 18., row + 15., 250., 8.);
        c.tint(bar, 4., WHITE, 0.18);
        let filled = c.motion.ease(("test-bar", self.state.lag.tab), share, SOFT) * bar.w;
        if filled > 1. {
            c.fill(rect(bar.x, bar.y, filled.max(8.), 8.), 4., WHITE);
        }
    }
    /// Lo que tarda en avisar cada tipo de mouse, con el tuyo marcado.
    fn mouse_table(&mut self, r: Rect) {
        let c = self.c;
        let colors = c.colors;
        c.panel(r);
        c.text(
            rect(r.x + 20., r.y + 9., r.w - 40., 34.),
            "Cuánto tarda cada mouse en avisar",
            15,
            colors.text,
            Bold,
            Left,
        );
        let height = ((r.h - 58.) / STANDARD.len() as f32).min(54.);
        let slowest = Speed(STANDARD[0]).delay();
        for (i, rate) in STANDARD.into_iter().enumerate() {
            let speed = Speed(rate);
            let mine = self.state.lag.mouse.phase == Phase::Done(speed);
            let row = rect(r.x + 8., r.y + 48. + i as f32 * height, r.w - 16., height);
            if mine {
                c.gradient(
                    row,
                    12.,
                    (row.x, row.y),
                    (row.x + row.w, row.y),
                    &[(0., BRAND.0, 0.2), (1., BRAND.1, 0.07)],
                );
            }
            let (ink, face) = if mine {
                (colors.accent, Bold)
            } else {
                (colors.text, Normal)
            };
            c.text(
                rect(row.x + 14., row.y, 76., height),
                &format!("{rate} Hz"),
                14,
                ink,
                face,
                Left,
            );
            let end = row.x + row.w - 14.;
            c.text(
                rect(end - 62., row.y, 62., height),
                &ms(speed.delay()),
                14,
                ink,
                face,
                Right,
            );
            let track = rect(
                row.x + 92.,
                row.y + height / 2. - 4.,
                end - 72. - row.x - 92.,
                8.,
            );
            c.fill(track, 4., colors.track);
            let filled = (track.w * speed.delay() / slowest).max(8.);
            c.gradient(
                rect(track.x, track.y, filled, 8.),
                4.,
                (track.x, 0.),
                (track.x + track.w, 0.),
                &[(0., 0x3fa9ff, 1.), (1., 0xe0479b, 1.)],
            );
        }
    }
    /// Lo que añade la pantalla y lo que solo se puede arreglar a mano.
    fn screen_card(&mut self, r: Rect) {
        let c = self.c;
        let colors = c.colors;
        let facts = self.state.boost.facts.as_ref();
        c.panel(r);
        let x = r.x + 20.;
        let width = r.w - 40.;
        c.text(
            rect(x, r.y + 9., width, 34.),
            "Tu pantalla",
            15,
            colors.text,
            Bold,
            Left,
        );
        let now = facts.and_then(|f| f.screen).map(|(_, _, hz)| hz);
        let (value, note) = match now {
            Some(hz) => (
                format!("{hz} Hz"),
                format!("Una imagen nueva cada {}", ms(Speed(hz).delay())),
            ),
            None => ("—".into(), "Buscando mejoras para este equipo…".into()),
        };
        let big = c.measure(&crate::i18n::tr(&value), 30, Heavy);
        c.text(
            rect(x, r.y + 44., big + 4., 40.),
            &value,
            30,
            colors.accent,
            Heavy,
            Left,
        );
        c.text(
            rect(x + big + 14., r.y + 50., width - big - 14., 32.),
            &note,
            13,
            colors.sub,
            Wrap,
            Left,
        );
        let mut y = r.y + 98.;
        let slow = |h: &Hint| h.kind == Kind::Refresh && h.level == Urgency::Suggest;
        let hint = facts.and_then(|f| f.hints().into_iter().find(slow));
        if let Some(hint) = hint
            && let Some((label, act)) = hint.action
        {
            let note = rect(r.x + 12., y - 4., r.w - 24., 64.);
            c.tint(note, 12., colors.orange, 0.1);
            c.text(
                rect(note.x + 12., note.y + 4., note.w - 116., 56.),
                &hint.detail,
                12,
                colors.text,
                Wrap,
                Left,
            );
            let open = rect(note.x + note.w - 94., note.y + 15., 84., 34.);
            self.button(open, label, Soft, Command::Advise(act));
            y += 72.;
        }
        let tips = [
            (
                PC,
                colors.purple,
                "Modo Juego de la pantalla",
                "Quita filtros de imagen que añaden retraso. Se activa en el menú del monitor o de la tele.",
            ),
            (
                MOUSE,
                colors.cyan,
                "Mouse directo al PC",
                "Sin hub ni alargador. Si es inalámbrico, usa su receptor y no Bluetooth.",
            ),
            (
                GAUGE,
                colors.accent,
                "FPS altos y estables",
                "Más FPS también es menos latencia. Empieza por Turbo y los gráficos de cada juego.",
            ),
        ];
        let step = ((r.y + r.h - 8. - y) / tips.len() as f32).min(92.);
        for (glyph, tone, title, text) in tips {
            if y + step > r.y + r.h || step < 56. {
                break;
            }
            let tile = rect(x, y + (step - 32.) / 2., 32., 32.);
            c.tint(tile, 10., tone, 0.13);
            c.icon(tile.x + 16., tile.y + 16., glyph, 15, tone);
            let (left, room) = (x + 44., width - 44.);
            let top = y + (step - 56.) / 2.;
            c.text(
                rect(left, top, room, 21.),
                title,
                14,
                colors.text,
                Bold,
                Left,
            );
            c.text(
                rect(left, top + 21., room, 35.),
                text,
                12,
                colors.sub,
                Wrap,
                Left,
            );
            y += step;
        }
    }

    fn sync_cover(&mut self, r: Rect) {
        let c = self.c;
        let s = self.state;
        let preset = s.lag_preset();
        let games = &s.lag.games;
        let pending = games.iter().filter(|g| g.pending(preset)).count();
        let plain = match (games.len(), pending) {
            (0, _) if s.lag_loading() => "Buscando juegos…".into(),
            (0, _) => "No hay juegos compatibles en este PC.".into(),
            (_, 0) => "Tus juegos compatibles ya responden lo antes posible.".into(),
            (_, 1) => {
                "1 juego puede responder antes. Antes de cambiarlo se guarda una copia.".into()
            }
            (_, n) => format!(
                "{n} juegos pueden responder antes. Antes de cambiarlos se guarda una copia."
            ),
        };
        let (text, ink) = self.cover_result(&plain);
        self.cover_words(r, "Reflex y V-Sync en tus juegos", text, ink);
        let done = games.len() - pending;
        let value = if games.is_empty() {
            "—".into()
        } else {
            format!("{done}/{}", games.len())
        };
        let share = done as f32 / games.len().max(1) as f32;
        self.cover_dial(r, share, &value, "listos");
        // Qué es cada cosa, para quien no conoce los nombres.
        let reflex = lag::nvidia(&s.turbo.rows).then_some("Reflex: el juego dibuja justo a tiempo");
        let mut x = r.x + 26.;
        for note in reflex.into_iter().chain(["V-Sync: hace esperar la imagen"]) {
            let width = c.measure(&tr(note), 12, Bold) + 26.;
            let pill = rect(x, r.y + ACTIONS + 5., width, 26.);
            c.tint(pill, 13., WHITE, 0.13);
            c.text(pill, note, 12, WHITE, Bold, Center);
            x += width + 9.;
        }
    }
    fn sync_list(&mut self, area: Rect) {
        let c = self.c;
        let colors = c.colors;
        let s = self.state;
        let games = &s.lag.games;
        if games.is_empty() {
            c.panel(area);
            if s.lag_loading() {
                return self.waiting_note(area, "Buscando juegos…");
            }
            let mid = area.y + area.h / 2.;
            c.icon(area.x + area.w / 2., mid - 46., GAME, 29, colors.accent);
            c.text(
                rect(area.x + 60., mid - 18., area.w - 120., 70.),
                "Funciona con Fortnite, Counter-Strike 2, Deadlock, Rainbow Six Siege, League of Legends, Minecraft, GTA V, FiveM, Rocket League y Apex Legends.",
                14,
                colors.sub,
                Wrap,
                Center,
            );
            return;
        }
        let shown = games.len().min(s.rows) as f32;
        let paged = games.len() > s.rows;
        let used = 2. * PAD + shown * GAME_ROW + if paged { PAGER } else { 0. };
        c.panel(rect(area.x, area.y, area.w, used));
        for (i, game) in games.iter().enumerate().skip(s.offset).take(s.rows) {
            let y = first_row() + (i - s.offset) as f32 * GAME_ROW;
            if i > s.offset {
                c.line(X + 20., y, X + self.w - 20., y, colors.line, 1.);
            }
            self.sync_row(y, i, game);
        }
        if paged {
            return self.pagination(area.y + used - PAGER + 1.);
        }
        let tip = rect(area.x, area.y + used + 11., area.w, 78.);
        if tip.y + tip.h <= area.y + area.h {
            self.advice_card(
                tip,
                INFO,
                "¿Falta un juego?",
                if lag::nvidia(&s.turbo.rows) {
                    "En sus opciones de vídeo, activa NVIDIA Reflex si aparece y desactiva la sincronización vertical."
                } else {
                    "En sus opciones de vídeo, desactiva la sincronización vertical."
                },
                None,
            );
        }
    }
    fn sync_row(&mut self, y: f32, index: usize, game: &Game) {
        let c = self.c;
        let colors = c.colors;
        let s = self.state;
        let preset = s.lag_preset();
        let tile = rect(X + 20., y + 13., 38., 38.);
        if !c.app_image(tile.inset(3.), self.logo_of(game)) {
            c.tint(tile, 12., colors.accent, 0.13);
            c.icon(tile.x + 19., tile.y + 19., GAME, 18, colors.accent);
        }
        let end = X + self.w - 20.;
        let button = rect(end - 118., y + 14., 118., 36.);
        let left = X + 72.;
        let limit = button.x - 14.;
        c.plain(
            rect(left, y + 8., limit - left, 23.),
            &game.name,
            15,
            colors.text,
            Bold,
            Left,
        );
        let mut x = left;
        for Fact {
            label,
            value,
            pending,
        } in game.facts(preset)
        {
            let tone = if pending {
                colors.orange
            } else {
                colors.accent
            };
            x = self.chip(x, y + 34., limit, &format!("{label} · {value}"), tone) + 7.;
        }
        if game.readonly {
            self.chip(x, y + 34., limit, "Archivo protegido", colors.muted);
        }
        let note = if game.damaged {
            "Revisa el respaldo del juego"
        } else if !game.available(preset) {
            "Ya está así"
        } else if s.lag_busy() {
            "Aplicando…"
        } else {
            let (label, style) = if game.saved() {
                ("Deshacer", Secondary)
            } else {
                ("Revisar", Soft)
            };
            return self.button(button, label, style, Command::LagGame(index));
        };
        c.text(button, note, 13, colors.muted, Wrap, Right);
    }
}

/// Avisos al final de la revisión.
fn notes(plan: &Plan) -> Vec<&'static str> {
    let session = Key::Windows(crate::optimize::Setting::Taskbar);
    [
        (
            !plan.undo,
            "Se guarda el valor actual para poder deshacerlo.",
        ),
        (
            plan.has(session),
            "La barra de tareas cambia al volver a iniciar sesión.",
        ),
        (
            plan.driver.is_some() && !elevate::elevated(),
            "Windows pedirá permiso de administrador.",
        ),
    ]
    .into_iter()
    .filter_map(|(applies, text)| applies.then_some(text))
    .collect()
}

impl View<'_> {
    /// Revisión de todos los cambios antes de confirmarlos de una vez.
    pub(super) fn lag_review(&mut self, plan: &Plan) {
        const LINE: f32 = 23.;
        const HEAD: f32 = 24.;
        let c = self.c;
        let colors = c.colors;
        let costs = if plan.undo { vec![] } else { plan.costs() };
        // Título de cada bloque, sus líneas, en cuántas columnas y su color.
        let blocks: Vec<_> = [
            ("En Windows", plan.in_windows(), 2, colors.accent),
            ("En la gráfica NVIDIA", plan.in_driver(), 2, colors.accent),
            ("Qué notarás", costs, 1, colors.orange),
        ]
        .into_iter()
        .filter(|(_, lines, ..)| !lines.is_empty())
        .collect();
        let notes = notes(plan);
        let tall =
            |lines: usize, columns: usize| HEAD + lines.div_ceil(columns) as f32 * LINE + 12.;
        let body: f32 = blocks
            .iter()
            .map(|(_, lines, columns, _)| tall(lines.len(), *columns))
            .sum();
        let height = 80. + body + notes.len() as f32 * 23. + 84.;
        let (x, y) = ((c.w - REVIEW) / 2., ((c.h - height) / 2.).max(8.));
        let r = rect(x, y, REVIEW, height);
        c.panel(r);
        c.halo(
            r,
            16.,
            (x + 60., y),
            (REVIEW * 0.6, 170.),
            (BRAND.0, if colors.dark { 0.3 } else { 0.12 }),
        );
        let tile = rect(x + 26., y + 20., 42., 42.);
        c.tint(tile, 13., colors.accent, 0.16);
        let glyph = if plan.undo { REFRESH } else { MOUSE };
        c.icon(tile.x + 21., tile.y + 21., glyph, 20, colors.accent);
        let title = match (plan.undo, plan.count()) {
            (false, _) => "Bajar la latencia".into(),
            (true, 1) => "Deshacer 1 ajuste".into(),
            (true, n) => format!("Deshacer {n} ajustes"),
        };
        c.text(
            rect(x + 82., y + 18., REVIEW - 110., 46.),
            &title,
            21,
            colors.text,
            Heavy,
            Left,
        );
        let inner = REVIEW - 56.;
        let mut at = y + 80.;
        for (head, lines, columns, tone) in &blocks {
            c.text(
                rect(x + 30., at, inner, HEAD),
                &format!("{head} · {}", lines.len()),
                12,
                *tone,
                Bold,
                Left,
            );
            let width = inner / *columns as f32;
            for (i, line) in lines.iter().enumerate() {
                let left = x + 30. + (i % columns) as f32 * width;
                let top = at + HEAD + (i / columns) as f32 * LINE;
                c.dot(left + 4., top + LINE / 2., 2.5, *tone);
                c.text(
                    rect(left + 15., top, width - 20., LINE),
                    line,
                    14,
                    colors.text,
                    Normal,
                    Left,
                );
            }
            at += tall(lines.len(), *columns);
        }
        for note in &notes {
            c.icon(x + 36., at + 11., INFO, 13, colors.muted);
            c.text(
                rect(x + 52., at, inner - 22., 23.),
                note,
                13,
                colors.sub,
                Normal,
                Left,
            );
            at += 23.;
        }
        let row = y + height - 62.;
        self.button(
            rect(x + REVIEW - 336., row, 130., 42.),
            "Cancelar",
            Secondary,
            Command::Cancel,
        );
        let label = if plan.undo {
            "Deshacer"
        } else {
            "Aplicar cambios"
        };
        self.button(
            rect(x + REVIEW - 194., row, 168., 42.),
            label,
            Primary,
            Command::Confirm,
        );
    }
    /// Revisión de Reflex y V-Sync en el archivo de un juego.
    pub(super) fn lag_game_review(&mut self, game: &Game) {
        let info = if game.conflict {
            "Hay cambios posteriores. Si confirmas, se sustituirán los valores de la lista por los del respaldo."
        } else if game.saved() {
            "Se restaurarán solo estos valores. El resto de tu configuración se conserva."
        } else if game.readonly {
            "El archivo está protegido. Se desbloquea un momento, se cambian solo estos valores y se vuelve a proteger. Cierra el juego antes de continuar."
        } else {
            "Solo se cambian estos valores y se guarda una copia para deshacerlo. Cierra el juego antes de continuar."
        };
        let title = if game.saved() {
            "Deshacer en este juego"
        } else {
            "Menos latencia en este juego"
        };
        self.game_review(
            game,
            &graphics::Sheet {
                preset: self.state.lag_preset(),
                title,
                info,
                confirm: if game.saved() {
                    "Deshacer"
                } else {
                    "Aplicar cambios"
                },
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delays_are_short_and_exact() {
        let text = |hz| ms(Speed(hz).delay());
        assert_eq!(
            STANDARD.map(text),
            [
                "8 ms", "4 ms", "2 ms", "1 ms", "0.5 ms", "0.25 ms", "0.12 ms"
            ]
        );
        assert_eq!([text(60), text(165)], ["16.7 ms", "6.1 ms"]);
    }

    #[test]
    fn the_dial_doubles_with_each_mark() {
        for (i, rate) in STANDARD.into_iter().enumerate() {
            assert!((dial(rate as f32) - (i + 1) as f32 / 7.).abs() < 0.001);
        }
        assert_eq!(dial(0.), 0.);
    }

    /// Las filas llenan el panel y ninguna se sale, sea cual sea la ventana.
    #[test]
    fn rows_always_fit() {
        let mut s = State::new();
        s.lag = crate::lag::Lag::sample();
        s.turbo = crate::turbo::Turbo::sample();
        s.page = Page::Lag;
        for tab in [Tab::System, Tab::Games] {
            s.lag.tab = tab;
            for height in (674..1400).step_by(7).map(|h| h as f32) {
                let row = row_height(&s, height);
                let free = height - first_row() - reserved(&s, height);
                let rows = (free / row).floor().max(1.) as usize;
                assert!(first_row() + rows as f32 * row <= height - EDGE);
                assert!(rows >= s.total() || reserved(&s, height) > EDGE + PAGER);
            }
        }
    }
}
