//! Diálogos locales para navegar y consultar las muestras del monitor.
use super::*;
use crate::{
    i18n::{decimal, percent},
    launcher::{Destination, Finder, VISIBLE},
    monitor::Metric,
};

pub(super) fn accent(colors: &Palette, metric: Metric) -> u32 {
    match metric {
        Metric::Cpu => colors.accent,
        Metric::Ram => colors.purple,
        Metric::Gpu => colors.pink,
    }
}
fn glyph(route: Destination) -> &'static str {
    use Destination::*;
    match route {
        Drives => DISK,
        Graph(_) => PULSE,
        Files => CLEAN,
        Options(_) | Quick => BOOST,
        Review => CLOCK,
        Connection => GLOBE,
        Spare => CLEAN,
        Page(p) => match p {
            crate::state::Page::Home => HOME,
            crate::state::Page::Fps | crate::state::Page::Library => GAME,
            crate::state::Page::Processes => PULSE,
            crate::state::Page::Programs => UNINSTALL,
            crate::state::Page::Settings => SETTINGS,
            crate::state::Page::History => CLOCK,
            crate::state::Page::Turbo => ROCKET,
            crate::state::Page::Lag => MOUSE,
            crate::state::Page::Meter => GAUGE,
            _ => PC,
        },
    }
}

