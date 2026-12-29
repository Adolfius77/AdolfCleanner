//! Pestaña Discos de Limpieza: qué ocupa cada unidad y qué se puede borrar.
use super::*;
use crate::{
    disk::{Filter, KINDS, Kind, Safety, Tip, View as Tab, now},
    i18n::{percent, whole},
};
use std::sync::atomic::Ordering;

/// Altura de cada fila y posición de la lista según la vista.
const ROW: f32 = 50.;
const ADVICE_ROW: f32 = 61.;
pub(super) fn row_height(s: &State) -> f32 {
    if s.disk.view == Tab::Advice {
        ADVICE_ROW
    } else {
        ROW
    }
}
pub(super) const LIST: f32 = 357.;
pub(super) fn first_row(s: &State) -> f32 {
    if s.disk.report().is_some() && s.disk.view != Tab::Advice {
        LIST + 46.
    } else {
        LIST + 4.
    }
}

fn color(colors: &Palette, kind: Kind) -> u32 {
    match kind {
        Kind::Games => colors.accent,
        Kind::Videos => colors.purple,
        Kind::Images => colors.cyan,
        Kind::Music => colors.pink,
        Kind::Documents => 0xf2d66b,
        Kind::Archives => colors.orange,
        Kind::Programs => 0x8b93a1,
        Kind::AppData => colors.indigo,
        Kind::System => 0x5d636d,
        Kind::Other => 0x454a53,
    }
}

fn safety(colors: &Palette, s: Safety) -> (&'static str, u32) {
    match s {
        Safety::Safe => ("Seguro", colors.accent),
        Safety::Review => ("Revisa", colors.orange),
        Safety::Keep => ("No borrar", colors.muted),
    }
}

fn age(days: u64) -> String {
    match days {
        0 => "Hoy".into(),
        1 => "Ayer".into(),
        2..=59 => format!("Hace {days} días"),
        60..=729 => format!("Hace {} meses", days / 30),
        _ => format!("Hace {} años", days / 365),
    }
}

