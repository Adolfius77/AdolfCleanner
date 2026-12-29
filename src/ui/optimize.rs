use super::*;
use crate::optimize::{
    OptionState, Section, Setting, Shortcut,
    advice::{FINE_SEP, Hint, Kind, Level},
    startup::Status,
};

impl View<'_> {
    pub(super) fn optimize(&mut self) {
        let colors = self.c.colors;
        let c = self.c;
        let panel = &self.state.optimizer;
        let busy = self.state.tuning();
        let w = self.w;
        let gap = 15.;
        let tile_w = (w - gap) / 2.;
        let tile_h = ((c.h - 344.) / 2.).clamp(165., 212.);
        let grid_y = 176.;
        let group = panel.section;
        // Cada pestaña mide lo que su texto en el idioma elegido, con el mismo margen.
        let tabs = [
            ("Rendimiento", Section::Resources),
            ("Inicio automático", Section::Startup),
            ("Apariencia", Section::Effects),
            ("Windows ligero", Section::Light),
            ("Tu equipo", Section::Advice),
        ];
        let tab_gap = 4.;
        let widths = tabs.map(|(label, _)| c.measure(&crate::i18n::tr(label), 14, Bold));
        let spare = w - 8. - widths.iter().sum::<f32>() - tab_gap * (tabs.len() - 1) as f32;
        let pad = spare / (2 * tabs.len()) as f32;
        self.tab_strip(rect(X, 78., w, 46.));
        let mut left = X + 4.;
        for ((label, section), text_w) in tabs.into_iter().zip(widths) {
            let r = rect(left, 82., text_w + 2. * pad, 38.);
            left += r.w + tab_gap;
            let active = section == group;
            self.tab(r, label, active, !busy, Command::Section(section));
        }
        let count = panel.cards.iter().filter(|s| s.selected).count();
        let undo = panel.cards.iter().filter(|s| s.enabled && s.undo).count();
        let (message, color) = if busy {
            ("Guardando y verificando los cambios…", colors.accent)
        } else if let Some((ok, msg)) = &panel.feedback {
            (
                msg.as_str(),
                if *ok { colors.accent } else { colors.orange },
            )
        } else {
            (
                match group {
                    Section::Resources => {
                        "Reduce las tareas en segundo plano y elige cómo usar los recursos de tu equipo."
                    }
                    Section::Startup => {
                        "Desactiva el inicio de las apps que prefieres abrir solo cuando las necesites."
                    }
                    Section::Effects => {
                        "Hacen que el escritorio, el teclado y el mouse respondan al instante. No cambian los FPS."
                    }
                    Section::Light => {
                        "Lo más útil de las guías y herramientas populares: solo ajustes de tu cuenta, seguros y reversibles."
                    }
                    Section::Advice => {
                        "Revisa tu equipo y te dice qué cambiar para ganar FPS. Solo lee datos: tú decides cada paso."
                    }
                },
                colors.sub,
            )
        };
        c.text(
            rect(X + 1., 124., w - 2., 46.),
            message,
            14,
            color,
            Wrap,
            Left,
        );
        if group == Section::Startup {
            self.autostart();
            return;
        }
        if group == Section::Advice {
            self.advice(grid_y, c.h - 30., busy);
            return;
        }
        let top = if group == Section::Light {
            self.light(grid_y, c.h - 98., busy);
            c.h
        } else {
            for (i, card) in panel.cards.iter().enumerate() {
                let x = X + (i % 2) as f32 * (tile_w + gap);
                let y = grid_y + (i / 2) as f32 * (tile_h + gap);
                self.option_card(rect(x, y, tile_w, tile_h), card, busy);
            }
            let rows = panel.cards.len().div_ceil(2).max(1) as f32;
            grid_y + rows * tile_h + (rows - 1.) * gap + 13.
        };
        let links = [
            ("Modo de juego", Shortcut::Game),
            ("Gráficos por app", Shortcut::Graphics),
            ("Capturas", Shortcut::Captures),
        ];
        let link_w = (w - 182.) / 3.;
        if group == Section::Resources {
            c.text(
                rect(X, top, 150., 40.),
                "Abrir en Windows",
                14,
                colors.sub,
                Bold,
                Left,
            );
            for (i, (title, link)) in links.into_iter().enumerate() {
                let r = rect(X + 162. + i as f32 * (link_w + 10.), top, link_w, 40.);
                let hot = !busy && self.target(r, Command::OpenSettings(link));
                c.fill(
                    r,
                    10.,
                    self.tone(r, 0, if hot { colors.dim } else { colors.card }),
                );
                c.stroke(r, 10., colors.line, 1.);
                c.text(
                    rect(r.x + 14., r.y, r.w - 42., r.h),
                    title,
                    14,
                    self.tone(r, 1, if hot { colors.accent } else { colors.text }),
                    Bold,
                    Left,
                );
                c.icon(
                    r.x + r.w - 20.,
                    r.y + 21.,
                    "\u{e8a7}",
                    13,
                    self.tone(r, 2, if hot { colors.accent } else { colors.muted }),
                );
            }
        }
        let footer = (top + 72.).min(c.h - 71.);
        c.line(X, footer - 17., X + w, footer - 17., colors.line, 1.);
        let status = match count {
            0 => "Sin cambios seleccionados".into(),
            1 => "1 ajuste seleccionado".into(),
            _ => format!("{count} ajustes seleccionados"),
        };
        c.icon(X + 13., footer + 22., SHIELD, 18, colors.accent);
        c.text(
            rect(X + 33., footer, w - 400., 44.),
            &status,
            15,
            colors.text,
            Bold,
            Left,
        );
        if undo > 0 && !busy {
            self.button(
                rect(X + w - 352., footer, 150., 44.),
                "Restaurar sección",
                Secondary,
                Command::Review {
                    undo: true,
                    only: None,
                },
            );
        }
        let review = rect(X + w - 188., footer, 188., 44.);
        if count > 0 && !busy {
            self.action(
                review,
                "Revisar cambios",
                ARROW,
                Command::Review {
                    undo: false,
                    only: None,
                },
            );
        } else {
            c.fill(review, 10., colors.dim);
            c.text(
                review,
                if busy {
                    "Aplicando…"
                } else {
                    "Revisar cambios"
                },
                15,
                colors.muted,
                Bold,
                Center,
            );
        }
    }

    fn autostart(&mut self) {
        let colors = self.c.colors;
        let c = self.c;
        let s = self.state;
        let list = &s.optimizer.startup;
        let w = self.w;
        let end = X + w;
        let active = list
            .iter()
            .filter(|entry| entry.status == Status::Automatic)
            .count();
        c.panel(rect(X, 176., w, c.h - 201.));
        let label = match active {
            0 => "Sin inicios automáticos detectados".into(),
            1 => "1 app con inicio automático".into(),
            n => format!("{n} apps con inicio automático"),
        };
        c.text(
            rect(X + 22., 184., w - 267., 49.),
            &label,
            18,
            colors.text,
            Bold,
            Left,
        );
        self.button(
            rect(end - 208., 190., 187., 36.),
            "Ver todas en Windows",
            Secondary,
            Command::OpenSettings(Shortcut::Startup),
        );
        if list.is_empty() {
            c.icon(X + w / 2., 321., PC, 28, colors.accent);
            c.text(
                rect(X + 35., 348., w - 70., 63.),
                "No hay apps compatibles en esta lista. Puedes revisar las demás en Windows.",
                15,
                colors.sub,
                Wrap,
                Center,
            );
        }
        for (i, entry) in list.iter().enumerate().skip(s.offset).take(s.rows) {
            let cy = 241. + (i - s.offset) as f32 * 56.;
            c.line(X + 20., cy, end - 20., cy, colors.line, 1.);
            self.app_icon(X + 22., cy + 28., entry.title(), &entry.exe);
            c.text(
                rect(X + 64., cy, w - 458., 56.),
                entry.title(),
                15,
                colors.text,
                Bold,
                Left,
            );
            let (title, ink) = match entry.status {
                Status::Automatic => ("Al iniciar Windows", colors.orange),
                Status::Managed => ("Desactivada por AdolfCleanner", colors.accent),
                Status::Manual => ("Inicio desactivado", colors.muted),
            };
            c.text(
                rect(end - 382., cy, 205., 56.),
                title,
                14,
                ink,
                Normal,
                Left,
            );
            if entry.status != Status::Manual {
                self.button(
                    rect(end - 165., cy + 10., 144., 36.),
                    if entry.status == Status::Managed {
                        "Restaurar"
                    } else {
                        "Desactivar"
                    },
                    Secondary,
                    Command::Startup(i),
                );
            }
        }
        self.pagination(c.h - 72.);
        c.text(
            rect(X + 118., c.h - 75., w - 240., 40.),
            "Solo apps compatibles de tu cuenta. No se cierran ni se desinstalan.",
            13,
            colors.sub,
            Wrap,
            Center,
        );
    }

    /// Lista compacta de «Windows ligero»: una fila por ajuste.
    fn light(&mut self, top: f32, bottom: f32, busy: bool) {
        let colors = self.c.colors;
        let c = self.c;
        let cards = &self.state.optimizer.cards;
        let w = self.w;
        let end = X + w;
        let n = cards.len().max(1) as f32;
        let row = ((bottom - top) / n).clamp(50., 72.);
        c.panel(rect(X, top, w, row * n));
        let text_w = w - 268.;
        for (i, card) in cards.iter().enumerate() {
            let y = top + i as f32 * row;
            let cy = y + row / 2.;
            let (glyph, accent, _) = look(colors, card.setting);
            let area = rect(X + 7., y + 4., w - 14., row - 8.);
            let selectable = card.enabled && !card.undo && !busy;
            let hot = selectable && self.target(area, Command::Pick(card.setting));
            c.tint(area, 9., colors.text, 0.035 * self.glow(area, hot));
            if i > 0 {
                c.line(X + 20., y, end - 20., y, colors.line, 1.);
            }
            c.tint(rect(X + 20., cy - 17., 34., 34.), 9., accent, 0.12);
            c.icon(X + 37., cy, glyph, 16, accent);
            let title = card.title();
            let title_w = c.measure(&crate::i18n::tr(title), 15, Bold).min(text_w);
            c.text(
                rect(X + 68., cy - 24., text_w, 24.),
                title,
                15,
                colors.text,
                Bold,
                Left,
            );
            let ink = if card.ready {
                colors.accent
            } else if card.enabled {
                colors.sub
            } else {
                colors.orange
            };
            c.text(
                rect(X + 80. + title_w, cy - 23., text_w - title_w - 12., 23.),
                &card.status,
                13,
                ink,
                Normal,
                Left,
            );
            c.text(
                rect(X + 68., cy, text_w, 22.),
                card.description(),
                13,
                colors.sub,
                Normal,
                Left,
            );
            if card.undo && card.enabled {
                if !busy {
                    self.button(
                        rect(end - 132., cy - 17., 112., 34.),
                        "Restaurar",
                        Secondary,
                        Command::Review {
                            undo: true,
                            only: Some(card.setting),
                        },
                    );
                }
            } else if card.enabled {
                let check = rect(end - 182., cy - 9., 18., 18.);
                let t = c.motion.ease(
                    ("check", check.x.to_bits(), check.y.to_bits()),
                    card.selected as u8 as f32,
                    QUICK,
                );
                c.stroke(
                    check,
                    5.,
                    self.tone(
                        check,
                        1,
                        if hot || card.selected {
                            colors.accent
                        } else {
                            colors.control
                        },
                    ),
                    1.4,
                );
                if t > 0.01 {
                    let k = 9. * t;
                    c.fill(
                        rect(check.x + 9. - k, cy - k, 2. * k, 2. * k),
                        5. * t,
                        colors.accent,
                    );
                    c.icon(
                        check.x + 9.,
                        cy,
                        CHECK,
                        (12. * t).max(1.) as u16,
                        colors.on_accent,
                    );
                }
                let (label, tone) = if card.selected {
                    let action = match card.setting {
                        Setting::Background => "Bloquear",
                        Setting::StorageSense => "Solo temporales",
                        Setting::Privacy => "Proteger",
                        Setting::Transparency | Setting::Suggestions | Setting::WebSearch => {
                            "Desactivar"
                        }
                        _ => "Activar",
                    };
                    (action, colors.accent)
                } else {
                    ("Sin cambios", colors.muted)
                };
                c.text(rect(end - 154., y, 134., row), label, 13, tone, Bold, Left);
            } else {
                let (label, tone) = if card.ready {
                    ("Ya configurado", colors.accent)
                } else {
                    ("No disponible", colors.muted)
                };
                c.text(rect(end - 185., y, 165., row), label, 14, tone, Bold, Right);
            }
        }
    }

    /// Recomendaciones de Tu equipo: una fila por tema con su acción.
    fn advice(&mut self, top: f32, bottom: f32, busy: bool) {
        let colors = self.c.colors;
        let c = self.c;
        let Some(facts) = &self.state.optimizer.facts else {
            return;
        };
        let all = facts.rows();
        // Si no caben todas, se reparten en páginas como las demás listas.
        let paged = all.len() > self.state.rows;
        let bottom = if paged { bottom - 44. } else { bottom };
        let hints: Vec<_> = all
            .iter()
            .skip(self.state.offset)
            .take(self.state.rows)
            .collect();
        let w = self.w;
        let end = X + w;
        let n = if paged {
            self.state.rows
        } else {
            hints.len().max(1)
        } as f32;
        let row = ((bottom - top) / n).clamp(52., 76.);
        c.panel(rect(X, top, w, row * hints.len().max(1) as f32));
        let tag_w = c.measure(&crate::i18n::tr("Recomendado"), 14, Bold);
        if paged {
            self.pagination(bottom + 10.);
        }
        for (i, &hint) in hints.iter().enumerate() {
            let y = top + i as f32 * row;
            let cy = y + row / 2.;
            if i > 0 {
                c.line(X + 20., y, end - 20., y, colors.line, 1.);
            }
            let (glyph, accent) = hint_look(colors, hint);
            c.tint(rect(X + 20., cy - 17., 34., 34.), 9., accent, 0.12);
            c.icon(X + 37., cy, glyph, 16, accent);
            // El texto llega hasta el botón o la etiqueta que tenga la fila.
            let text_w = match (hint.action, hint.level) {
                (Some(_), _) => w - 268.,
                (None, Level::Suggest) => w - 108. - tag_w,
                (None, _) => w - 88.,
            };
            // Título arriba y hasta dos líneas de detalle si no cabe en una.
            let detail = if hint.kind == Kind::Fine {
                self.fine_detail(&hint.detail, text_w * 1.85)
            } else {
                crate::i18n::tr(&hint.detail)
            };
            let two = row >= 60. && c.measure(&detail, 13, Normal) > text_w;
            let (title_y, detail_h) = if two {
                (cy - 29., 36.)
            } else {
                (cy - 24., 22.)
            };
            c.text(
                rect(X + 68., title_y, text_w, 24.),
                hint.title,
                15,
                colors.text,
                Bold,
                Left,
            );
            c.plain(
                rect(X + 68., title_y + 23., text_w, detail_h),
                &detail,
                13,
                colors.sub,
                if two { Wrap } else { Normal },
                Left,
            );
            match (hint.action, hint.level) {
                (Some((label, act)), level) if !busy => self.button(
                    rect(end - 182., cy - 17., 162., 34.),
                    label,
                    if level == Level::Suggest {
                        Soft
                    } else {
                        Secondary
                    },
                    Command::Advise(act),
                ),
                (_, Level::Suggest) => c.text(
                    rect(end - 185., y, 165., row),
                    "Recomendado",
                    14,
                    colors.orange,
                    Bold,
                    Right,
                ),
                _ => {}
            }
        }
    }

    /// Lo que ya está bien, con sus nombres si caben o solo con su número.
    fn fine_detail(&self, titles: &str, room: f32) -> std::borrow::Cow<'static, str> {
        let names: Vec<_> = titles.split(FINE_SEP).map(crate::i18n::tr).collect();
        let text = names.join(FINE_SEP);
        if self.c.measure(&text, 13, Normal) <= room {
            return text.into();
        }
        let count = names.len();
        crate::i18n::tr(&format!("{count} comprobaciones sin nada que cambiar."))
            .into_owned()
            .into()
    }

    fn option_card(&mut self, r: Rect, card: &OptionState, busy: bool) {
        let colors = self.c.colors;
        let c = self.c;
        let (glyph, accent, cta) = look(colors, card.setting);
        let cta = if card.power_mode() {
            "Usar Máximo rendimiento"
        } else {
            cta
        };
        let selectable = card.enabled && !card.undo && !busy;
        let hot = selectable && self.target(r, Command::Pick(card.setting));
        let selected = card.selected;
        let x = r.x + 18.;
        let y = r.y + 16.;
        let bg = if selected {
            colors.active
        } else if hot {
            colors.dim
        } else {
            colors.card
        };
        let edge = if selected {
            colors.accent
        } else if hot {
            colors.control
        } else {
            colors.line
        };
        c.panel(r);
        c.tint(
            r,
            16.,
            self.tone(r, 0, bg),
            self.glow(r, hot || selected) * 0.86,
        );
        c.stroke(
            r,
            16.,
            self.tone(r, 1, edge),
            if selected { 1.5 } else { 1. },
        );
        c.tint(rect(x, y, 43., 43.), 12., accent, 0.11);
        c.icon(x + 21.5, y + 21.5, glyph, 21, accent);
        c.text(
            rect(x + 56., y - 4., r.w - 88., 26.),
            card.title(),
            16,
            colors.text,
            Bold,
            Left,
        );
        c.text(
            rect(x + 56., y + 21., r.w - 88., 22.),
            &card.status,
            13,
            if card.ready {
                colors.accent
            } else if card.enabled {
                colors.sub
            } else {
                colors.orange
            },
            Normal,
            Left,
        );
        let desc = rect(x, y + 48., r.w - 36., r.h - 118.);
        c.text(desc, card.description(), 14, colors.sub, Wrap, Left);
        let row = r.y + r.h - 42.;
        if card.undo && card.enabled {
            c.icon(x + 9., row + 13., CHECK, 15, colors.accent);
            c.text(
                rect(x + 25., row, r.w - 180., 26.),
                "Aplicado",
                13,
                colors.accent,
                Bold,
                Left,
            );
            if !busy {
                self.button(
                    rect(r.x + r.w - 125., row - 5., 108., 35.),
                    "Restaurar",
                    Secondary,
                    Command::Review {
                        undo: true,
                        only: Some(card.setting),
                    },
                );
            }
        } else if card.enabled {
            let check = rect(x, row + 4., 18., 18.);
            // La casilla se rellena desde el centro al marcarla.
            let t = c.motion.ease(
                ("check", check.x.to_bits(), check.y.to_bits()),
                selected as u8 as f32,
                QUICK,
            );
            c.stroke(
                check,
                5.,
                self.tone(
                    check,
                    1,
                    if hot || selected {
                        colors.accent
                    } else {
                        colors.control
                    },
                ),
                1.4,
            );
            if t > 0.01 {
                let k = 9. * t;
                c.fill(
                    rect(x + 9. - k, row + 13. - k, 2. * k, 2. * k),
                    5. * t,
                    colors.accent,
                );
                c.icon(
                    x + 9.,
                    row + 13.,
                    CHECK,
                    (12. * t).max(1.) as u16,
                    colors.on_accent,
                );
            }
            c.text(
                rect(x + 29., row, r.w - 61., 26.),
                cta,
                14,
                if selected { colors.accent } else { colors.text },
                Bold,
                Left,
            );
        } else {
            let (symbol, text, ink) = if card.ready {
                (CHECK, "Ya está configurado", colors.accent)
            } else {
                (INFO, "No disponible en este equipo", colors.muted)
            };
            c.icon(x + 9., row + 13., symbol, 15, ink);
            c.text(
                rect(x + 29., row, r.w - 61., 26.),
                text,
                14,
                ink,
                Bold,
                Left,
            );
        }
    }
}

