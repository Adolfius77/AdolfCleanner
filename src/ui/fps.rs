use super::*;
use crate::{fps::Request, i18n::percent, optimize::Setting};

impl View<'_> {
    pub(super) fn fps(&mut self) {
        let colors = self.c.colors;
        if self.state.fps.picker {
            self.app_picker();
            return;
        }
        let p = &self.state.fps;
        let c = self.c;
        let w = self.w;
        let hero = rect(X, 81., w, 118.);
        c.hero(hero);
        let lead = if p.active.is_some() {
            "Perfil en uso"
        } else {
            "Prepara tu partida"
        };
        c.text(
            rect(X + 24., 92., w - 300., 42.),
            lead,
            26,
            WHITE,
            Heavy,
            Left,
        );
        let (gpu, mode) = if let Some(screen) = p.screen.as_ref() {
            let res = if p.active.as_ref().is_some_and(|r| r.has_display()) {
                screen.offer.unwrap_or(screen.mode)
            } else {
                screen.mode
            };
            (screen.gpu.clone(), res.label())
        } else {
            (
                "Ajustes temporales de Windows".into(),
                "Sin cambios de resolución".into(),
            )
        };
        c.text(
            rect(X + 25., 137., w - 300., 27.),
            &gpu,
            15,
            WHITE,
            Bold,
            Left,
        );
        c.text(
            rect(X + 25., 165., w - 300., 27.),
            &mode,
            14,
            art::MIST,
            Normal,
            Left,
        );

        if let Some(run) = &p.active {
            let end = X + w;
            let usage = self
                .state
                .monitor
                .cpu
                .map(|v| percent(format_args!("{v:.0}")))
                .unwrap_or_else(|| "—".into());
            let ram = self
                .state
                .monitor
                .memory
                .map(|m| size(m.free()))
                .unwrap_or_else(|| "—".into());
            let elapsed = run.since.elapsed().as_secs();
            let clock = format!("{:02}:{:02}", elapsed / 60, elapsed % 60);
            let freed = if run.freed > 0 {
                size(run.freed)
            } else {
                "—".into()
            };
            let mut tiles = vec![
                ("Uso de CPU", usage, colors.accent),
                ("Memoria libre", ram, colors.purple),
                ("RAM recuperada", freed, colors.orange),
                ("Tiempo", clock, colors.cyan),
            ];
            if let Some(live) = self.state.meter.session_stats() {
                let now = format!("{:.0}", live.average);
                tiles.insert(0, ("FPS ahora", now, colors.pink));
            }
            let count = tiles.len() as f32;
            let col = (w - 13. * (count - 1.)) / count;
            for (i, (label, value, hue)) in tiles.into_iter().enumerate() {
                let x = X + i as f32 * (col + 13.);
                c.panel(rect(x, 228., col, 73.));
                c.text(
                    rect(x + 16., 234., col - 24., 24.),
                    label,
                    13,
                    colors.sub,
                    Bold,
                    Left,
                );
                c.text(
                    rect(x + 16., 254., col - 24., 40.),
                    &value,
                    24,
                    hue,
                    Bold,
                    Left,
                );
            }
            c.panel(rect(X, 316., w, c.h - 426.));
            for (i, line) in run
                .notes
                .iter()
                .skip(self.state.offset)
                .take(self.state.rows)
                .enumerate()
            {
                let y = 328. + 44. * i as f32;
                if i > 0 {
                    c.line(X + 24., y, end - 24., y, colors.line, 1.);
                }
                c.dot(X + 28., y + 22., 3., colors.accent);
                c.text(
                    rect(X + 46., y, w - 63., 44.),
                    line,
                    14,
                    colors.text,
                    Normal,
                    Left,
                );
            }
            if run.has_display() {
                self.button(
                    rect(end - 347., c.h - 154., 216., 34.),
                    "Volver a resolución original",
                    Secondary,
                    Command::ResetHd,
                );
            }
            self.pagination(c.h - 153.);
            let msg = if let Some((_, note)) = &p.note {
                note.clone()
            } else if run.game().is_some() {
                "El perfil se restaurará cuando cierres el juego.".to_string()
            } else {
                "El perfil se restaurará cuando cierres AdolfCleanner.".to_string()
            };
            c.text(
                rect(X, c.h - 88., w - 223., 55.),
                &msg,
                14,
                if p.note.is_some() {
                    colors.orange
                } else {
                    colors.sub
                },
                Wrap,
                Left,
            );
            self.button(
                rect(end - 193., c.h - 82., 193., 45.),
                if run.stopping {
                    "Reintentar"
                } else {
                    "Finalizar y restaurar"
                },
                Primary,
                Command::EndFps,
            );
            return;
        }
        let top = 214.;
        // Juego, ajustes y pantalla.
        let rows = 2. + p.cards.len().max(3) as f32;
        let row = ((c.h - top - 109.) / rows).clamp(49., 91.);
        let end = X + w;
        c.panel(rect(X, top, w, row * rows));
        let selected = p
            .game
            .and_then(|id| self.state.apps.iter().find(|a| a.id == id));
        let chosen = selected
            .map(|a| a.display_name())
            .unwrap_or_else(|| "Sin juego elegido".into());
        let apps = if p.game.is_none() && p.background.is_empty() {
            "Abre tu juego y pulsa Automático, o elige las apps tú mismo.".to_string()
        } else {
            let n = p.background.len();
            format!(
                "{chosen} · {n} {} en segundo plano",
                if n == 1 { "app" } else { "apps" }
            )
        };
        self.row_label_w(
            top,
            row,
            GAME,
            colors.accent,
            "Juego y aplicaciones",
            &apps,
            self.w - 401.,
        );
        self.button(
            rect(end - 317., top + row / 2. - 18., 130., 36.),
            "Automático",
            Primary,
            Command::Suggest,
        );
        self.button(
            rect(end - 175., top + row / 2. - 18., 153., 36.),
            "Elegir apps",
            Secondary,
            Command::ChooseApps,
        );
        for (i, card) in p.cards.iter().enumerate() {
            let y = top + (i + 1) as f32 * row;
            let (symbol, hue, title, details) = match card.setting {
                Setting::Gaming => (
                    "\u{e9d9}",
                    colors.cyan,
                    "Modo de juego de Windows",
                    "Da preferencia a los juegos reconocidos por Windows.",
                ),
                Setting::Power => (
                    BOOST,
                    colors.orange,
                    "Alto rendimiento",
                    "Puede aumentar el consumo de energía y la temperatura.",
                ),
                Setting::Capture => (
                    "\u{e714}",
                    colors.purple,
                    "Pausar grabación y Game Bar",
                    "Sin clips ni capturas de Xbox Game Bar durante la partida.",
                ),
                Setting::Windowed => (
                    PC,
                    colors.indigo,
                    "Juegos en ventana",
                    "DirectX 10 y 11. Actívalo antes de abrir el juego.",
                ),
                Setting::Controls => (
                    "\u{e962}",
                    colors.accent,
                    "Mouse preciso y sin avisos",
                    "Sin aceleración del mouse ni ventanas de Teclas especiales.",
                ),
                _ => continue,
            };
            self.row_label(y, row, symbol, hue, title, details);
            if card.enabled && !card.undo {
                self.profile_check(y, row, card.selected, Command::ToggleFps(i));
            } else {
                let label = if card.ready {
                    "Ya configurado"
                } else {
                    "No disponible"
                };
                c.text(
                    rect(end - 178., y, 155., row),
                    label,
                    14,
                    if card.ready {
                        colors.accent
                    } else {
                        colors.muted
                    },
                    Bold,
                    Right,
                );
            }
        }
        let y = top + (rows - 1.) * row;
        if let Some(s) = p.screen.as_ref()
            && let Some(hd) = s.offer
        {
            let title = format!("Probar 1080p a {} Hz", hd.hz);
            let line = format!(
                "{} % menos píxeles si el juego usa la resolución del escritorio.",
                s.mode.saving(hd)
            );
            self.row_label(y, row, PC, colors.cyan, &title, &line);
            self.profile_check(y, row, p.lower, Command::ToggleHd);
        } else {
            self.row_label(
                y,
                row,
                PC,
                colors.cyan,
                "Resolución de pantalla",
                "Se conservará el modo actual de tu monitor.",
            );
            c.text(
                rect(end - 185., y, 162., row),
                "Sin cambios",
                14,
                colors.muted,
                Bold,
                Right,
            );
        }
        let footer = top + row * rows + 21.;
        let (hint, col) = if let Some((ok, note)) = &p.note {
            (
                note.as_str(),
                if *ok { colors.accent } else { colors.orange },
            )
        } else if self.state.tuning() {
            ("Espera a que termine el ajuste de Windows.", colors.sub)
        } else {
            (
                "AdolfCleanner restaurará los cambios al finalizar la sesión.",
                colors.sub,
            )
        };
        c.icon(X + 13., footer + 22., SHIELD, 17, col);
        c.text(
            rect(X + 36., footer, w - 253., 44.),
            hint,
            14,
            col,
            Wrap,
            Left,
        );
        if !self.state.tuning() {
            self.action(
                rect(end - 195., footer, 195., 44.),
                "Revisar perfil",
                ARROW,
                Command::ReviewFps,
            );
        }
    }
    fn row_label(&self, y: f32, h: f32, glyph: &str, color: u32, title: &str, sub: &str) {
        self.row_label_w(y, h, glyph, color, title, sub, self.w - 257.);
    }
    #[allow(clippy::too_many_arguments)]
    fn row_label_w(
        &self,
        y: f32,
        h: f32,
        glyph: &str,
        color: u32,
        title: &str,
        sub: &str,
        text_w: f32,
    ) {
        let colors = self.c.colors;
        let c = self.c;
        let cy = y + h / 2.;
        if y > 229. {
            c.line(X + 20., y, X + self.w - 20., y, colors.line, 1.);
        }
        c.tint(rect(X + 20., cy - 18., 36., 36.), 9., color, 0.12);
        c.icon(X + 38., cy, glyph, 17, color);
        c.text(
            rect(X + 71., cy - 25., text_w, 25.),
            title,
            16,
            colors.text,
            Bold,
            Left,
        );
        c.text(
            rect(X + 71., cy, text_w, 26.),
            sub,
            14,
            colors.sub,
            Normal,
            Left,
        );
    }
    fn profile_check(&mut self, y: f32, h: f32, on: bool, cmd: Command) {
        let colors = self.c.colors;
        let c = self.c;
        let end = X + self.w;
        let row = rect(X + 7., y + 4., self.w - 14., h - 8.);
        let hot = self.target(row, cmd);
        c.tint(
            rect(X + 6., y + 4., self.w - 12., h - 8.),
            9.,
            colors.text,
            0.035 * self.glow(row, hot),
        );
        c.text(
            rect(end - 180., y, 102., h),
            if on { "Incluido" } else { "Omitido" },
            13,
            self.tone(row, 1, if on { colors.accent } else { colors.muted }),
            Bold,
            Right,
        );
        self.switch(end - 22., y + h * 0.5, on, hot);
    }
    fn app_picker(&mut self) {
        let colors = self.c.colors;
        let c = self.c;
        let s = self.state;
        let end = X + self.w;
        c.text(
            rect(X, 75., self.w, 27.),
            "Elige un juego abierto y las apps que pueden ir más despacio.",
            16,
            colors.text,
            Bold,
            Left,
        );
        c.text(
            rect(X, 104., self.w, 26.),
            "Vuelve a pulsar una opción para quitarla. No se cerrará ninguna aplicación.",
            14,
            colors.sub,
            Normal,
            Left,
        );
        c.panel(rect(X, 147., self.w, c.h - 241.));
        if s.apps.is_empty() {
            c.text(
                rect(X + 20., 228., self.w - 40., 80.),
                "Abre el juego y pulsa Actualizar.",
                17,
                colors.text,
                Bold,
                Center,
            );
        }
        for (i, app) in s.apps.iter().skip(s.offset).take(s.rows).enumerate() {
            let y = 177. + 56. * i as f32;
            if i > 0 {
                c.line(X + 20., y, end - 20., y, colors.line, 1.);
            }
            self.app_icon(X + 21., y + 28., &app.name, &app.path);
            let name_w = if app.game {
                c.tint(
                    rect(end - 516., y + 17., 72., 22.),
                    11.,
                    colors.accent,
                    0.14,
                );
                c.text(
                    rect(end - 516., y + 17., 72., 22.),
                    "Juego",
                    12,
                    colors.accent,
                    Bold,
                    Center,
                );
                self.w - 590.
            } else {
                self.w - 493.
            };
            c.plain(
                rect(X + 61., y, name_w, 56.),
                &app.display_name(),
                15,
                colors.text,
                Bold,
                Left,
            );
            c.text(
                rect(end - 431., y, 95., 56.),
                &size(app.ram),
                14,
                colors.sub,
                Normal,
                Right,
            );
            if app.normal() {
                let game = s.fps.game == Some(app.id);
                let back = s.fps.background.contains(&app.id);
                if s.game().is_none() {
                    self.button(
                        rect(end - 310., y + 10., 113., 36.),
                        if game { "Mi juego" } else { "Priorizar" },
                        if game { Primary } else { Secondary },
                        Command::Role(app.id, Mode::Game),
                    );
                }
                self.button(
                    rect(end - 182., y + 10., 160., 36.),
                    if back { "Reducida" } else { "Segundo plano" },
                    if back { Primary } else { Secondary },
                    Command::Role(app.id, Mode::Background),
                );
            } else {
                c.text(
                    rect(end - 285., y, 260., 56.),
                    "Ya tiene una prioridad propia",
                    13,
                    colors.muted,
                    Normal,
                    Right,
                );
            }
        }
        self.pagination(c.h - 139.);
        let hint = if s.game().is_some() {
            "Ya hay un juego priorizado en Modo juego."
        } else {
            "El perfil terminará cuando se cierre el juego elegido."
        };
        c.text(
            rect(X, c.h - 72., self.w - 195., 43.),
            hint,
            14,
            colors.sub,
            Wrap,
            Left,
        );
        self.button(
            rect(end - 160., c.h - 72., 160., 43.),
            "Listo",
            Primary,
            Command::ChooseApps,
        );
    }
    pub(super) fn profile_review(&mut self, req: &Request) {
        let colors = self.c.colors;
        let c = self.c;
        let summary = req.summary();
        let lines: Vec<&str> = summary.lines().take(8).collect();
        // La caja crece con los cambios: sin huecos vacíos con pocas líneas.
        const LINE: f32 = 34.;
        let box_h = 16. + lines.len().max(1) as f32 * LINE;
        let height = box_h + 300.;
        let x = (c.w - 606.) / 2.;
        let y = ((c.h - height) / 2.).max(12.);
        c.panel(rect(x, y, 606., height));
        c.icon(x + 39., y + 42., BOOST, 22, colors.accent);
        c.text(
            rect(x + 66., y + 17., 497., 48.),
            "Activar perfil FPS",
            23,
            colors.text,
            Bold,
            Left,
        );
        let top = y + 78.;
        c.fill(rect(x + 26., top, 554., box_h), 11., colors.inset);
        for (i, line) in lines.iter().enumerate() {
            let row = top + 8. + i as f32 * LINE;
            c.tint(rect(x + 40., row + 7., 20., 20.), 10., colors.accent, 0.14);
            c.icon(x + 50., row + 17., CHECK, 11, colors.accent);
            c.text(
                rect(x + 70., row, 496., LINE),
                line,
                14,
                colors.text,
                Normal,
                Left,
            );
        }
        let note = if req.screen.is_some() {
            "Toda la pantalla cambiará a 1080p. La imagen puede verse menos nítida. Tendrás 15 segundos para confirmar o se recuperará la resolución anterior."
        } else if req.game.is_none() {
            "Pulsa Editar para elegir un juego o probar otra resolución compatible. Las opciones ya configuradas se conservan."
        } else if !req.background.is_empty() {
            "El juego tendrá preferencia. Las apps en segundo plano liberarán RAM y pueden tardar un instante en responder cuando vuelvas a ellas. No se cerrará ninguna."
        } else {
            "El juego tendrá preferencia sobre otras aplicaciones. La mejora depende del equipo y del juego."
        };
        let below = top + box_h + 12.;
        c.text(
            rect(x + 28., below, 550., 80.),
            note,
            15,
            if req.screen.is_some() {
                colors.orange
            } else {
                colors.sub
            },
            Wrap,
            Left,
        );
        c.text(
            rect(x + 28., below + 80., 550., 40.),
            if req.game.is_some() {
                "Se restaurará al cerrar el juego o AdolfCleanner."
            } else {
                "Se restaurará al finalizar el perfil o cerrar AdolfCleanner."
            },
            15,
            colors.accent,
            Bold,
            Left,
        );
        let buttons = y + height - 69.;
        self.button(
            rect(x + 265., buttons, 119., 44.),
            "Editar",
            Secondary,
            Command::Cancel,
        );
        self.button(
            rect(x + 398., buttons, 181., 44.),
            "Aplicar perfil",
            Primary,
            Command::Confirm,
        );
    }
}

