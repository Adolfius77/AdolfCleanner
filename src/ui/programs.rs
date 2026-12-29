//! Catálogo de programas. Solo se dibujan las filas visibles.
use super::*;
use crate::programs::{Action as Act, DRIVES_PER_PAGE, Entry, Method, Sort, Tab, Volume};
use Command::Program as Do;
pub(super) const FIRST: f32 = 269.;
pub(super) const ROW: f32 = 50.;
fn folder(c: &Canvas, x: f32, y: f32, col: u32) {
    c.polyline(
        &[
            (x - 8., y - 5.5),
            (x - 2.5, y - 5.5),
            (x - 0.5, y - 3.5),
            (x + 8., y - 3.5),
            (x + 8., y + 6.),
            (x - 8., y + 6.),
            (x - 8., y - 5.5),
        ],
        col,
        1.45,
    );
    c.line(x - 8., y - 1., x + 8., y - 1., col, 1.25);
}
const CROSS: &str = "\u{e711}";

fn amount(app: &Entry) -> String {
    app.bytes.map(size).unwrap_or_else(|| "—".into())
}
impl View<'_> {
    fn volume_option(&mut self, x: f32, w: f32, volume: Volume) {
        let colors = self.c.colors;
        let c = self.c;
        let p = &self.state.programs;
        let r = rect(x, 139., w, 37.);
        let selected = p.volume == volume;
        let hot = !selected && !p.busy() && self.target(r, Do(Act::Volume(volume)));
        c.fill(
            r,
            10.,
            self.tone(
                r,
                0,
                if selected {
                    colors.active
                } else if hot {
                    colors.dim
                } else {
                    colors.card
                },
            ),
        );
        c.stroke(
            r,
            10.,
            if selected {
                colors.accent
            } else if hot {
                colors.active_edge
            } else {
                colors.line
            },
            1.,
        );
        let fg = if selected {
            colors.accent
        } else if hot {
            colors.text
        } else {
            colors.sub
        };
        let count = p.matches_in(volume).to_string();
        let badge_w = (c.measure(&count, 12, Bold) + 14.).max(24.);
        let badge = rect(x + w - badge_w - 9., r.y + 8., badge_w, 21.);
        c.tint(
            badge,
            7.,
            if selected { colors.accent } else { colors.sub },
            if selected { 0.16 } else { 0.08 },
        );
        c.plain(badge, &count, 12, fg, Bold, Center);
        let mut tx = x + 13.;
        let mut label = volume.label();
        if let Volume::Drive(letter) = volume {
            if w >= 110. {
                c.icon(x + 21., r.y + r.h / 2., DISK, 16, fg);
                tx = x + 38.;
            }
            let full = crate::i18n::tr(&format!("Disco {letter}:")).into_owned();
            if c.measure(&full, 13, Bold) + 6. < badge.x - tx {
                label = full;
            }
        }
        c.plain(
            rect(tx, r.y, badge.x - tx - 5., r.h),
            &label,
            13,
            fg,
            Bold,
            Left,
        );
    }
    fn volume_bar(&mut self) {
        let p = &self.state.programs;
        let paged = p.drives().len() > DRIVES_PER_PAGE;
        let start = p.drive_page() * DRIVES_PER_PAGE;
        let mut x = X;
        self.volume_option(x, 180., Volume::All);
        x += 188.;
        if paged {
            if start > 0 {
                self.icon_button(rect(x, 140., 34., 34.), LEFT, Do(Act::DrivePage(false)));
            }
            x += 42.;
        }
        let slots = p.drives().len().clamp(1, DRIVES_PER_PAGE);
        let gap = 8.;
        let room = self.w - 188. - 166. - if paged { 84. } else { 0. };
        let width = (room / slots as f32 - gap).min(194.);
        for &letter in p.drives().iter().skip(start).take(DRIVES_PER_PAGE) {
            self.volume_option(x, width, Volume::Drive(letter));
            x += width + gap;
        }
        if paged {
            x = X + 188. + 42. + (width + gap) * slots as f32;
            if start + slots < p.drives().len() {
                self.icon_button(rect(x, 140., 34., 34.), RIGHT, Do(Act::DrivePage(true)));
            }
            x += 42.;
        }
        self.volume_option(x, 166., Volume::Unknown);
    }

    pub(super) fn programs(&mut self) {
        let colors = self.c.colors;
        let c = self.c;
        let s = self.state;
        let p = &s.programs;
        let end = X + self.w;
        self.tab_strip(rect(X, 81., 372., 46.));
        for (left, width, tab) in [
            (4., 110., Tab::Desktop),
            (118., 152., Tab::Store),
            (274., 94., Tab::Traces),
        ] {
            self.tab(
                rect(X + left, 85., width, 38.),
                tab.label(),
                p.tab == tab,
                true,
                Do(Act::Tab(tab)),
            );
        }
        let r = rect(X + 388., 83., self.w - 388., 42.);
        let hot = self.target(rect(r.x, r.y, r.w - 40., 42.), Do(Act::Search));
        c.fill(r, 11., colors.card);
        c.stroke(
            r,
            11.,
            if p.typing {
                colors.accent
            } else if hot {
                colors.active_edge
            } else {
                colors.line
            },
            1.,
        );
        c.icon(
            r.x + 21.,
            104.,
            SEARCH,
            16,
            if p.typing {
                colors.accent
            } else {
                colors.muted
            },
        );
        let field = rect(r.x + 41., r.y, r.w - 86., r.h);
        if p.query.is_empty() {
            c.text(
                field,
                "Buscar por nombre o editor",
                14,
                colors.muted,
                Normal,
                Left,
            );
            if p.typing {
                c.fill(rect(field.x - 3., r.y + 11., 1.5, 20.), 1., colors.accent);
            }
        } else {
            let width = c.layout_width(&p.query, 14, Bold);
            c.clip(field, || {
                c.plain(
                    rect(
                        field.x - (width - field.w + 6.).max(0.),
                        r.y,
                        width + 8.,
                        r.h,
                    ),
                    &p.query,
                    14,
                    colors.text,
                    Bold,
                    Left,
                );
            });
            if p.typing {
                c.fill(
                    rect(
                        field.x + (width + 1.).min(field.w - 3.),
                        r.y + 11.,
                        1.5,
                        20.,
                    ),
                    1.,
                    colors.accent,
                );
            }
        }
        if !p.query.is_empty() || p.typing {
            self.icon_button(rect(end - 36., r.y + 5., 31., 32.), CROSS, Do(Act::Clear));
        }
        self.volume_bar();
        let traces = p.tab == Tab::Traces;
        let (known, total) = p.totals();
        let count = p.filtered.len();
        let count_text = if p.query.is_empty() {
            count.to_string()
        } else {
            format!("{count} / {}", p.count(p.tab))
        };
        let count_text = if let Volume::Drive(letter) = p.volume {
            format!("{letter}:  ·  {count_text}")
        } else {
            count_text
        };
        let label = if traces {
            "Carpetas para revisar"
        } else {
            "Programas instalados"
        };
        let w = c.measure(&crate::i18n::tr(label), 15, Bold);
        let summary = 181.;
        c.text(
            rect(X + 2., summary, w + 5., 34.),
            label,
            15,
            colors.text,
            Bold,
            Left,
        );
        let badge = rect(
            X + w + 13.,
            summary + 5.,
            c.measure(&count_text, 13, Bold) + 22.,
            24.,
        );
        c.fill(badge, 9., colors.active);
        c.plain(badge, &count_text, 13, colors.accent, Bold, Center);
        if known > 0 {
            let x = badge.x + badge.w + 17.;
            let text = if traces {
                "Caché estimada"
            } else {
                "Tamaño registrado"
            };
            let value = size(total);
            let vw = c.measure(&value, 14, Bold);
            c.plain(
                rect(x, summary, vw + 4., 34.),
                &value,
                14,
                colors.cyan,
                Bold,
                Left,
            );
            c.text(
                rect(
                    x + vw + 8.,
                    summary,
                    end - x - vw - if p.can_export() { 278. } else { 163. },
                    34.,
                ),
                text,
                13,
                colors.sub,
                Normal,
                Left,
            );
        }
        if p.can_export() {
            self.button(
                rect(end - 264., summary, 110., 34.),
                "Exportar",
                Ghost,
                Do(Act::Export),
            );
        }
        if p.tab == Tab::Store && p.has_spare() {
            self.button(
                rect(end - 434., summary, 160., 34.),
                "Quitar varias",
                Soft,
                Do(Act::Spare),
            );
        }
        self.button(
            rect(end - 149., summary, 149., 34.),
            "Abrir Windows",
            Ghost,
            Do(Act::System),
        );
        let panel = rect(X, FIRST - 43., self.w, c.h - FIRST + 22.);
        c.panel(panel);
        let sx = end - 400.;
        let drive_x = sx - 74.;
        let dx = end - 285.;
        let fx = end - 172.;
        c.text(
            rect(drive_x, FIRST - 38., 73., 32.),
            "DISCO",
            11,
            colors.muted,
            Bold,
            Left,
        );
        for (x, w, title, sort) in [
            (
                X + 17.,
                drive_x - X - 21.,
                if traces { "CARPETA" } else { "APLICACIÓN" },
                Sort::Name,
            ),
            (
                sx,
                112.,
                if traces { "CACHÉ" } else { "TAMAÑO" },
                Sort::Size,
            ),
            (dx, 109., "FECHA", Sort::Date),
        ] {
            if traces && sort == Sort::Date {
                continue;
            }
            let cell = rect(x, FIRST - 38., w, 32.);
            let hot = self.target(cell, Do(Act::Sort(sort)));
            let selected = p.sort == sort;
            let col = if selected || hot {
                colors.accent
            } else {
                colors.muted
            };
            c.text(
                rect(x + 4., cell.y, w - 20., 32.),
                title,
                11,
                col,
                Bold,
                Left,
            );
            if selected || hot {
                let symbol = if selected && p.descending {
                    "\u{e70d}"
                } else {
                    "\u{e70e}"
                };
                c.icon(
                    (x + 13. + c.measure(&crate::i18n::tr(title), 11, Bold)).min(x + w - 10.),
                    cell.y + 16.,
                    symbol,
                    11,
                    col,
                );
            }
        }
        c.line(X + 16., FIRST - 1., end - 16., FIRST - 1., colors.line, 1.);
        if p.busy() || count == 0 {
            let (glyph, line) = if p.changing {
                (CLOCK, "Esperando el resultado de Windows…")
            } else if p.busy() {
                (REFRESH, "Leyendo los programas instalados…")
            } else if !p.query.is_empty() {
                (SEARCH, "No hay resultados. Prueba con otra palabra.")
            } else if !p.complete() {
                (INFO, "Windows no devolvió la lista completa.")
            } else if p.volume == Volume::Unknown {
                (
                    DISK,
                    "Todas las entradas de esta vista tienen un disco conocido.",
                )
            } else if p.volume != Volume::All {
                (
                    DISK,
                    "No hay resultados en este disco. Prueba con Todos los discos.",
                )
            } else if traces {
                (
                    CLEAN,
                    "Aquí verás las carpetas que queden después de desinstalar.",
                )
            } else {
                (PC, "No hay programas en esta vista.")
            };
            let cy = (FIRST + c.h - 91.) / 2.;
            c.tint(
                rect(X + self.w / 2. - 26., cy - 54., 52., 52.),
                16.,
                colors.accent,
                0.1,
            );
            c.icon(X + self.w / 2., cy - 28., glyph, 24, colors.accent);
            c.text(
                rect(X + 32., cy + 7., self.w - 64., 65.),
                line,
                16,
                colors.sub,
                Wrap,
                Center,
            );
        } else {
            for (row, &i) in p.filtered.iter().skip(s.offset).take(s.rows).enumerate() {
                let Some(app) = p.entry(i) else { continue };
                let y = FIRST + row as f32 * ROW;
                let cy = y + ROW / 2.;
                let inspect = if traces {
                    Act::Folder(i)
                } else {
                    Act::Inspect(i)
                };
                let area = rect(X + 7., y + 1., fx - X - 13., ROW - 2.);
                let hot = self.target(area, Do(inspect));
                c.tint(area, 10., colors.accent, 0.075 * self.glow(area, hot));
                if row > 0 {
                    c.line(X + 18., y, end - 18., y, colors.line, 1.);
                }
                if traces {
                    folder(c, X + 34., cy, colors.orange);
                } else {
                    self.app_icon(X + 20., cy, &app.name, &app.icon);
                }
                let x = X + 59.;
                let name_w = drive_x - x - 9.;
                let hint = if app.publisher.is_empty() {
                    &app.version
                } else {
                    &app.publisher
                };
                c.plain(
                    rect(x, cy - if hint.is_empty() { 14. } else { 22. }, name_w, 26.),
                    &app.name,
                    14,
                    if hot { colors.accent } else { colors.text },
                    Bold,
                    Left,
                );
                c.plain(
                    rect(x, cy + 1., name_w, 21.),
                    hint,
                    12,
                    colors.muted,
                    Normal,
                    Left,
                );
                let tag = rect(drive_x, cy - 11., 35., 22.);
                if app.drive.is_some() {
                    c.tint(tag, 7., colors.accent, 0.10);
                }
                c.plain(
                    tag,
                    &app.volume_name(),
                    13,
                    if app.drive.is_some() {
                        colors.accent
                    } else {
                        colors.muted
                    },
                    Bold,
                    Center,
                );
                c.plain(
                    rect(sx + 4., y, 107., ROW),
                    &amount(app),
                    14,
                    if app.bytes.is_some() {
                        colors.text
                    } else {
                        colors.muted
                    },
                    Normal,
                    Left,
                );
                if !traces {
                    c.plain(
                        rect(dx + 4., y, 100., ROW),
                        &app.when(),
                        13,
                        colors.sub,
                        Normal,
                        Left,
                    );
                }
                if app.folder.is_some() && (!traces || app.can_clean()) {
                    let button = rect(fx, cy - 16., 32., 32.);
                    let hover = self.target(button, Do(Act::Folder(i)));
                    c.tint(button, 9., colors.accent, self.glow(button, hover) * 0.14);
                    folder(
                        c,
                        fx + 16.,
                        cy,
                        if hover { colors.accent } else { colors.muted },
                    );
                }
                let (label, action) = match app.method {
                    Method::Settings => ("En Windows", Act::Inspect(i)),
                    Method::Trace if app.can_clean() => ("Revisar caché", Act::Cleanup(i)),
                    Method::Trace => ("Ver carpeta", Act::Folder(i)),
                    _ => ("Desinstalar", Act::Inspect(i)),
                };
                let btn = rect(end - 132., cy - 16., 116., 32.);
                let over = self.target(btn, Do(action));
                let tint = if matches!(app.method, Method::Trace | Method::Settings) {
                    colors.accent
                } else {
                    colors.red
                };
                c.tint(btn, 9., tint, 0.08 + self.glow(btn, over) * 0.09);
                c.text(btn.label(), label, 13, tint, Bold, Center);
            }
        }
        let bottom = c.h - 80.;
        c.line(X + 16., bottom, end - 16., bottom, colors.line, 1.);
        if !p.busy() {
            self.pagination(c.h - 67.);
        }
        let (msg, col) = if let Some((msg, ok)) = p.note {
            (msg, if ok { colors.accent } else { colors.orange })
        } else if !p.loaded || p.busy() {
            ("Puedes seguir usando la app.", colors.muted)
        } else if !p.complete() {
            ("Windows no devolvió la lista completa.", colors.orange)
        } else if traces {
            ("Revisa las carpetas antes de limpiar la caché.", colors.sub)
        } else {
            (
                "El guion indica un dato que Windows no proporciona.",
                colors.muted,
            )
        };
        c.text(
            rect(X + 165., bottom + 4., self.w - 285., 51.),
            msg,
            12,
            col,
            Wrap,
            Center,
        );
    }

    pub(super) fn program_review(&mut self, app: &Entry) {
        let colors = self.c.colors;
        let c = self.c;
        let x = (c.w - 606.) / 2.;
        let y = (c.h - 438.) / 2.;
        let traces = app.method == Method::Trace;
        let external = app.method == Method::Settings;
        let (title, detail, action) = match app.method {
            Method::Settings => (
                "Continuar en Windows",
                "Este programa requiere su propio asistente. Busca el nombre en Aplicaciones instaladas y confirma allí. Después, pulsa Actualizar.",
                "Abrir Windows",
            ),
            Method::Trace => (
                "¿Enviar caché a la Papelera?",
                "Solo se moverán archivos .tmp y .cache de la carpeta Cache. Conserva la carpeta y los demás archivos. Comprueba que no pertenezcan a otra aplicación.",
                "Mover a la Papelera",
            ),
            Method::Store => (
                "¿Desinstalar esta app?",
                "Windows quitará esta app de tu cuenta. Puedes perder sus datos locales. Guarda tu trabajo antes de continuar.",
                "Desinstalar",
            ),
            _ => (
                "¿Desinstalar este programa?",
                "Se abrirá el desinstalador. Guarda tu trabajo y revisa sus opciones. Al terminar buscaremos posibles restos sin borrarlos.",
                "Desinstalar",
            ),
        };
        c.panel(rect(x, y, 606., 438.));
        c.icon(
            x + 38.,
            y + 37.,
            if external { PC } else { UNINSTALL },
            21,
            if external { colors.accent } else { colors.red },
        );
        c.text(
            rect(x + 64., y + 13., 518., 46.),
            title,
            22,
            colors.text,
            Heavy,
            Left,
        );
        c.fill(rect(x + 22., y + 72., 562., 202.), 12., colors.inset);
        self.app_icon(x + 38., y + 104., &app.name, &app.icon);
        let disk = app
            .drive
            .map(|letter| Volume::Drive(letter).label())
            .unwrap_or_else(|| Volume::Unknown.label());
        let dw = c.measure(&disk, 13, Bold) + 24.;
        let badge = rect(x + 566. - dw, y + 89., dw, 26.);
        c.fill(badge, 8., colors.active);
        c.plain(badge, &disk, 13, colors.accent, Bold, Center);
        c.plain(
            rect(x + 78., y + 84., 476. - dw, 35.),
            &app.name,
            17,
            colors.text,
            Bold,
            Left,
        );
        let method = crate::i18n::tr(app.source()).into_owned();
        let location = app
            .folder
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "—".into());
        let target = match &app.method {
            Method::Wizard(path, _) => path.display().to_string(),
            Method::Trace => format!("{}\\Cache", location),
            Method::Store | Method::Msi(_) | Method::Settings => app.key.clone(),
        };
        let labels = if traces {
            ["Origen", "Caché estimada", "Carpeta", "Ruta de caché"]
        } else {
            ["Editor", "Versión", "Método", "Origen"]
        };
        let values = if traces {
            [method, amount(app), location, target]
        } else {
            [app.publisher.clone(), app.version.clone(), method, target]
        };
        for (i, (label, value)) in labels.into_iter().zip(values).enumerate() {
            let row = y + 125. + i as f32 * 34.;
            c.text(
                rect(x + 38., row, 128., 32.),
                label,
                13,
                colors.muted,
                Bold,
                Left,
            );
            c.plain(
                rect(x + 176., row, 392., 32.),
                if value.is_empty() { "—" } else { &value },
                12,
                colors.sub,
                if i == 3 { Wrap } else { Normal },
                Left,
            );
        }
        c.text(
            rect(x + 27., y + 278., 552., 76.),
            detail,
            14,
            colors.sub,
            Wrap,
            Left,
        );
        self.button(
            rect(x + 24., y + 370., 140., 43.),
            "Cancelar",
            Secondary,
            Command::Cancel,
        );
        self.button(
            rect(x + 358., y + 370., 224., 43.),
            action,
            if external { Primary } else { Danger },
            Command::Confirm,
        );
    }
}