/// Icono, color y acción de cada opción.
pub(super) fn look(colors: &Palette, setting: Setting) -> (&'static str, u32, &'static str) {
    match setting {
        Setting::Capture => ("\u{e714}", colors.purple, "Detener grabación automática"),
        Setting::Reopen => ("\u{e72c}", colors.cyan, "No reabrir mis apps"),
        Setting::Gaming => (GAME, colors.accent, "Activar modo de juego"),
        Setting::Power => (BOOST, colors.orange, "Usar Alto rendimiento"),
        Setting::Windows => ("\u{e8a9}", colors.cyan, "Quitar animaciones de ventanas"),
        Setting::Menus => ("\u{e700}", colors.purple, "Quitar animaciones de menús"),
        Setting::MenuDelay => ("\u{e916}", colors.orange, "Abrir submenús al instante"),
        Setting::Controls => ("\u{e962}", colors.accent, "Desactivar aceleración y atajos"),
        Setting::Windowed => (GAME, colors.accent, "Optimizar juegos en ventana"),
        Setting::Background => ("\u{e9f5}", colors.cyan, "Bloquear apps en segundo plano"),
        Setting::Transparency => ("\u{e790}", colors.purple, "Quitar transparencia"),
        Setting::Suggestions => ("\u{e789}", colors.orange, "Quitar sugerencias"),
        Setting::WebSearch => ("\u{e721}", colors.cyan, "Buscar solo en el equipo"),
        Setting::EndTask => ("\u{e711}", colors.orange, "Mostrar Finalizar tarea"),
        Setting::StorageSense => ("\u{e74d}", colors.accent, "Borrar temporales solo"),
        Setting::Keyboard => ("\u{e765}", colors.accent, "Repetir teclas antes"),
        Setting::Fades => ("\u{e8fd}", colors.purple, "Quitar fundidos"),
        Setting::Taskbar => ("\u{e90e}", colors.cyan, "Barra de tareas sin animación"),
        Setting::Privacy => ("\u{e72e}", colors.purple, "Proteger mis datos"),
    }
}

/// Icono y color de cada recomendación. El color indica si conviene actuar.
fn hint_look(colors: &Palette, hint: &Hint) -> (&'static str, u32) {
    let glyph = match hint.kind {
        Kind::Battery => "\u{e83f}",
        Kind::Refresh => "\u{e7f4}",
        Kind::Resolution => PC,
        Kind::Memory => "\u{e964}",
        Kind::Windows => "\u{e895}",
        Kind::Fine => CHECK,
        Kind::Updates => "\u{e895}",
        Kind::Driver => "\u{e896}",
        Kind::Scheduler => BOOST,
        Kind::Quiet => "\u{e7ed}",
        Kind::Discord => "\u{e8bd}",
        Kind::Gpu => GAME,
        Kind::Port => "\u{e7f4}",
        Kind::Lanes | Kind::Bar => "\u{e950}",
        Kind::Speed | Kind::Channel => "\u{e964}",
        Kind::Paging => "\u{eda2}",
    };
    let accent = match hint.level {
        Level::Good => colors.accent,
        Level::Suggest => colors.orange,
        Level::Info => colors.cyan,
    };
    (glyph, accent)
}
