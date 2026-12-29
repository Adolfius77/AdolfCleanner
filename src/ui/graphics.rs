use super::*;
use crate::games::{Game, Preset};

pub(super) const FIRST: f32 = 223.;
pub(super) const ROW: f32 = 62.;

/// Perfil y textos con los que se revisa el archivo de un juego.
pub(super) struct Sheet {
    pub preset: Preset,
    pub title: &'static str,
    pub info: &'static str,
    pub confirm: &'static str,
}

impl View<'_> {
    pub(super) fn graphics(&mut self) {
        let colors = self.c.colors;
        let c = self.c;
        let s = self.state;
        let lib = &s.library;
        let w = self.w;
        let end = X + w;
        let fast = lib.preset == Preset::Fast;
        c.panel(rect(X, TOP, w, 111.));
        c.text(
            rect(X + 22., TOP + 12., w - 346., 33.),
            "Calidad por juego",
            20,
            colors.text,
            Heavy,
            Left,
        );
        let desc = if fast {
            "Hasta 70 % de resolución interna y efectos al mínimo. La imagen puede perder nitidez."
        } else {
            "Hasta 85 % de resolución interna y efectos moderados. Se conservan los valores inferiores."
        };
        c.text(
            rect(X + 22., TOP + 47., w - 341., 53.),
            desc,
            14,
            colors.sub,
            Wrap,
            Left,
        );
        // Con varios juegos por mejorar, un solo botón los prepara todos.
        let ready = if lib.busy() { 0 } else { lib.ready().len() };
        let tabs = if ready > 1 { TOP + 13. } else { TOP + 34. };
        if ready > 1 {
            self.button(
                rect(end - 305., TOP + 63., 283., 36.),
                &format!("Optimizar los {ready} juegos"),
                Primary,
                Command::ReviewGames,
            );
        }
        self.tab_strip(rect(end - 305., tabs, 283., 43.));
        self.tab(
            rect(end - 301., tabs + 4., 137., 35.),
            "Equilibrado",
            !fast,
            true,
            Command::Preset(Preset::Balanced),
        );
        self.tab(
            rect(end - 163., tabs + 4., 137., 35.),
            "Más FPS",
            fast,
            true,
            Command::Preset(Preset::Fast),
        );
        let rows = s.rows.min(lib.games.len());
        c.panel(rect(X, FIRST - 9., w, rows.max(3) as f32 * ROW + 18.));
        if lib.games.is_empty() {
            c.icon(X + w / 2., FIRST + 47., GAME, 29, colors.accent);
            c.text(
                rect(X + 18., FIRST + 70., w - 36., 39.),
                if lib.busy() {
                    "Buscando juegos…"
                } else {
                    "Sin configuraciones compatibles"
                },
                18,
                colors.text,
                Bold,
                Center,
            );
            c.text(
                rect(X + 18., FIRST + 110., w - 36., 45.),
                if lib.busy() {
                    ""
                } else {
                    "Funciona con Fortnite, Minecraft, League of Legends, Counter-Strike 2, GTA V, FiveM, Roblox, Apex, Rocket League, Dota 2, Deadlock y juegos de Unreal."
                },
                14,
                colors.sub,
                Wrap,
                Center,
            );
        }
        for (i, game) in lib.games.iter().enumerate().skip(s.offset).take(s.rows) {
            let y = FIRST + (i - s.offset) as f32 * ROW;
            if i > s.offset {
                c.line(X + 24., y, end - 24., y, colors.line, 1.);
            }
            let color = if game.locked() || game.damaged || game.conflict {
                colors.orange
            } else if game.saved() {
                colors.indigo
            } else {
                colors.accent
            };
            let count = game.change_count(lib.preset);
            let label = if game.damaged {
                "Revisa el respaldo del juego"
            } else if game.locked() {
                "Solo lectura"
            } else if game.conflict {
                "Hay cambios posteriores"
            } else if game.saved() {
                "Perfil aplicado"
            } else if count == 0 {
                "Sin cambios"
            } else {
                "Disponible"
            };
            let tile = rect(X + 20., y + 12., 38., 38.);
            if !c.app_image(tile.inset(3.), self.logo_of(game)) {
                c.tint(tile, 12., color, 0.13);
                let glyph = if game.saved() { REFRESH } else { GAME };
                c.icon(X + 39., y + 31., glyph, 18, color);
            }
            let name = game.title();
            let subtitle = if game.locked() || game.damaged {
                "Configuración protegida".into()
            } else if game.saved() {
                "Respaldo disponible".into()
            } else if count == 0 {
                "Calidad igual o inferior".into()
            } else if count == 1 {
                "1 cambio propuesto".into()
            } else {
                format!("{count} cambios propuestos")
            };
            c.plain(
                rect(X + 72., y + 6., w * 0.33, 26.),
                name,
                16,
                colors.text,
                Bold,
                Left,
            );
            c.text(
                rect(X + 72., y + 31., w * 0.33, 22.),
                &subtitle,
                12,
                colors.muted,
                Normal,
                Left,
            );
            let available = !lib.busy() && game.available(lib.preset);
            if available {
                self.button(
                    rect(end - 149., y + 13., 127., 36.),
                    if game.saved() { "Restaurar" } else { "Revisar" },
                    Secondary,
                    Command::ReviewGame(i),
                );
            }
            let right = end - if available { 164. } else { 22. };
            let left = X
                + 95.
                + c.measure(name, 16, Bold)
                    .max(c.measure(&crate::i18n::tr(&subtitle), 12, Normal))
                    .min(w * 0.33);
            c.text(
                rect(left, y + 6., right - left, ROW - 12.),
                label,
                13,
                color,
                Wrap,
                Right,
            );
        }
        self.pagination(c.h - 65.);
        let (ok, message) = lib.feedback.as_ref().map_or(
            (true, "Cierra el juego antes de aplicar o restaurar."),
            |(ok, text)| (*ok, text.as_str()),
        );
        c.text(
            rect(X + 155., c.h - 71., w - 273., 44.),
            message,
            13,
            if !ok {
                colors.red
            } else if lib.feedback.is_some() {
                colors.accent
            } else {
                colors.sub
            },
            Wrap,
            Center,
        );
    }

    /// Logo del juego si está en la biblioteca, o una ruta vacía.
    pub(super) fn logo_of<'a>(&'a self, game: &'a Game) -> &'a str {
        let name = game.title();
        self.state
            .installed
            .iter()
            .find(|i| {
                [name, name.trim_end_matches("Game")]
                    .iter()
                    .any(|n| i.name.eq_ignore_ascii_case(n))
            })
            .map(|i| i.icon.as_str())
            .filter(|icon| !icon.is_empty())
            .unwrap_or(&game.logo)
    }

    pub(super) fn graphics_review(&mut self, game: &Game) {
        let (title, info, confirm) = if game.saved() {
            let info = if game.conflict {
                "Hay cambios posteriores. Si confirmas, se sustituirán los valores de la lista por los del respaldo."
            } else {
                "Se restaurarán solo estos valores. El resto de tu configuración se conserva."
            };
            ("Restaurar gráficos", info, "Restaurar")
        } else {
            let info = if game.readonly {
                "El archivo está protegido. Se desbloquea un momento, se cambian solo estos valores y se vuelve a proteger. Cierra el juego antes de continuar."
            } else {
                "Estos cambios reducen el detalle gráfico. Se guardará un respaldo para restaurarlos aquí o en Ajustes. Cierra el juego antes de continuar."
            };
            ("Revisar perfil", info, "Aplicar perfil")
        };
        let preset = self.state.library.preset;
        self.game_review(
            game,
            &Sheet {
                preset,
                title,
                info,
                confirm,
            },
        );
    }
    /// Tabla con el valor actual y el nuevo de cada ajuste de un juego.
    pub(super) fn game_review(&mut self, game: &Game, sheet: &Sheet) {
        let colors = self.c.colors;
        let c = self.c;
        let changes = game.changes(sheet.preset);
        // Un perfil con muchos valores aprieta las filas para no salirse.
        let count = changes.len().max(1) as f32;
        let line = ((c.h - 24. - 273.) / count).clamp(20., 36.);
        let height = 273. + changes.len() as f32 * line;
        let left = (c.w - 554.) / 2.;
        let top = (c.h - height) / 2.;
        let x = left + 26.;
        c.panel(rect(left, top, 554., height));
        c.text(
            rect(x, top + 14., 500., 37.),
            sheet.title,
            22,
            colors.text,
            Heavy,
            Left,
        );
        c.plain(
            rect(x, top + 51., 500., 25.),
            &format!("{} · {}", game.title(), game.variant),
            14,
            colors.sub,
            Normal,
            Left,
        );
        let y = top + 88.;
        c.fill(
            rect(x, y, 502., 35. + changes.len() as f32 * line),
            11.,
            colors.inset,
        );
        c.text(
            rect(x + 16., y, 210., 35.),
            "Ajuste",
            13,
            colors.sub,
            Bold,
            Left,
        );
        c.text(
            rect(x + 219., y, 122., 35.),
            "Actual",
            13,
            colors.sub,
            Bold,
            Right,
        );
        c.text(
            rect(x + 349., y, 137., 35.),
            if game.saved() {
                "Original"
            } else {
                "Propuesto"
            },
            13,
            colors.sub,
            Bold,
            Right,
        );
        for (i, change) in changes.iter().enumerate() {
            let row = y + 35. + i as f32 * line;
            c.line(x + 15., row, x + 486., row, colors.line, 1.);
            c.text(
                rect(x + 16., row, 204., line),
                change.label(),
                14,
                colors.text,
                Normal,
                Left,
            );
            c.text(
                rect(x + 219., row, 122., line),
                &change.display(&change.value.text),
                14,
                colors.sub,
                Normal,
                Right,
            );
            c.text(
                rect(x + 349., row, 137., line),
                &change.display(&change.to),
                14,
                colors.accent,
                Bold,
                Right,
            );
        }
        let bottom = top + height;
        c.text(
            rect(x, bottom - 147., 502., 71.),
            sheet.info,
            14,
            if game.conflict {
                colors.orange
            } else {
                colors.sub
            },
            Wrap,
            Left,
        );
        self.button(
            rect(x + 192., bottom - 62., 128., 39.),
            "Cancelar",
            Secondary,
            Command::Cancel,
        );
        self.button(
            rect(x + 331., bottom - 62., 171., 39.),
            sheet.confirm,
            Primary,
            Command::Confirm,
        );
    }
}