impl View<'_> {
    /// Pestañas superiores de Limpieza, en el orden del recorrido: analizar el
    /// disco, revisar los archivos uno a uno y recuperar lo resguardado.
    pub(super) fn clean_tabs(&mut self) {
        let s = self.state;
        self.tab_strip(rect(X, TOP - 3., 358., 46.));
        for (left, width, tab, title) in [
            (X + 4., 84., None, "Discos"),
            (X + 92., 146., Some(false), "Revisar archivos"),
            (X + 242., 112., Some(true), "Resguardo"),
        ] {
            let r = rect(left, TOP + 1., width, 38.);
            let active = match tab {
                None => s.disks,
                Some(saved) => !s.disks && s.saved == saved,
            };
            let cmd = match tab {
                None => Command::Disks,
                Some(saved) => Command::Scan(saved),
            };
            self.tab(r, title, active, tab.is_none() || !s.busy(), cmd);
        }
    }

    pub(super) fn disks(&mut self) {
        let colors = self.c.colors;
        let s = self.state;
        let d = &s.disk;
        let c = self.c;
        let w = self.w;
        let end = X + w;
        self.clean_tabs();
        if d.scanning() {
            self.button(
                rect(end - 120., TOP, 120., 40.),
                "Detener",
                Secondary,
                Command::DiskCancel,
            );
        } else if !d.busy() && !d.drives.is_empty() {
            let letter = d.selected;
            self.action(
                rect(end - 160., TOP, 160., 40.),
                &format!("Analizar {letter}:"),
                SEARCH,
                Command::DiskScan(Some(letter)),
            );
            // Cabe junto a las pestañas desde el ancho mínimo de la ventana.
            if d.drives.len() > 1 && w >= 724. {
                self.button(
                    rect(end - 316., TOP, 148., 40.),
                    "Todos los discos",
                    Secondary,
                    Command::DiskScan(None),
                );
            }
        }
        self.drive_chips();
        if d.scanning() {
            return self.disk_progress();
        }
        if d.report().is_none() {
            return self.disk_intro();
        }
        self.disk_summary();
        self.disk_tabs();
        let h = c.h - LIST - 62.;
        c.panel(rect(X, LIST, w, h));
        match d.view {
            Tab::Advice => self.advice_rows(),
            Tab::Folders => self.folder_rows(),
            Tab::Files => self.file_rows(),
        }
        self.pagination(c.h - 50.);
        if d.view == Tab::Files && s.total() > 0 && d.picked.is_empty() {
            c.text(
                rect(X + 155., c.h - 52., w - 270., 38.),
                "Marca los archivos que ya no necesitas. Irán a la Papelera.",
                13,
                colors.sub,
                Wrap,
                Center,
            );
        }
    }

    fn drive_chips(&mut self) {
        let colors = self.c.colors;
        let s = self.state;
        let d = &s.disk;
        let c = self.c;
        let n = d.drives.len().max(1) as f32;
        let gap = 10.;
        let width = ((self.w - gap * (n - 1.)) / n).min(260.);
        for (i, drive) in d.drives.iter().enumerate() {
            let r = rect(X + i as f32 * (width + gap), 141., width, 56.);
            let active = drive.letter == d.selected;
            let hot = !active && !d.busy() && self.target(r, Command::DiskPick(drive.letter));
            let bg = if active {
                colors.active
            } else if hot {
                colors.dim
            } else {
                colors.card
            };
            c.fill(r, 10., self.tone(r, 0, bg));
            c.stroke(
                r,
                10.,
                self.tone(
                    r,
                    2,
                    if active {
                        colors.active_edge
                    } else {
                        colors.line
                    },
                ),
                1.,
            );
            c.icon(
                r.x + 22.,
                r.y + 21.,
                DISK,
                17,
                if active { colors.accent } else { colors.sub },
            );
            c.plain(
                rect(r.x + 40., r.y + 6., r.w - 48., 24.),
                &drive.title(),
                13,
                colors.text,
                Bold,
                Left,
            );
            let mark = if d.analyzed(drive.letter) {
                " · analizado"
            } else {
                ""
            };
            c.text(
                rect(r.x + 40., r.y + 26., r.w - 48., 16.),
                &format!("{} libres de {}{mark}", size(drive.free), size(drive.total)),
                11,
                colors.muted,
                Normal,
                Left,
            );
            let bar = rect(r.x + 14., r.y + 46., r.w - 28., 4.);
            c.fill(bar, 2., colors.track);
            let used = drive.used() as f32 / drive.total.max(1) as f32;
            let fill = if used > 0.9 {
                colors.red
            } else if active {
                colors.accent
            } else {
                0x8b93a1
            };
            c.fill(
                rect(bar.x, bar.y, bar.w * used.clamp(0.02, 1.), 4.),
                2.,
                fill,
            );
        }
    }

    fn disk_intro(&mut self) {
        let colors = self.c.colors;
        let s = self.state;
        let c = self.c;
        let w = self.w;
        let y = 213.;
        c.panel(rect(X, y, w, c.h - y - 28.));
        let cy = y + (c.h - y - 28.) / 2. - 95.;
        c.fill(
            rect(X + w / 2. - 35., cy - 35., 70., 70.),
            19.,
            colors.active,
        );
        c.icon(X + w / 2., cy, DISK, 30, colors.accent);
        let name = s.disk.drive().map_or_else(
            || "tus discos".into(),
            |d| format!("el disco {}", d.short()),
        );
        c.text(
            rect(X + 40., cy + 52., w - 80., 40.),
            &format!("Descubre qué ocupa {name}"),
            23,
            colors.text,
            Bold,
            Center,
        );
        c.text(
            rect(X + (w - 560.).max(0.) / 2., cy + 96., w.min(560.), 66.),
            "AdolfCleanner revisa todas las carpetas y te muestra cuánto ocupan tus juegos, videos, fotos, documentos y programas. Después te dice qué puedes borrar sin riesgo y qué conviene conservar.",
            15,
            colors.sub,
            Wrap,
            Center,
        );
        c.text(
            rect(X + 24., cy + 172., w - 48., 30.),
            "Solo se leen nombres y tamaños. Nada se borra sin tu confirmación.",
            14,
            colors.accent,
            Bold,
            Center,
        );
    }

    fn disk_progress(&mut self) {
        let colors = self.c.colors;
        let s = self.state;
        let d = &s.disk;
        let c = self.c;
        let w = self.w;
        let y = 213.;
        c.panel(rect(X, y, w, c.h - y - 28.));
        let p = &d.progress;
        let letter = p.letter();
        let used = d
            .drives
            .iter()
            .find(|x| x.letter == letter)
            .map_or(1, |x| x.used().max(1));
        let bytes = p.bytes.load(Ordering::Relaxed);
        let files = p.files.load(Ordering::Relaxed);
        let ratio = (bytes as f32 / used as f32).clamp(0.01, 0.99);
        let cy = y + (c.h - y - 28.) / 2. - 80.;
        c.fill(
            rect(X + w / 2. - 35., cy - 35., 70., 70.),
            19.,
            colors.active,
        );
        c.icon(X + w / 2., cy, CLOCK, 30, colors.accent);
        let title = if p.cancelled() {
            "Deteniendo…".to_string()
        } else {
            format!("Analizando el disco {letter}:…")
        };
        c.text(
            rect(X + 40., cy + 52., w - 80., 40.),
            &title,
            23,
            colors.text,
            Bold,
            Center,
        );
        let bar = rect(X + (w - 420.) / 2., cy + 104., 420., 8.);
        c.fill(bar, 4., colors.track);
        let ratio = c.motion.drift("scan-bar", ratio, SOFT);
        c.fill(rect(bar.x, bar.y, bar.w * ratio, 8.), 4., colors.accent);
        c.text(
            rect(X + 40., cy + 122., w - 80., 28.),
            &format!("{} archivos · {} revisados", whole(files), size(bytes)),
            14,
            colors.sub,
            Normal,
            Center,
        );
        c.text(
            rect(X + 40., cy + 156., w - 80., 28.),
            "Puedes seguir usando AdolfCleanner mientras tanto.",
            13,
            colors.muted,
            Normal,
            Center,
        );
    }

    fn disk_summary(&mut self) {
        let colors = self.c.colors;
        let s = self.state;
        let Some(r) = s.disk.report() else {
            return;
        };
        let c = self.c;
        let w = self.w;
        let card = rect(X, 209., w, 92.);
        c.fill(card, 12., colors.card);
        c.stroke(card, 12., colors.line, 1.);
        let drive = &r.drive;
        c.text(
            rect(X + 18., 216., w * 0.6, 28.),
            &format!(
                "{} en uso · {} libres de {}",
                size(drive.used()),
                size(drive.free),
                size(drive.total)
            ),
            16,
            colors.text,
            Bold,
            Left,
        );
        let mut note = format!("{} archivos · {:.0} s", whole(r.count), r.seconds.max(1.));
        if r.cancelled {
            note.push_str(" · incompleto");
        }
        c.text(
            rect(X + w * 0.6, 216., w * 0.4 - 18., 28.),
            &note,
            12,
            colors.muted,
            Normal,
            Right,
        );
        // Barra con todo el disco: tipos de contenido, zona protegida y libre.
        let bar = rect(X + 18., 250., w - 36., 12.);
        c.fill(bar, 6., colors.line);
        let total = drive.total.max(1) as f32;
        let mut x = bar.x;
        let mut parts: Vec<(u32, u64)> = KINDS
            .iter()
            .map(|&k| {
                (
                    color(colors, k),
                    r.kinds[KINDS.iter().position(|x| *x == k).unwrap_or(9)],
                )
            })
            .collect();
        parts.push((colors.hidden, r.hidden()));
        for (col, bytes) in parts {
            let width = bar.w * bytes as f32 / total;
            if width >= 1. {
                c.fill(rect(x, bar.y, width.min(bar.x + bar.w - x), 12.), 2., col);
                x += width;
            }
        }
        // Leyenda: tipos ordenados de mayor a menor que quepan en una línea.
        let mut legend: Vec<(u32, &str, u64)> = KINDS
            .iter()
            .enumerate()
            .map(|(i, &k)| (color(colors, k), k.title(), r.kinds[i]))
            .filter(|l| l.2 > 0)
            .collect();
        if r.hidden() > drive.total / 100 {
            legend.push((colors.hidden, "Protegido por Windows", r.hidden()));
        }
        legend.sort_by_key(|l| std::cmp::Reverse(l.2));
        let mut x = X + 18.;
        for (col, name, bytes) in legend {
            let name = crate::i18n::tr(name);
            let width = if name.chars().count() > 14 {
                214.
            } else {
                150.
            };
            if x + width > X + w - 10. {
                break;
            }
            c.dot(x + 5., 283., 4.5, col);
            c.plain(
                rect(x + 15., 271., width - 18., 24.),
                &format!("{name} {}", size(bytes)),
                12,
                colors.sub,
                Normal,
                Left,
            );
            x += width;
        }
    }

    fn disk_tabs(&mut self) {
        let colors = self.c.colors;
        let s = self.state;
        let d = &s.disk;
        let c = self.c;
        let end = X + self.w;
        let y = 313.;
        let mut left = X;
        let mut mark = (X, 0.);
        for (tab, title, width) in [
            (Tab::Advice, "Recomendaciones", 150.),
            (Tab::Folders, "Carpetas", 104.),
            (Tab::Files, "Archivos grandes", 150.),
        ] {
            let r = rect(left, y, width, 34.);
            let active = d.view == tab;
            let hot = !active && self.target(r, Command::DiskView(tab));
            let on = c
                .motion
                .ease(("tab-on", r.x.to_bits()), active as u8 as f32, QUICK);
            c.tint(r, 8., colors.dim, on);
            c.tint(r, 8., colors.dim, self.glow(r, hot) * (1. - on));
            c.text(
                r,
                title,
                13,
                self.tone(r, 1, if active { colors.text } else { colors.muted }),
                Bold,
                Center,
            );
            if active {
                mark = (r.x + 18., width - 36.);
            }
            left += width + 6.;
        }
        // El subrayado se desliza hasta la pestaña elegida.
        let mx = c.motion.ease("tab-x", mark.0, SOFT);
        let mw = c.motion.ease("tab-w", mark.1, SOFT);
        c.fill(rect(mx, y + 31., mw, 3.), 1.5, colors.accent);
        let room = end - left - 10.;
        match d.view {
            Tab::Advice => {
                let (bytes, _) = d.safe_total();
                if bytes > 0 && !d.busy() && room > 200. {
                    let width = room.min(270.);
                    self.button(
                        rect(end - width, y - 2., width, 38.),
                        &format!("Revisar limpieza · {}", size(bytes)),
                        Primary,
                        Command::DiskClean(None),
                    );
                }
            }
            Tab::Files if !d.picked.is_empty() && !d.busy() && room > 200. => {
                let width = room.min(300.);
                self.button(
                    rect(end - width, y - 2., width, 38.),
                    &format!(
                        "Mover {} a la Papelera · {}",
                        d.picked.len(),
                        size(d.picked_bytes())
                    ),
                    Danger,
                    Command::DiskRecycle,
                );
            }
            _ => {}
        }
        if d.busy() {
            c.text(
                rect(end - 220., y, 220., 34.),
                "Liberando espacio…",
                14,
                colors.accent,
                Bold,
                Right,
            );
        }
    }

    fn advice_rows(&mut self) {
        let colors = self.c.colors;
        let s = self.state;
        let d = &s.disk;
        let Some(r) = d.report() else {
            return;
        };
        let c = self.c;
        let w = self.w;
        let end = X + w;
        let top = first_row(s);
        for (i, g) in r.groups.iter().enumerate().skip(s.offset).take(s.rows) {
            let y = top + (i - s.offset) as f32 * ADVICE_ROW;
            let mid = y + ADVICE_ROW / 2.;
            if i > s.offset {
                c.line(X + 16., y, end - 16., y, colors.line, 1.);
            }
            let (tag, col) = if g.tip == Tip::RecycleBin {
                ("Permanente", colors.red)
            } else {
                safety(colors, g.tip.safety())
            };
            let pill = rect(X + 16., mid - 11., 82., 22.);
            c.tint(pill, 11., col, 0.14);
            c.text(pill, tag, 11, col, Bold, Center);
            let text_w = w - 404.;
            c.text(
                rect(X + 112., y + 4., text_w, 21.),
                g.tip.title(),
                14,
                colors.text,
                Bold,
                Left,
            );
            c.text(
                rect(X + 112., y + 24., text_w, 33.),
                g.tip.detail(),
                12,
                colors.muted,
                Wrap,
                Left,
            );
            // Los grupos que también se pueden revisar uno a uno llevan a esa lista.
            if matches!(g.tip, Tip::Temp | Tip::Crashes) && !d.busy() && !s.busy() {
                self.icon_button(
                    rect(end - 170., mid - 17., 34., 34.),
                    FILE,
                    Command::Scan(false),
                );
            }
            c.text(
                rect(end - 278., y, 98., ADVICE_ROW),
                &size(g.bytes),
                15,
                if g.tip.safety() == Safety::Keep {
                    colors.sub
                } else {
                    colors.text
                },
                Bold,
                Right,
            );
            let button = rect(end - 128., mid - 17., 112., 34.);
            let label = match g.tip {
                Tip::RecycleBin => Some(("Vaciar", Command::DiskClean(Some(g.tip)))),
                _ if g.tip.safety() == Safety::Safe => {
                    Some(("Limpiar", Command::DiskClean(Some(g.tip))))
                }
                Tip::OldDownloads | Tip::Unused => Some(("Revisar", Command::DiskReview(g.tip))),
                Tip::Updates => Some(("Abrir Windows", Command::DiskReview(g.tip))),
                Tip::Programs => Some(("Ver apps", Command::DiskReview(g.tip))),
                _ => None,
            };
            if let Some((label, cmd)) = label
                && !d.busy()
            {
                self.button(button, label, Secondary, cmd);
            } else if label.is_none() {
                c.icon(end - 72., mid, SHIELD, 15, colors.muted);
            }
        }
        if r.groups.is_empty() {
            c.text(
                rect(X + 20., top + 30., w - 40., 60.),
                "No encontramos nada que se pueda borrar en este disco.",
                16,
                colors.text,
                Bold,
                Center,
            );
        }
    }

    fn folder_rows(&mut self) {
        let colors = self.c.colors;
        let s = self.state;
        let d = &s.disk;
        let Some(r) = d.report() else {
            return;
        };
        let c = self.c;
        let w = self.w;
        let end = X + w;
        let node = &r.nodes[d.folder as usize];
        // Barra de ruta.
        let y = LIST + 6.;
        if d.folder != 0 {
            self.icon_button(rect(X + 10., y, 34., 34.), LEFT, Command::DiskUp);
        }
        let path = r.path(d.folder).display().to_string();
        let text_x = if d.folder != 0 { X + 54. } else { X + 16. };
        c.plain(
            rect(text_x, y, w - (text_x - X) - 230., 34.),
            &format!("{path}  ·  {}", size(node.size)),
            14,
            colors.text,
            Bold,
            Left,
        );
        self.button(
            rect(end - 212., y, 200., 34.),
            "Abrir en el Explorador",
            Ghost,
            Command::DiskReveal(None),
        );
        c.line(X + 12., LIST + 45., end - 12., LIST + 45., colors.line, 1.);
        let top = first_row(s);
        let parent = node.size.max(1) as f32;
        for (row, &id) in node.children.iter().enumerate().skip(s.offset).take(s.rows) {
            let n = &r.nodes[id as usize];
            let y = top + (row - s.offset) as f32 * ROW;
            let rr = rect(X + 6., y + 1., w - 12., ROW - 2.);
            let open = !n.children.is_empty();
            let hot = open && self.target(rr, Command::DiskOpen(id));
            c.tint(rr, 8., colors.dim, self.glow(rr, hot));
            c.icon(
                X + 28.,
                y + ROW / 2.,
                "\u{f12b}",
                16,
                if n.zone.label().is_some() {
                    colors.muted
                } else {
                    colors.orange
                },
            );
            let name_w = w - 470.;
            c.plain(
                rect(X + 50., y, name_w, ROW),
                &n.name,
                14,
                colors.text,
                Bold,
                Left,
            );
            let mut tag_x = end - 412.;
            if let Some(zone) = n.zone.label().filter(|_| {
                r.nodes
                    .get(n.parent as usize)
                    .is_none_or(|p| p.zone != n.zone)
            }) {
                let pill = rect(tag_x, y + 14., 96., 22.);
                c.tint(pill, 11., colors.muted, 0.14);
                c.text(pill, zone, 11, colors.sub, Bold, Center);
            } else if n.denied {
                c.text(
                    rect(tag_x, y, 96., ROW),
                    "Sin acceso",
                    11,
                    colors.muted,
                    Normal,
                    Left,
                );
            }
            tag_x += 108.;
            let share = n.size as f32 / parent;
            let bar = rect(tag_x, y + 22., 120., 6.);
            c.fill(bar, 3., colors.track);
            c.fill(
                rect(bar.x, bar.y, bar.w * share.clamp(0.01, 1.), 6.),
                3.,
                colors.accent,
            );
            c.text(
                rect(tag_x + 126., y, 44., ROW),
                &percent(format_args!("{:.0}", share * 100.)),
                12,
                colors.muted,
                Normal,
                Right,
            );
            c.text(
                rect(end - 128., y, 90., ROW),
                &size(n.size),
                14,
                colors.text,
                Bold,
                Right,
            );
            if open {
                c.icon(
                    end - 22.,
                    y + ROW / 2.,
                    RIGHT,
                    12,
                    self.tone(rr, 1, if hot { colors.accent } else { colors.muted }),
                );
            }
        }
        if node.children.is_empty() {
            let msg = if node.denied {
                "Windows no permite ver el contenido de esta carpeta."
            } else {
                "Esta carpeta no tiene subcarpetas."
            };
            c.text(
                rect(X + 20., top + 20., w - 40., 50.),
                msg,
                15,
                colors.sub,
                Normal,
                Center,
            );
        }
    }

    fn file_rows(&mut self) {
        let colors = self.c.colors;
        let s = self.state;
        let d = &s.disk;
        let Some(r) = d.report() else {
            return;
        };
        let c = self.c;
        let w = self.w;
        let end = X + w;
        let y = LIST + 6.;
        let mut left = X + 10.;
        for filter in [Filter::All, Filter::Downloads, Filter::Unused] {
            let width = if filter == Filter::All { 70. } else { 160. };
            let rr = rect(left, y, width, 34.);
            let active = d.filter == filter;
            let hot = !active && self.target(rr, Command::DiskFilter(filter));
            let bg = if active {
                colors.active
            } else if hot {
                colors.track
            } else {
                colors.dim
            };
            c.fill(rr, 17., self.tone(rr, 0, bg));
            c.text(
                rr,
                filter.label(),
                12,
                if active { colors.accent } else { colors.sub },
                Bold,
                Center,
            );
            left += width + 8.;
        }
        let rows = d.file_rows();
        if !rows.is_empty() && !d.busy() && end - left > 190. {
            let all = rows.iter().all(|i| d.picked.contains(i));
            self.button(
                rect(end - 172., y, 160., 34.),
                if all {
                    "Desmarcar todo"
                } else {
                    "Seleccionar todo"
                },
                Ghost,
                Command::SelectAll,
            );
        }
        c.line(X + 12., LIST + 45., end - 12., LIST + 45., colors.line, 1.);
        let top = first_row(s);
        let today = now();
        for (row, &i) in rows.iter().enumerate().skip(s.offset).take(s.rows) {
            let f = &r.files[i];
            let y = top + (row - s.offset) as f32 * ROW;
            let picked = d.picked.contains(&i);
            let rr = rect(X + 6., y + 1., w - 60., ROW - 2.);
            let hot = !d.busy() && self.target(rr, Command::DiskToggle(i));
            let on = c
                .motion
                .ease(("pick", rr.y.to_bits()), picked as u8 as f32, QUICK);
            c.tint(rr, 8., colors.dim, self.glow(rr, hot) * (1. - on));
            c.tint(rr, 8., colors.warning_bg, on);
            let cb = rect(X + 18., y + 16., 18., 18.);
            if picked {
                c.fill(cb, 5., colors.orange);
                c.icon(cb.x + 9., cb.y + 9., CHECK, 12, colors.on_accent);
            } else {
                c.stroke(cb, 5., colors.control, 1.4);
            }
            let name_w = w - 420.;
            c.plain(
                rect(X + 50., y + 5., name_w, 22.),
                &f.name(),
                14,
                colors.text,
                Bold,
                Left,
            );
            c.plain(
                rect(X + 50., y + 25., name_w, 20.),
                &f.folder(),
                11,
                colors.muted,
                Normal,
                Left,
            );
            c.text(
                rect(end - 362., y, 110., ROW),
                f.kind.title(),
                12,
                colors.sub,
                Normal,
                Left,
            );
            c.text(
                rect(end - 252., y, 110., ROW),
                &age(f.days(today)),
                12,
                colors.sub,
                Normal,
                Left,
            );
            c.text(
                rect(end - 146., y, 86., ROW),
                &size(f.size),
                14,
                colors.text,
                Bold,
                Right,
            );
            let reveal = rect(end - 48., y + 6., 38., 38.);
            let hover = self.target(reveal, Command::DiskReveal(Some(i)));
            c.icon(
                end - 29.,
                y + ROW / 2.,
                "\u{ed25}",
                16,
                if hover { colors.accent } else { colors.muted },
            );
        }
        if rows.is_empty() {
            c.text(
                rect(X + 20., top + 20., w - 40., 50.),
                "No hay archivos grandes que cumplan este filtro.",
                15,
                colors.sub,
                Normal,
                Center,
            );
        }
    }

    pub(super) fn disk_dialog(
        &self,
        d: &Dialog,
    ) -> Option<(
        &'static str,
        &'static str,
        String,
        String,
        &'static str,
        bool,
    )> {
        let s = self.state;
        match d {
            Dialog::DiskClean(tips, bytes) => {
                let names: Vec<&str> = tips.iter().map(|t| t.title()).collect();
                let bin = tips.contains(&Tip::RecycleBin);
                let only_bin = bin && tips.len() == 1;
                let detail = if only_bin {
                    "Se vaciará la Papelera de este disco. Esta acción es permanente y Restaurar todo no recupera los archivos."
                } else if bin {
                    "También se vaciará la Papelera de este disco. Los archivos eliminados no se pueden recuperar con Restaurar todo. Se omiten los archivos en uso."
                } else {
                    "Se eliminarán los archivos de las categorías indicadas. Se omiten los archivos en uso. Este borrado es permanente."
                };
                Some((
                    CLEAN,
                    if only_bin {
                        "Vaciar la Papelera"
                    } else {
                        "Liberar espacio"
                    },
                    format!(
                        "{} · disco {}:\n{}",
                        size(*bytes),
                        s.disk.selected,
                        names.join(", ")
                    ),
                    detail.into(),
                    if only_bin { "Vaciar" } else { "Eliminar" },
                    true,
                ))
            }
            Dialog::DiskRecycle(n, bytes) => {
                let sample = s
                    .disk
                    .report()
                    .map(|r| {
                        s.disk
                            .picked
                            .iter()
                            .filter_map(|&i| r.files.get(i))
                            .take(3)
                            .map(|f| f.name())
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();
                let more = if *n > 3 {
                    format!(" y {} más", n - 3)
                } else {
                    String::new()
                };
                let noun = if *n == 1 { "archivo" } else { "archivos" };
                Some((
                    FILE,
                    "Mover a la Papelera",
                    format!("{n} {noun} · {}\n{sample}{more}", size(*bytes)),
                    "Podrás recuperarlos desde la Papelera. El espacio se libera al vaciarla. Si alguno no cabe en la Papelera, Windows te preguntará antes de borrarlo.".into(),
                    "Mover",
                    true,
                ))
            }
            _ => None,
        }
    }
}