impl View<'_> {
    /// Informe al terminar la partida: medias y picos de cada componente y qué
    /// convendría mejorar.
    pub(super) fn recap(&mut self, r: &crate::fps::recap::Recap) {
        use crate::monitor::Metric;
        let colors = self.c.colors;
        let c = self.c;
        // Con FPS medidos, el informe empieza por ellos.
        let shift = if r.fps.is_some() { 86. } else { 0. };
        let (pw, ph) = (560., 384. + shift);
        let x = (c.w - pw) / 2.;
        let y = (c.h - ph) / 2.;
        c.panel(rect(x, y, pw, ph));
        c.tint(rect(x + 26., y + 22., 38., 38.), 12., colors.accent, 0.12);
        c.icon(x + 45., y + 41., GAME, 19, colors.accent);
        c.text(
            rect(x + 78., y + 14., 400., 32.),
            "Resumen de la partida",
            21,
            colors.text,
            Heavy,
            Left,
        );
        c.plain(
            rect(x + 78., y + 43., 360., 22.),
            &format!("{} · {}", r.game, crate::i18n::tr(&r.duration())),
            14,
            colors.sub,
            Normal,
            Left,
        );
        if self.state.prefs.mascot {
            // Adi asoma sobre el borde del informe, contenta por la partida.
            c.adi_still(x + pw - 70., y + 82., 0.66, crate::mascot::Mood::Proud);
        }
        if let Some(fps) = &r.fps {
            self.recap_fps(rect(x + 26., y + 86., pw - 52., 74.), fps);
        }
        let y = y + shift;
        let ph = ph - shift;
        let tiles = [
            ("Procesador", tools::accent(colors, Metric::Cpu), r.cpu, "%"),
            ("RAM", tools::accent(colors, Metric::Ram), r.ram, "%"),
            ("Gráfica", tools::accent(colors, Metric::Gpu), r.gpu, "%"),
            ("Temperatura", colors.orange, r.temperature, " °C"),
        ];
        let gap = 10.;
        let tw = (pw - 52. - 3. * gap) / 4.;
        for (i, (label, tone, gauge, unit)) in tiles.into_iter().enumerate() {
            let t = rect(x + 26. + i as f32 * (tw + gap), y + 84., tw, 104.);
            c.fill(t, 12., colors.inset);
            c.fill(rect(t.x + 14., t.y + 16., 4., 16.), 2., tone);
            c.text(
                rect(t.x + 25., t.y + 10., tw - 30., 28.),
                label,
                13,
                colors.sub,
                Bold,
                Left,
            );
            let average = gauge
                .average()
                .map_or_else(|| "—".into(), |v| format!("{v:.0}{unit}"));
            c.plain(
                rect(t.x + 14., t.y + 38., tw - 20., 36.),
                &average,
                25,
                colors.text,
                Bold,
                Left,
            );
            if let Some(peak) = gauge.peak() {
                c.text(
                    rect(t.x + 14., t.y + 72., tw - 20., 22.),
                    &format!("Máx. {peak:.0}{unit}"),
                    12,
                    colors.muted,
                    Normal,
                    Left,
                );
            }
        }
        c.text(
            rect(x + 26., y + 196., pw - 52., 22.),
            "Promedio durante la partida",
            12,
            colors.muted,
            Normal,
            Left,
        );
        let mut top = y + 228.;
        if r.freed > 0 {
            c.text(
                rect(x + 26., top, pw - 52., 24.),
                &format!("Al empezar se liberaron {} de RAM.", size(r.freed)),
                14,
                colors.text,
                Normal,
                Left,
            );
            top += 30.;
        }
        let tip = rect(x + 26., top, pw - 52., 56.);
        c.tint(tip, 12., colors.accent, 0.08);
        c.icon(tip.x + 22., tip.y + 28., INFO, 15, colors.accent);
        c.text(
            rect(tip.x + 44., tip.y + 4., tip.w - 56., 48.),
            r.verdict(),
            14,
            colors.text,
            Wrap,
            Left,
        );
        self.button(
            rect(x + pw - 154., y + ph - 61., 128., 39.),
            "Cerrar",
            Primary,
            Command::Cancel,
        );
    }

    fn recap_fps(&self, r: Rect, report: &crate::meter::Report) {
        let c = self.c;
        c.aurora(r);
        let stats = report.stats;
        let mut x = r.x + 20.;
        for (label, value, sz) in [
            ("FPS de media", stats.average, 30),
            ("1 % más lento", stats.low, 22),
        ] {
            let text = format!("{value:.0}");
            c.plain(rect(x, r.y + 8., 110., 40.), &text, sz, WHITE, Bold, Left);
            c.text(
                rect(x, r.y + 47., 110., 18.),
                label,
                11,
                art::MIST,
                Normal,
                Left,
            );
            x += 116.;
        }
        // La gráfica termina donde empieza la ganancia, si la hay.
        let mut end = r.x + r.w - 20.;
        if let Some(gain) = report.gain() {
            let text = percent(format_args!("{gain:+}"));
            let width = c.measure(&text, 14, Bold) + 24.;
            let chip = rect(end - width, r.y + 23., width, 28.);
            c.fill(chip, 14., WHITE);
            c.plain(chip, &text, 14, art::DEEP, Bold, Center);
            end = chip.x - 14.;
        }
        let line = rect(x + 4., r.y + 16., end - x - 4., 42.);
        self.fps_line(line, &report.line);
    }
}
