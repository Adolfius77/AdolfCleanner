use super::*;
use crate::state::AppOrder;
use crate::{health, i18n::percent, launcher::Destination, monitor::Metric};

/// «13 / 32 GB»: la unidad se escribe una vez si coincide, para que quepa en
/// las tarjetas estrechas.
fn pair(used: u64, total: u64) -> String {
    let (a, b) = (size(used), size(total));
    match (a.rsplit_once(' '), b.rsplit_once(' ')) {
        (Some((n, u)), Some((_, v))) if u == v => format!("{n} / {b}"),
        _ => format!("{a} / {b}"),
    }
}

impl View<'_> {
    pub(super) fn overview(&mut self) {
        let c = self.c;
        let w = self.w;
        let hero_h = (c.h * 0.267).clamp(177., 220.).min(w * 0.246);
        let top = TOP + hero_h + 18.;
        let cover = rect(X, TOP, w, hero_h);
        self.cover(cover);
        self.mascot(cover);
        let gap = 16.;
        let cw = (w - 3. * gap) / 4.;
        let h = (c.h * 0.213).clamp(143., 172.);
        let cards = |i: f32| rect(X + (cw + gap) * i, top, cw, h);
        self.stat(cards(0.), Metric::Cpu, PULSE);
        self.stat(cards(1.), Metric::Ram, "\u{e964}");
        self.stat(cards(2.), Metric::Gpu, GAME);
        self.disk_stat(cards(3.));
        let y = top + h + 18.;
        let bh = c.h - y - 26.;
        let left = (w * 0.555).floor();
        self.apps_card(rect(X, y, left, bh));
        self.cleanup_card(rect(X + left + gap, y, w - left - gap, bh));
    }
    /// Portada: qué falta para ganar FPS y las acciones principales.
    fn cover(&mut self, r: Rect) {
        let c = self.c;
        let s = self.state;
        c.aurora(r);
        let (gx, scale) = mascot::spot(r);
        let at = (gx, r.y + r.h * 0.57);
        let score = s
            .health
            .map(|h| health::score(&health::parts(h, s.monitor.disk)) as f32);
        let share = c
            .motion
            .follow("gauge", score.unwrap_or(0.) / 100., SOFT, 0.004);
        c.gauge(at, 84. * scale, share);
        if !s.prefs.mascot {
            c.needle(at, 84. * scale, share);
        }
        let x = r.x + 28.;
        let y = r.y + (r.h - 140.) / 2.;
        let row = y + 95.;
        let (title, desc) = self.headline();
        let room = if s.prefs.mascot {
            mascot::bubble_start(r) - x - 10.
        } else {
            r.w * 0.55
        };
        c.text(rect(x, y - 3., room, 46.), &title, 29, WHITE, Heavy, Left);
        c.text(
            rect(x, y + 43., room, 40.),
            &desc,
            14,
            art::MIST,
            Wrap,
            Left,
        );
        if s.fps.active.is_some() {
            return self.cover_button(
                rect(x, row, 170., 44.),
                "Ver sesión",
                Command::Go(Page::Fps),
            );
        }
        if let Some(game) = s.game() {
            let undo = Command::Undo(game.app.id);
            return self.cover_button(rect(x, row, 170., 44.), "Desactivar", undo);
        }
        self.cover_button(
            rect(x, row, 136., 44.),
            "Subir FPS",
            Command::Go(Page::Turbo),
        );
        let mut left = x + 146.;
        if !s.tuning() {
            let button = rect(left, row, 132., 44.);
            self.glass(button, Command::QuickOptimize);
            c.text(button.label(), "Optimizar todo", 14, WHITE, Bold, Center);
            left += 142.;
        }
        self.health_badge(rect(left, row, 178., 44.));
    }
    /// Título y frase de la portada según lo que está pasando.
    fn headline(&self) -> (String, String) {
        let s = self.state;
        if s.fps.active.is_some() {
            let name = s.fps.active.as_ref().and_then(|run| run.game());
            let name = name.map(|g| s.title(&g.app)).unwrap_or_default();
            let line = s.meter.session_stats().map_or_else(
                || "Los ajustes se restauran al finalizar.".into(),
                |live| format!("{name} · {:.0} FPS ahora", live.average),
            );
            return ("Perfil FPS activo".into(), line);
        }
        if let Some(game) = s.game() {
            let line = format!("Dando prioridad a {}", s.title(&game.app));
            return ("Modo juego activo".into(), line);
        }
        let plan = s.plan();
        let left = plan.iter().filter(|step| !step.done).count();
        let line = match (plan.is_empty(), left) {
            (true, _) => "Buscando mejoras para este equipo…".into(),
            (_, 0) => "Tu plan está completo. Mide tus FPS para comprobarlo.".into(),
            (_, 1) => "Tu plan tiene 1 mejora pendiente para este equipo.".into(),
            (_, n) => format!("Tu plan tiene {n} mejoras pendientes para este equipo."),
        };
        ("Sube los FPS de tu PC".into(), line)
    }
    fn stat_header(&mut self, r: Rect, cmd: Command, icon: &str, title: &str, color: u32) {
        let colors = self.c.colors;
        let c = self.c;
        let hot = self.target(r, cmd);
        c.panel(r);
        let glow = self.glow(r, hot);
        // Cada tarjeta se ilumina con el color de su recurso.
        c.halo(
            r,
            16.,
            (r.x + r.w * 0.85, r.y),
            (r.w * 0.8, r.h * 0.75),
            (
                color,
                (0.09 + 0.09 * glow) * if colors.dark { 1. } else { 0.7 },
            ),
        );
        if glow > 0. {
            c.edge(r.inset(0.5), 15.5, color, (0.7 * glow, 0.35 * glow));
        }
        let x = r.x + 15.;
        c.tint(rect(x, r.y + 14., 29., 29.), 9., color, 0.14 + glow * 0.08);
        c.icon(x + 14.5, r.y + 28.5, icon, 16, color);
        c.text(
            rect(x + 38., r.y + 12., r.w - 62., 32.),
            title,
            14,
            colors.text,
            Bold,
            Left,
        );
        if r.w >= 192. {
            c.icon(
                r.x + r.w - 20. + glow * 1.5,
                r.y + 28.,
                RIGHT,
                11,
                mix(colors.muted, color, glow),
            );
        }
    }
    fn disk_stat(&mut self, r: Rect) {
        let colors = self.c.colors;
        let c = self.c;
        let m = &self.state.monitor;
        self.stat_header(
            r,
            Command::Route(Destination::Drives),
            DISK,
            &format!("Disco {}", m.drive),
            colors.cyan,
        );
        let x = r.x + 16.;
        let w = r.w - 32.;
        let free = m.disk.map(|d| size(d.free())).unwrap_or_else(|| "—".into());
        c.plain(
            rect(x, r.y + 45., w, 40.),
            &free,
            29,
            colors.text,
            Bold,
            Left,
        );
        if let Some(d) = m.disk {
            c.text(
                rect(x, r.y + 82., w, 21.),
                &format!("libres de {}", size(d.total)),
                13,
                colors.sub,
                Normal,
                Left,
            );
            let n = (w / 6.).floor();
            let filled = c.motion.drift("disk-bar", d.percent() * n / 100., SOFT);
            let height = ((r.h - 110.) * 0.52).min(28.);
            for i in 0..n as i32 {
                let col = mix(colors.track, colors.cyan, (filled - i as f32).clamp(0., 1.));
                c.fill(
                    rect(
                        x + i as f32 * w / n,
                        r.y + r.h - height - 15.,
                        w / n - 2.,
                        height,
                    ),
                    1.8,
                    col,
                );
            }
        }
    }
    fn stat(&mut self, r: Rect, metric: Metric, icon: &str) {
        let colors = self.c.colors;
        let c = self.c;
        let m = &self.state.monitor;
        let color = tools::accent(colors, metric);
        self.stat_header(r, Command::Graph(metric), icon, metric.label(), color);
        let x = r.x + 16.;
        let current = metric
            .current(m)
            .map(|v| c.motion.follow(("stat", metric), v, SOFT, 0.3));
        let number = current
            .map(|v| format!("{v:.0}"))
            .unwrap_or_else(|| "—".into());
        c.plain(
            rect(x, r.y + 44., 100., 40.),
            &number,
            32,
            colors.text,
            Bold,
            Left,
        );
        if let Some(v) = current {
            // La unidad, más pequeña, acompaña a la cifra.
            c.plain(
                rect(x + c.measure(&number, 32, Bold) + 3., r.y + 51., 24., 32.),
                "%",
                16,
                colors.muted,
                Bold,
                Left,
            );
            c.ring(r.x + r.w - 38., r.y + 71., 18., v, color);
        }
        let capacity = match metric {
            Metric::Ram => m.memory,
            Metric::Gpu => m.vram,
            Metric::Cpu => None,
        };
        if let Some(d) = capacity {
            let mut line = pair(d.used, d.total);
            if let Some(t) = m.gpu_temp.filter(|_| metric == Metric::Gpu) {
                line = format!("{line} · {t:.0} °C");
            }
            c.plain(
                rect(x, r.y + 82., r.w - 32., 21.),
                &line,
                12,
                colors.sub,
                Normal,
                Left,
            );
        } else if let Some((_, peak)) = metric.stats(m, 60) {
            c.text(
                rect(x, r.y + 82., r.w - 32., 21.),
                &format!("Pico de {peak:.0} %"),
                12,
                colors.sub,
                Normal,
                Left,
            );
        }
        let bottom = r.y + r.h - 15.;
        let graph_h = r.h - 122.;
        let graph_w = r.w - 32.;
        let series = metric.readings(m);
        c.line(x, bottom, x + graph_w, bottom, colors.line, 1.);
        if series.len() < 2 {
            c.text(
                rect(x, bottom - graph_h, graph_w, graph_h),
                "Tomando muestras…",
                12,
                colors.muted,
                Normal,
                Left,
            );
            return;
        }
        let n = series.len();
        let step = graph_w / (n - 1) as f32;
        let t = c.motion.pulse(("slide", metric, m.samples), 10.);
        // Tras cada lectura se interpola el extremo sin añadir muestras ficticias.
        let points: Vec<_> = series
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let value = if i + 1 == n {
                    series[n - 2] + (v - series[n - 2]) * t
                } else {
                    v
                };
                (
                    x + i as f32 * step,
                    bottom - value.clamp(0., 100.) * graph_h / 100.,
                )
            })
            .collect();
        c.area(&points, bottom, color, 0.36);
        c.polyline(&points, color, 2.);
        let (px, py) = points[n - 1];
        c.tint(rect(px - 6., py - 6., 12., 12.), 6., color, 0.22);
        c.dot(px, py, 3., color);
    }
    fn apps_card(&mut self, r: Rect) {
        let colors = self.c.colors;
        let c = self.c;
        let s = self.state;
        c.panel(r);
        let x = r.x + 21.;
        let y = r.y;
        c.text(
            rect(x, y + 12., r.w - 145., 35.),
            "Aplicaciones",
            18,
            colors.text,
            Bold,
            Left,
        );
        let more = rect(r.x + r.w - 115., y + 12., 101., 36.);
        let hot = self.target(more, Command::Go(Page::Processes));
        c.text(
            rect(more.x, more.y, 71., more.h),
            "Ver todas",
            13,
            self.tone(more, 1, if hot { colors.text } else { colors.accent }),
            Bold,
            Right,
        );
        let nudge = self.glow(more, hot) * 3.;
        c.icon(more.x + 86. + nudge, more.y + 18., RIGHT, 12, colors.accent);
        let mut apps: Vec<_> = s.apps.iter().collect();
        match s.app_order {
            AppOrder::Ram => apps.sort_unstable_by_key(|a| std::cmp::Reverse(a.ram)),
            AppOrder::Cpu => apps.sort_unstable_by(|a, b| {
                b.cpu
                    .unwrap_or(-1.)
                    .total_cmp(&a.cpu.unwrap_or(-1.))
                    .then(b.ram.cmp(&a.ram))
            }),
        }
        let rows = ((r.h - 82.) / 44.).floor().max(1.) as usize;
        if apps.is_empty() {
            c.text(
                rect(x, y + 58., r.w - 46., 60.),
                "Sin aplicaciones compatibles abiertas.",
                14,
                colors.muted,
                Wrap,
                Left,
            );
        }
        if !apps.is_empty() {
            c.text(
                rect(x, y + 48., 118., 25.),
                "NOMBRE",
                11,
                colors.muted,
                Bold,
                Left,
            );
            for (right, label, order) in [
                (r.x + r.w - 130., "CPU", AppOrder::Cpu),
                (r.x + r.w - 23., "RAM", AppOrder::Ram),
            ] {
                let hit = rect(right - 62., y + 48., 67., 25.);
                let hot = self.target(hit, Command::OrderBy(order));
                let active = s.app_order == order;
                let col = if active {
                    colors.accent
                } else if hot {
                    colors.text
                } else {
                    colors.muted
                };
                if hot {
                    c.fill(hit, 6., colors.dim);
                }
                if active {
                    c.icon(right - 35., hit.y + 13., "\u{e70d}", 10, col);
                }
                c.text(
                    rect(right - 29., hit.y, 29., 25.),
                    label,
                    11,
                    col,
                    Bold,
                    Right,
                );
            }
        }
        let row_h = ((r.h - 83.) / rows.min(apps.len()).max(1) as f32).clamp(43., 60.);
        for (i, app) in apps.iter().take(rows).enumerate() {
            let cy = y + 77. + (i as f32 + 0.5) * row_h;
            c.line(
                x,
                cy - row_h / 2.,
                x + r.w - 42.,
                cy - row_h / 2.,
                colors.line,
                1.,
            );
            self.app_icon(x, cy, &app.name, &app.path);
            c.plain(
                rect(x + 42., cy - 17., r.w - 265., 34.),
                &app.display_name(),
                14,
                colors.text,
                Bold,
                Left,
            );
            c.text(
                rect(r.x + r.w - 219., cy - 17., 89., 34.),
                &app.usage(),
                14,
                colors.sub,
                Normal,
                Right,
            );
            c.text(
                rect(r.x + r.w - 128., cy - 17., 105., 34.),
                &size(app.ram),
                14,
                colors.sub,
                Normal,
                Right,
            );
        }
    }
    /// Logo real de la app; si su archivo no tiene icono, una inicial de color.
    pub(super) fn app_icon(&self, x: f32, y: f32, name: &str, path: &str) {
        let colors = self.c.colors;
        if self.c.app_image(rect(x + 1., y - 13., 26., 26.), path) {
            return;
        }
        let key = name.bytes().fold(0usize, |a, b| a + b as usize);
        let color = [
            colors.cyan,
            colors.purple,
            colors.orange,
            colors.accent,
            colors.pink,
        ][key % 5];
        let r = rect(x, y - 14., 28., 28.);
        self.c.tint(r, 8., color, 0.14);
        let initial = name
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string();
        self.c.text(r, &initial, 14, color, Heavy, Center);
    }
    fn cleanup_card(&mut self, r: Rect) {
        let colors = self.c.colors;
        let c = self.c;
        let s = self.state;
        c.panel(r);
        let x = r.x + 22.;
        let y = r.y;
        let right = r.x + r.w - 22.;
        let low = s.monitor.disk.is_some_and(|d| d.percent() > 90.);
        let accent = if low { colors.orange } else { colors.accent };
        c.gradient(
            r.inset(1.),
            15.,
            (right, y),
            (right - 132., y + 95.),
            &[(0., accent, 0.085), (1., accent, 0.)],
        );
        // Carpeta dibujada a la escala de la ventana con los destellos de la marca.
        let fx = right - 48.;
        let fy = y + 22.;
        c.fill(
            rect(fx, fy + 1., 21., 15.),
            4.,
            mix(accent, colors.on_accent, 0.32),
        );
        c.fill(
            rect(fx, fy + 6., 45., 29.),
            5.,
            mix(accent, colors.on_accent, 0.32),
        );
        c.fill(rect(fx + 5., fy + 10., 36., 20.), 3., 0xeaf0ff);
        c.gradient(
            rect(fx + 1., fy + 14., 46., 23.),
            5.,
            (fx, fy + 14.),
            (fx + 15., fy + 42.),
            &[(0., mix(accent, colors.card, 0.35), 1.), (1., accent, 1.)],
        );
        c.shape(&sparkle(fx + 42., fy - 1., 7.), accent, 1.);
        c.shape(&sparkle(fx + 31., fy + 2., 3.5), accent, 0.8);
        c.text(
            rect(x, y + 12., r.w - 102., 40.),
            "Liberar espacio",
            18,
            colors.text,
            Bold,
            Left,
        );
        let (title, desc) = if s.busy() {
            (
                "Analizando archivos…".into(),
                "Puedes seguir usando AdolfCleanner mientras termina el análisis.",
            )
        } else if let Some(r) = s.report.as_ref().filter(|_| !s.saved) {
            (
                format!(
                    "{} para revisar",
                    size(r.items.iter().map(|f| f.bytes()).sum())
                ),
                "Revisa los resultados y elige qué quieres conservar.",
            )
        } else if low {
            (
                format!("Poco espacio en {}", s.monitor.drive),
                "Busca temporales antiguos y descargas grandes antes de borrar.",
            )
        } else {
            (
                "Limpieza manual".into(),
                "Encuentra temporales y descargas grandes. Tú decides qué borrar.",
            )
        };
        let pad = ((r.h - 216.) * 0.18).max(0.);
        c.text(
            rect(x, y + 55. + pad, r.w - 54., 25.),
            &title,
            16,
            if low { colors.orange } else { colors.text },
            Bold,
            Left,
        );
        c.text(
            rect(x, y + 83. + pad, r.w - 44., 44.),
            desc,
            14,
            colors.sub,
            Wrap,
            Left,
        );
        if r.h >= 225.
            && let Some(d) = s.monitor.disk
        {
            let row = y + r.h - 95.;
            let used = percent(format_args!("{:.0}", d.percent()));
            let label = format!("{used} en uso");
            c.text(
                rect(right - 110., row - 11., 110., 22.),
                &label,
                12,
                colors.sub,
                Bold,
                Right,
            );
            let line = rect(x, row - 3., r.w - 148., 6.);
            c.fill(line, 3., colors.line);
            let percent = d.percent().clamp(0., 100.);
            if percent > 0. {
                c.fill(
                    rect(x, line.y, (line.w * percent / 100.).max(3.), 6.),
                    3.,
                    accent,
                );
            }
        }
        let results = s.report.is_some() && !s.saved;
        let (text, cmd) = if results {
            ("Ver resultados", Command::Route(Destination::Files))
        } else if s.busy() {
            ("Ver análisis", Command::Route(Destination::Files))
        } else {
            ("Analizar archivos", Command::Scan(false))
        };
        let button = rect(x, y + r.h - 59., r.w - 44., 39.);
        let hot = self.target(button, cmd);
        c.fill(
            button,
            10.,
            self.tone(
                button,
                0,
                if hot {
                    colors.active_hover
                } else {
                    colors.active
                },
            ),
        );
        c.edge(button.inset(0.5), 9.5, colors.active_edge, (1., 0.55));
        let tw = c.measure(&crate::i18n::tr(text), 14, Bold);
        c.icon(
            button.x + (button.w - tw) / 2. - 13.,
            button.y + 19.5,
            SEARCH,
            15,
            colors.accent,
        );
        c.text(
            rect(button.x + 22., button.y, button.w - 22., button.h),
            text,
            14,
            colors.accent,
            Bold,
            Center,
        );
    }
}

