//! Página Medidor: elegir una app, volver al juego y ver sus FPS reales, qué
//! los frena y qué cambió frente a la medición anterior.
use super::*;
use crate::{
    i18n::{percent, tr},
    meter::{
        Meter, Phase, Report, Stats,
        records::{Comparison, Game, Verdict},
        setup::Change,
    },
    process::App,
};

const TOPH: f32 = 188.;
/// Tarjetas de abajo.
const BODY: f32 = TOP + TOPH + 16.;
const HEAD: f32 = 52.;
pub(super) const FIRST: f32 = BODY + HEAD;
pub(super) const ROW: f32 = 48.;
pub(super) const RESERVED: f32 = 36.;
const RESULT: f32 = 99.;

impl View<'_> {
    pub(super) fn meter(&mut self) {
        let area = rect(X, TOP, self.w, TOPH);
        self.c.aurora(area);
        let meter = &self.state.meter;
        match (meter.phase, &meter.report) {
            (Phase::Idle, Some(report)) => self.meter_report(area, report),
            (Phase::Idle, None) => self.meter_guide(area),
            _ => self.meter_live(area),
        }
        let left = (self.w * 0.5).floor();
        let height = self.c.h - BODY - 24.;
        self.meter_apps(rect(X, BODY, left, height));
        let x = X + left + 16.;
        self.meter_games(rect(x, BODY, self.w - left - 16., height));
    }

    /// Velocímetro con la cifra dentro. Se llena según la tasa de la pantalla.
    fn speed(&self, area: Rect, stats: Option<Stats>) {
        let c = self.c;
        let at = (area.x + area.w - 116., area.y + 104.);
        let top = self
            .state
            .boost
            .screen
            .as_ref()
            .map_or(144., |s| s.mode.hz as f32)
            .max(60.);
        let average = stats.map_or(0., |s| s.average);
        let shown = c.motion.follow("fps", average, SOFT, 0.5);
        c.gauge(at, 84., shown / top);
        let text = if stats.is_some() {
            format!("{shown:.0}")
        } else {
            "—".into()
        };
        c.plain(
            rect(at.0 - 60., at.1 - 32., 120., 50.),
            &text,
            40,
            WHITE,
            Bold,
            Center,
        );
        c.plain(
            rect(at.0 - 40., at.1 + 16., 80., 20.),
            "FPS",
            13,
            art::MIST,
            Bold,
            Center,
        );
    }

    fn meter_guide(&mut self, area: Rect) {
        let c = self.c;
        self.speed(area, None);
        let x = area.x + 28.;
        let room = area.w - 270.;
        c.text(
            rect(x, area.y + 22., room, 42.),
            "Mide tus FPS de verdad",
            26,
            WHITE,
            Heavy,
            Left,
        );
        let steps = [
            "Abre el juego y pulsa Medir en la lista.",
            "Vuelve al juego y juega 30 segundos con normalidad.",
            "Cambia un ajuste y repítelo. Verás cuánto ganas con él.",
        ];
        for (i, step) in steps.into_iter().enumerate() {
            let y = area.y + 74. + i as f32 * 28.;
            let badge = rect(x, y + 1., 20., 20.);
            c.tint(badge, 10., WHITE, 0.18);
            c.plain(badge, &(i + 1).to_string(), 11, WHITE, Bold, Center);
            c.text(
                rect(x + 30., y - 2., room - 30., 26.),
                step,
                14,
                art::MIST,
                Normal,
                Left,
            );
        }
        let (ok, message) = self.state.meter.feedback.as_ref().map_or(
            (
                true,
                "Cuenta los fotogramas desde Windows. No toca el juego.",
            ),
            |(ok, text)| (*ok, text.as_str()),
        );
        let ink = if ok { art::MIST } else { DARK.orange };
        c.icon(
            x + 9.,
            area.y + 167.,
            if ok { SHIELD } else { INFO },
            13,
            ink,
        );
        c.text(
            rect(x + 30., area.y + 156., room - 30., 22.),
            message,
            12,
            ink,
            Normal,
            Left,
        );
    }

    fn meter_live(&mut self, area: Rect) {
        let c = self.c;
        let meter = &self.state.meter;
        let recording = meter.phase == Phase::Recording;
        self.speed(area, meter.live.filter(|_| recording));
        let x = area.x + 28.;
        let room = area.w - 270.;
        let name = meter.target.as_ref().map_or("", |t| t.name.as_str());
        let (title, detail) = match meter.phase {
            Phase::Starting => (
                "Preparando el medidor…".to_string(),
                "Si Windows pide permiso, acéptalo: lo necesita para contar fotogramas."
                    .to_string(),
            ),
            Phase::Waiting(_) => (
                "Vuelve al juego".into(),
                "La medición empieza sola cuando el juego esté delante.".into(),
            ),
            _ if meter.session() => (
                "Midiendo la partida".into(),
                "El resumen aparecerá al terminar el Perfil FPS.".into(),
            ),
            _ => (
                "Midiendo…".into(),
                format!("Sigue jugando. Quedan {} segundos.", meter.left()),
            ),
        };
        c.text(
            rect(x, area.y + 18., room, 40.),
            &title,
            25,
            WHITE,
            Heavy,
            Left,
        );
        c.plain(
            rect(x, area.y + 54., room, 24.),
            name,
            15,
            WHITE,
            Bold,
            Left,
        );
        c.text(
            rect(x, area.y + 78., room, 24.),
            &detail,
            13,
            art::MIST,
            Normal,
            Left,
        );
        if recording {
            let line = rect(x, area.y + 108., room - 130., 58.);
            self.fps_line(line, &meter.line());
            if !meter.session() {
                let bar = rect(x, area.y + 174., room, 4.);
                c.tint(bar, 2., WHITE, 0.16);
                let share = c.motion.follow("measure", meter.progress(), SOFT, 0.002);
                c.tint(rect(x, bar.y, (bar.w * share).max(4.), 4.), 2., WHITE, 0.95);
            }
        }
        let button = rect(x + room - 116., area.y + 116., 116., 40.);
        self.glass(button, Command::StopMeter);
        let label = if recording { "Detener" } else { "Cancelar" };
        c.text(button.label(), label, 14, WHITE, Bold, Center);
    }

    fn meter_report(&mut self, area: Rect, report: &Report) {
        let c = self.c;
        self.speed(area, Some(report.stats));
        let x = area.x + 28.;
        let room = area.w - 270.;
        c.plain(
            rect(x, area.y + 12., room, 38.),
            &report.name,
            24,
            WHITE,
            Heavy,
            Left,
        );
        let mode = if report.setup.boosted {
            "Con el Perfil FPS"
        } else {
            "Sin el Perfil FPS"
        };
        c.text(
            rect(x, area.y + 49., 190., 20.),
            mode,
            13,
            art::MIST,
            Bold,
            Left,
        );
        self.fps_line(rect(x, area.y + 74., room, 40.), &report.line);
        let facts = [
            ("Media", format!("{:.0} FPS", report.stats.average)),
            ("1 % más lento", format!("{:.0} FPS", report.stats.low)),
            ("Tirones", report.stats.stutters.to_string()),
        ];
        let mut left = x;
        for (label, value) in facts {
            c.text(
                rect(left, area.y + 119., 104., 16.),
                label,
                11,
                art::MIST,
                Normal,
                Left,
            );
            c.plain(
                rect(left, area.y + 133., 104., 21.),
                &value,
                15,
                WHITE,
                Bold,
                Left,
            );
            left += 108.;
        }
        if let Some(gain) = report.gain() {
            let other = format!("{gain:+} % frente a antes");
            let width = c.measure(&tr(&other), 13, Bold) + 26.;
            let r = rect(x + room - width, area.y + 124., width, 28.);
            c.tint(r, 14., WHITE, 0.16);
            c.edge(r.inset(0.5), 13.5, WHITE, (0.4, 0.15));
            c.text(r, &other, 13, WHITE, Bold, Center);
        }
        // Qué frena el juego y qué hacer con ello.
        let advice = report.advice();
        let advice = advice
            .as_deref()
            .unwrap_or("Repite la medición sin cambiar nada para afinar la media.");
        c.icon(x + 8., area.y + 171., PULSE, 13, art::MIST);
        let line = rect(x + 24., area.y + 160., room - 24., 22.);
        c.text(line, advice, 13, WHITE, Normal, Left);
    }

    /// FPS a lo largo del tiempo, a la escala de su propio máximo.
    pub(super) fn fps_line(&self, r: Rect, series: &[f32]) {
        let c = self.c;
        let top = series.iter().copied().fold(1., f32::max) * 1.08;
        if series.len() < 2 {
            return;
        }
        let step = r.w / (series.len() - 1) as f32;
        let points: Vec<_> = series
            .iter()
            .enumerate()
            .map(|(i, v)| (r.x + i as f32 * step, r.y + r.h * (1. - v / top)))
            .collect();
        c.area(&points, r.y + r.h, 0x7fe3ff, 0.38);
        c.polyline(&points, 0x9fecff, 2.);
    }

    fn meter_apps(&mut self, r: Rect) {
        let c = self.c;
        let colors = c.colors;
        let s = self.state;
        c.panel(r);
        c.text(
            rect(r.x + 20., r.y + 6., 170., 42.),
            "Apps abiertas",
            16,
            colors.text,
            Bold,
            Left,
        );
        let apps = s.measurable();
        if apps.is_empty() {
            c.text(
                rect(r.x + 20., r.y + HEAD, r.w - 40., 60.),
                "Abre un juego y aparecerá aquí.",
                14,
                colors.muted,
                Wrap,
                Left,
            );
        }
        let shown = (s.offset + s.rows).min(apps.len());
        let end = r.x + r.w - 16.;
        if apps.len() > s.rows {
            c.text(
                rect(end - 182., r.y + 9., 104., 36.),
                &format!("{} – {} de {}", s.offset + 1, shown, apps.len()),
                12,
                colors.muted,
                Normal,
                Right,
            );
            let step = s.rows as i32;
            if s.offset > 0 {
                let back = rect(end - 68., r.y + 12., 30., 30.);
                self.icon_button(back, LEFT, Command::Step(-step));
            }
            if shown < apps.len() {
                let more = rect(end - 32., r.y + 12., 30., 30.);
                self.icon_button(more, RIGHT, Command::Step(step));
            }
        }
        for (i, app) in apps.into_iter().skip(s.offset).take(s.rows).enumerate() {
            self.meter_app(r, FIRST + i as f32 * ROW, app);
        }
    }
    fn meter_app(&mut self, r: Rect, y: f32, app: &App) {
        let c = self.c;
        let colors = c.colors;
        let s = self.state;
        let end = r.x + r.w - 16.;
        c.line(r.x + 20., y, end, y, colors.line, 1.);
        let mid = y + ROW / 2.;
        self.app_icon(r.x + 20., mid, &app.name, &app.path);
        let button = rect(end - 78., mid - 16., 78., 32.);
        let free = !s.meter.active();
        let right = if free { button.x - 10. } else { end };
        let left = r.x + 58.;
        c.plain(
            rect(left, y + 6., right - left, 20.),
            &s.title(app),
            14,
            colors.text,
            Bold,
            Left,
        );
        let line = if app.game {
            format!("Juego · {}", size(app.ram))
        } else {
            size(app.ram)
        };
        c.text(
            rect(left, y + 25., right - left, 18.),
            &line,
            12,
            if app.game {
                colors.accent
            } else {
                colors.muted
            },
            Normal,
            Left,
        );
        if free {
            let style = if app.game { Primary } else { Secondary };
            self.button(button, "Medir", style, Command::Measure(app.id));
        }
    }

    fn meter_games(&mut self, r: Rect) {
        let c = self.c;
        let colors = c.colors;
        c.panel(r);
        c.text(
            rect(r.x + 20., r.y + 6., r.w - 40., 42.),
            "Antes y ahora",
            16,
            colors.text,
            Bold,
            Left,
        );
        let games = &self.state.meter.games;
        if games.is_empty() {
            c.text(
                rect(r.x + 20., r.y + HEAD, r.w - 40., 62.),
                "Mide un juego, cambia un ajuste y vuelve a medirlo. Aquí verás qué cambió y cuánto ganaste.",
                14,
                colors.muted,
                Wrap,
                Left,
            );
            if self.state.prefs.mascot && r.h > 230. {
                c.adi_still(
                    r.x + r.w / 2.,
                    r.y + r.h - 34.,
                    1.05,
                    crate::mascot::Mood::Playing,
                );
            }
        }
        let rows = ((r.h - HEAD - 8.) / RESULT).floor().max(1.) as usize;
        // Todas las barras comparten escala para poder comparar juegos.
        let top = games
            .iter()
            .take(rows)
            .flat_map(|g| &g.records)
            .map(|record| record.stats.average)
            .fold(1., f32::max);
        for (i, game) in games.iter().take(rows).enumerate() {
            let y = r.y + HEAD + i as f32 * RESULT;
            self.meter_result(rect(r.x + 20., y, r.w - 40., RESULT), game, top);
        }
    }
    /// Un juego: sus FPS de ahora, los de antes y lo que cambió entre medias.
    fn meter_result(&self, r: Rect, game: &Game, top: f32) {
        let c = self.c;
        let colors = c.colors;
        c.line(r.x, r.y, r.x + r.w, r.y, colors.line, 1.);
        let compared = game.compare();
        let name = rect(r.x, r.y + 6., r.w - 80., 24.);
        c.plain(name, &game.name, 14, colors.text, Bold, Left);
        if let Some(compared) = &compared {
            let tone = self.verdict_tone(compared);
            let chip = rect(r.x + r.w - 64., r.y + 8., 64., 21.);
            c.tint(chip, 10.5, tone, 0.15);
            let gain = percent(format_args!("{:+}", compared.gain()));
            c.plain(chip, &gain, 13, tone, Bold, Center);
        }
        let now = compared.as_ref().map(|found| found.now);
        let now = now.or(game.records.first().map(|record| record.stats));
        let before = compared.as_ref().map(|found| found.before);
        for (i, (label, stats)) in [("Ahora", now), ("Antes", before)].into_iter().enumerate() {
            let y = r.y + 31. + i as f32 * 20.;
            self.meter_bar(rect(r.x, y, r.w, 20.), label, stats, top, i == 0);
        }
        self.meter_changes(r.x, r.y + 73., r.x + r.w, compared.as_ref());
    }
    /// El color dice si el cambio merece la pena.
    fn verdict_tone(&self, compared: &Comparison) -> u32 {
        let colors = self.c.colors;
        match compared.verdict() {
            Verdict::Better => colors.cyan,
            Verdict::Same => colors.muted,
            Verdict::Worse => colors.orange,
        }
    }
    fn meter_bar(&self, r: Rect, label: &str, stats: Option<Stats>, top: f32, latest: bool) {
        let c = self.c;
        let colors = c.colors;
        let word = rect(r.x, r.y, 52., 20.);
        c.text(word, label, 12, colors.sub, Normal, Left);
        let x = r.x + 56.;
        let room = r.w - 56. - 44.;
        let Some(stats) = stats else {
            let note = rect(x, r.y, room + 44., 20.);
            let text = "Cambia un ajuste y vuelve a medir";
            return c.text(note, text, 12, colors.muted, Normal, Left);
        };
        let track = rect(x, r.y + 6., room, 8.);
        c.fill(track, 4., colors.inset);
        let share = (stats.average / top).clamp(0.02, 1.);
        let bar = rect(x, track.y, room * share, 8.);
        if latest {
            let hues = [(0., 0x3f8cff, 1.), (1., 0x9a5cff, 1.)];
            c.gradient(bar, 4., (x, 0.), (x + room, 0.), &hues);
        } else {
            c.fill(bar, 4., colors.control);
        }
        let value = rect(x + room + 6., r.y, 38., 20.);
        let text = format!("{:.0}", stats.average);
        c.plain(value, &text, 13, colors.text, Bold, Right);
    }
    /// Lo que cambió entre las dos mediciones, en etiquetas. Las que no caben
    /// se resumen en un número.
    fn meter_changes(&self, x: f32, y: f32, end: f32, compared: Option<&Comparison>) {
        let colors = self.c.colors;
        let Some(compared) = compared else {
            return;
        };
        if compared.verdict() == Verdict::Same {
            self.chip(x, y, end, "Sin diferencia clara", colors.muted);
            return;
        }
        let mut at = x;
        for (i, change) in compared.changes.iter().enumerate() {
            let (text, tone) = match change {
                Change::On(title) => (format!("+ {}", tr(title)), colors.accent),
                Change::Off(title) => (format!("− {}", tr(title)), colors.orange),
                Change::Screen(mode) => (tr(mode).into_owned(), colors.cyan),
                Change::Driver(version) => {
                    let text = format!("Controlador {version}");
                    (tr(&text).into_owned(), colors.purple)
                }
                Change::Windows => (tr("Windows actualizado").into_owned(), colors.purple),
            };
            // Se deja sitio para decir cuántas faltan.
            let left = compared.changes.len() - i - 1;
            let limit = if left > 0 { end - 38. } else { end };
            let next = self.tag(at, y, limit, &text, tone);
            if next == at {
                self.tag(at, y, end, &format!("+{}", left + 1), colors.muted);
                return;
            }
            at = next + 5.;
        }
    }
}

impl Meter {
    /// Cifra en directo de la partida que acompaña al Perfil FPS.
    pub fn session_stats(&self) -> Option<Stats> {
        self.live.filter(|_| self.session())
    }
}