impl View<'_> {
    pub(super) fn search_button(&mut self, end: f32) {
        let colors = self.c.colors;
        let c = self.c;
        let w = (self.w - 472.).clamp(205., 304.);
        let r = rect(end - w, 23., w, 38.);
        let hot = self.target(r, Command::Find);
        let lift = self.glow(r, hot);
        c.fill(r, 12., mix(colors.card, colors.dim, lift * 0.6));
        c.rim(r, 12.);
        c.icon(
            r.x + 20.,
            r.y + 19.,
            SEARCH,
            15,
            if hot { colors.accent } else { colors.sub },
        );
        c.text(
            rect(r.x + 39., r.y, w - 108., r.h),
            "Buscar…",
            14,
            colors.sub,
            Normal,
            Left,
        );
        c.fill(rect(end - 63., r.y + 7., 54., 24.), 6., colors.dim);
        c.text(
            rect(end - 63., r.y + 7., 54., 24.),
            "Ctrl K",
            12,
            colors.sub,
            Bold,
            Center,
        );
    }
    pub(super) fn search(&mut self, finder: &Finder) {
        let colors = self.c.colors;
        let c = self.c;
        let r = rect((c.w - 590.) * 0.5, (c.h - 464.) * 0.5, 590., 464.);
        c.panel(r);
        let x = r.x + 18.;
        let y = r.y + 14.;
        c.icon(x + 18., y + 22., SEARCH, 21, colors.accent);
        let box_text = rect(x + 45., y, r.w - 162., 43.);
        if finder.text.is_empty() {
            c.text(
                box_text,
                "Buscar en AdolfCleanner",
                19,
                colors.muted,
                Normal,
                Left,
            );
        } else {
            let width = c.layout_width(&finder.text, 19, Bold);
            c.clip(box_text, || {
                c.plain(
                    rect(
                        box_text.x - (width - box_text.w + 5.).max(0.),
                        y,
                        width + 10.,
                        43.,
                    ),
                    &finder.text,
                    19,
                    colors.text,
                    Bold,
                    Left,
                );
            });
            let caret = box_text.x + (width + 1.).min(box_text.w - 2.);
            c.fill(rect(caret, y + 11., 1.5, 23.), 1., colors.accent);
        }
        self.button(
            rect(x + 500., y + 6., 53., 32.),
            "Esc",
            Secondary,
            Command::Cancel,
        );
        c.line(x, y + 53., x + 554., y + 53., colors.line, 1.);
        if finder.results.is_empty() {
            c.icon(x + 277., y + 180., SEARCH, 26, colors.muted);
            c.text(
                rect(x, y + 207., 554., 50.),
                "No hay resultados. Prueba con otra palabra.",
                16,
                colors.sub,
                Bold,
                Center,
            );
        }
        for (i, route) in finder
            .results
            .iter()
            .copied()
            .enumerate()
            .skip(finder.top)
            .take(VISIBLE)
        {
            let row = rect(x, y + 65. + (i - finder.top) as f32 * 53., 554., 49.);
            let hot = self.target(row, Command::Route(route));
            let selected = i == finder.index;
            if selected || hot {
                c.fill(row, 10., if selected { colors.active } else { colors.dim });
            }
            c.icon(
                x + 24.,
                row.y + 24.,
                glyph(route),
                17,
                if selected { colors.accent } else { colors.sub },
            );
            c.text(
                rect(x + 47., row.y, 293., 49.),
                route.label(),
                15,
                if selected { colors.accent } else { colors.text },
                Bold,
                Left,
            );
            c.text(
                rect(x + 345., row.y, 162., 49.),
                route.section(),
                13,
                colors.sub,
                Normal,
                Right,
            );
            c.icon(
                x + 530.,
                row.y + 24.,
                if selected { ARROW } else { RIGHT },
                12,
                if selected {
                    colors.accent
                } else {
                    colors.muted
                },
            );
        }
        c.line(x, y + 393., x + 554., y + 393., colors.line, 1.);
        c.text(
            rect(x + 8., y + 399., 495., 36.),
            "↑ ↓  Moverse     Enter  Abrir     Esc  Cerrar",
            13,
            colors.sub,
            Normal,
            Left,
        );
        c.plain(
            rect(x + 470., y + 399., 78., 36.),
            &format!(
                "{} / {}",
                if finder.results.is_empty() {
                    0
                } else {
                    finder.index + 1
                },
                finder.results.len()
            ),
            13,
            colors.muted,
            Bold,
            Right,
        );
    }
    pub(super) fn metric_details(&mut self, metric: Metric, limit: usize) {
        let colors = self.c.colors;
        let c = self.c;
        let m = &self.state.monitor;
        let x = (c.w - 678.) / 2.;
        let y = (c.h - 464.) / 2.;
        let col = accent(colors, metric);
        c.panel(rect(x, y, 678., 464.));
        c.text(
            rect(x + 27., y + 16., 540., 42.),
            "Monitor de rendimiento",
            22,
            colors.text,
            Heavy,
            Left,
        );
        self.icon_button(
            rect(x + 617., y + 19., 35., 35.),
            "\u{e711}",
            Command::Cancel,
        );
        for (i, t) in [Metric::Cpu, Metric::Ram, Metric::Gpu]
            .into_iter()
            .enumerate()
        {
            let r = rect(x + 27. + i as f32 * 140., y + 73., 132., 35.);
            let hot = self.target(r, Command::Graph(t));
            if t == metric {
                c.tint(r, 9., col, 0.14);
            } else if hot {
                c.fill(r, 9., colors.dim);
            }
            c.text(
                r,
                t.label(),
                14,
                if t == metric { col } else { colors.sub },
                Bold,
                Center,
            );
        }
        for (i, n) in [15, 30, 60].into_iter().enumerate() {
            let r = rect(x + 500. + i as f32 * 52., y + 73., 46., 35.);
            let hot = self.target(r, Command::WindowSize(n));
            if n == limit || hot {
                c.fill(r, 9., if n == limit { colors.track } else { colors.dim });
            }
            c.plain(
                r,
                &n.to_string(),
                14,
                if n == limit { colors.text } else { colors.sub },
                Bold,
                Center,
            );
        }
        let stats = metric.stats(m, limit);
        let values = [
            ("Ahora", metric.current(m)),
            ("Promedio", stats.map(|a| a.0)),
            ("Pico", stats.map(|a| a.1)),
        ];
        for (i, (title, value)) in values.into_iter().enumerate() {
            let left = x + 30. + i as f32 * 207.;
            if i > 0 {
                c.line(left - 18., y + 133., left - 18., y + 187., colors.line, 1.);
            }
            c.text(
                rect(left, y + 124., 160., 24.),
                title,
                14,
                colors.sub,
                Normal,
                Left,
            );
            let s = value
                .map(|v| percent(decimal(v, 1)))
                .unwrap_or_else(|| "—".into());
            c.plain(
                rect(left, y + 146., 180., 44.),
                &s,
                31,
                if i == 0 { col } else { colors.text },
                Bold,
                Left,
            );
        }
        let r = rect(x + 76., y + 221., 568., 161.);
        let readings = metric.readings(m);
        let n = limit.min(readings.len());
        for i in 0..=4 {
            let cy = r.y + r.h * (4 - i) as f32 / 4.;
            c.line(r.x, cy, r.x + r.w, cy, colors.line, 1.);
            c.plain(
                rect(x + 10., cy - 11., 52., 22.),
                &percent(i * 25),
                12,
                colors.muted,
                Normal,
                Right,
            );
        }
        if n >= 2 {
            let points: Vec<_> = readings
                .iter()
                .skip(readings.len() - n)
                .enumerate()
                .map(|(i, v)| {
                    (
                        r.x + i as f32 * r.w / (n - 1) as f32,
                        r.y + r.h - r.h * v.clamp(0., 100.) / 100.,
                    )
                })
                .collect();
            c.area(&points, r.y + r.h, col, 0.32);
            c.polyline(&points, col, 2.4);
            let hover = r.contains(self.pointer);
            let idx = if hover {
                (((self.pointer.0 - r.x) / r.w * (n - 1) as f32).round() as usize).min(n - 1)
            } else {
                n - 1
            };
            let (px, py) = points[idx];
            if hover {
                c.line(px, r.y, px, r.y + r.h, 0x677aa0, 1.);
                let t = rect(
                    (px - 40.).clamp(r.x, r.x + r.w - 80.),
                    (py - 43.).max(r.y - 25.),
                    80.,
                    29.,
                );
                c.fill(t, 8., col);
                c.plain(
                    t,
                    &percent(decimal(readings[readings.len() - n + idx], 1)),
                    14,
                    colors.on_accent,
                    Bold,
                    Center,
                );
            }
            c.tint(rect(px - 9., py - 9., 18., 18.), 9., col, 0.17);
            c.dot(px, py, 4., col);
            c.dot(px, py, 1.6, colors.on_accent);
        } else {
            c.text(r, "Tomando muestras…", 15, colors.sub, Normal, Center);
        }
        c.text(
            rect(x + 28., y + 405., 490., 36.),
            "Lecturas recientes · Más reciente a la derecha",
            13,
            colors.sub,
            Normal,
            Left,
        );
        c.plain(
            rect(x + 510., y + 405., 140., 36.),
            &format!("{n} / {limit}"),
            13,
            col,
            Bold,
            Right,
        );
    }
}