impl View<'_> {
    /// Nota de salud junto a los botones del Resumen. Abre el detalle.
    fn health_badge(&mut self, r: Rect) {
        let c = self.c;
        let s = self.state;
        let Some(checks) = s.health else {
            return;
        };
        let parts = health::parts(checks, s.monitor.disk);
        let score = health::score(&parts);
        // Sobre la portada sirven los tonos claros en los dos temas.
        let tone = health_tone(&DARK, score);
        self.glass(r, Command::Health);
        let shown = c.motion.follow("health", score as f32, SOFT, 0.5);
        c.dial((r.x + 25., r.y + 23.), 13., shown, tone, 0x4a58b4, 3.5);
        c.plain(
            rect(r.x + 9., r.y + 10., 32., 26.),
            &format!("{shown:.0}"),
            11,
            WHITE,
            Bold,
            Center,
        );
        c.text(
            rect(r.x + 47., r.y + 5., r.w - 52., 17.),
            "Salud del PC",
            11,
            art::MIST,
            Normal,
            Left,
        );
        c.text(
            rect(r.x + 47., r.y + 20., r.w - 52., 20.),
            health::grade(score),
            14,
            WHITE,
            Bold,
            Left,
        );
    }
}

impl View<'_> {
    /// Detalle de la nota: cuánto aporta cada apartado y un acceso para mejorarlo.
    pub(super) fn health_details(&mut self) {
        let colors = self.c.colors;
        let c = self.c;
        let s = self.state;
        let Some(checks) = s.health else {
            return;
        };
        let parts = health::parts(checks, s.monitor.disk);
        let score = health::score(&parts);
        let tone = health_tone(colors, score);
        let (pw, ph) = (580., 438.);
        let x = (c.w - pw) / 2.;
        let y = (c.h - ph) / 2.;
        c.panel(rect(x, y, pw, ph));
        c.ring(x + 56., y + 56., 27., score as f32, tone);
        c.plain(
            rect(x + 26., y + 40., 60., 32.),
            &score.to_string(),
            19,
            colors.text,
            Bold,
            Center,
        );
        c.text(
            rect(x + 100., y + 20., 400., 32.),
            "Salud del PC",
            21,
            colors.text,
            Heavy,
            Left,
        );
        c.text(
            rect(x + 100., y + 52., 400., 24.),
            health::grade(score),
            15,
            tone,
            Bold,
            Left,
        );
        self.icon_button(
            rect(x + pw - 57., y + 21., 35., 35.),
            "\u{e711}",
            Command::Cancel,
        );
        for (i, part) in parts.iter().enumerate() {
            let r = rect(x + 24., y + 104. + i as f32 * 70., pw - 48., 62.);
            c.fill(r, 12., colors.inset);
            let mark = if part.full() {
                colors.accent
            } else {
                colors.orange
            };
            c.tint(rect(r.x + 14., r.y + 17., 28., 28.), 14., mark, 0.14);
            c.icon(
                r.x + 28.,
                r.y + 31.,
                if part.full() { CHECK } else { INFO },
                13,
                mark,
            );
            let text_w = r.w - 230.;
            c.text(
                rect(r.x + 54., r.y + 9., text_w, 24.),
                part.title,
                15,
                colors.text,
                Bold,
                Left,
            );
            c.text(
                rect(r.x + 54., r.y + 32., text_w, 22.),
                &part.detail,
                13,
                colors.sub,
                Normal,
                Left,
            );
            c.plain(
                rect(r.x + r.w - 172., r.y, 56., 62.),
                &format!("{}/{}", part.score, part.max),
                14,
                if part.full() { colors.sub } else { colors.text },
                Bold,
                Right,
            );
            if !part.full() {
                self.button(
                    rect(r.x + r.w - 106., r.y + 12., 94., 38.),
                    "Revisar",
                    Secondary,
                    Command::Route(part.route),
                );
            }
        }
        c.text(
            rect(x + 26., y + ph - 50., pw - 52., 36.),
            "La nota solo cuenta lo que AdolfCleanner puede mejorar sin permisos de administrador.",
            12,
            colors.muted,
            Wrap,
            Left,
        );
    }
}

pub(super) fn health_tone(colors: &Palette, score: u32) -> u32 {
    match score {
        70.. => colors.accent,
        50.. => colors.orange,
        _ => colors.red,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn pair_shares_the_unit() {
        assert_eq!(super::pair(13 << 30, 32 << 30), "13 / 32 GB");
        assert_eq!(super::pair(512 << 20, 4 << 30), "512 MB / 4.0 GB");
    }
}
