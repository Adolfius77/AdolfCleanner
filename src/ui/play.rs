//! Biblioteca: tus juegos instalados con un botón «Jugar» que aplica el
//! Perfil FPS en cuanto empieza la partida.
use super::*;
use crate::play::Store;

pub(super) const FIRST: f32 = 228.;
pub(super) const ROW: f32 = 58.;

impl View<'_> {
    pub(super) fn library(&mut self) {
        let colors = self.c.colors;
        let c = self.c;
        let s = self.state;
        let w = self.w;
        let end = X + w;
        let intro = rect(X, TOP, w, 88.);
        c.panel(intro);
        c.tint(rect(X + 22., TOP + 22., 44., 44.), 13., colors.accent, 0.12);
        c.icon(X + 44., TOP + 44., GAME, 21, colors.accent);
        if let Some(waiting) = &s.waiting {
            let pulse = c.motion.pulse(("waiting", s.monitor.samples), 6.);
            c.tint(
                rect(
                    X + 22. - pulse * 6.,
                    TOP + 22. - pulse * 6.,
                    44. + pulse * 12.,
                    44. + pulse * 12.,
                ),
                16.,
                colors.accent,
                0.12 * (1. - pulse),
            );
            c.text(
                rect(X + 82., TOP + 13., w - 260., 30.),
                &format!("Esperando a que empiece {}…", waiting.game.name),
                17,
                colors.text,
                Bold,
                Left,
            );
            c.text(
                rect(X + 82., TOP + 42., w - 260., 40.),
                "El Perfil FPS se aplicará solo. Puedes minimizar AdolfCleanner mientras tanto.",
                13,
                colors.sub,
                Wrap,
                Left,
            );
            self.button(
                rect(end - 152., TOP + 25., 130., 38.),
                "Dejar de esperar",
                Secondary,
                Command::StopWaiting,
            );
        } else {
            c.text(
                rect(X + 82., TOP + 13., w - 110., 30.),
                "Juega con el perfil listo",
                17,
                colors.text,
                Bold,
                Left,
            );
            c.text(
                rect(X + 82., TOP + 42., w - 110., 40.),
                "Jugar abre el juego con su lanzador y aplica el Perfil FPS al empezar la partida. Al cerrarlo verás el resumen.",
                13,
                colors.sub,
                Wrap,
                Left,
            );
        }
        let rows = s.rows.min(s.installed.len());
        c.panel(rect(X, FIRST - 40., w, rows.max(3) as f32 * ROW + 49.));
        c.text(
            rect(X + 24., FIRST - 36., 300., 30.),
            "JUEGO",
            11,
            colors.muted,
            Bold,
            Left,
        );
        c.text(
            rect(X + w * 0.55, FIRST - 36., 160., 30.),
            "TIENDA",
            11,
            colors.muted,
            Bold,
            Left,
        );
        if s.installed.is_empty() {
            c.text(
                rect(X + 24., FIRST + 30., w - 48., 30.),
                if s.scanning_games() {
                    "Buscando juegos…"
                } else {
                    "No encontramos juegos de Steam, Epic Games o Riot Games"
                },
                17,
                colors.text,
                Bold,
                Center,
            );
            c.text(
                rect(X + 24., FIRST + 62., w - 48., 40.),
                if s.scanning_games() {
                    ""
                } else {
                    "Instala un juego desde su lanzador y pulsa Actualizar. Los demás juegos siguen funcionando con Perfil FPS."
                },
                13,
                colors.sub,
                Wrap,
                Center,
            );
        }
        let now = crate::play::recent::now();
        for (i, game) in s.installed.iter().enumerate().skip(s.offset).take(s.rows) {
            let y = FIRST + (i - s.offset) as f32 * ROW;
            c.line(X + 24., y, end - 24., y, colors.line, 1.);
            let tone = store_tone(colors, game.store);
            let badge = rect(X + 22., y + 11., 36., 36.);
            // Logo real del juego; si no se encuentra, su inicial con color.
            if !c.app_image(badge.inset(2.), &game.icon) {
                c.tint(badge, 10., tone, 0.13);
                let initial = game
                    .name
                    .chars()
                    .find(|c| c.is_alphanumeric())
                    .unwrap_or('?')
                    .to_uppercase()
                    .to_string();
                c.plain(badge, &initial, 16, tone, Heavy, Center);
            }
            let played = crate::play::recent::label(game.last, now);
            let name_h = if played.is_some() { 36. } else { ROW };
            c.plain(
                rect(X + 72., y, w * 0.55 - 84., name_h),
                &game.name,
                15,
                colors.text,
                Bold,
                Left,
            );
            if let Some(played) = played {
                c.text(
                    rect(X + 72., y + 30., w * 0.55 - 84., 20.),
                    &played,
                    12,
                    colors.muted,
                    Normal,
                    Left,
                );
            }
            c.plain(
                rect(X + w * 0.55, y, 150., ROW),
                game.store.label(),
                13,
                colors.sub,
                Normal,
                Left,
            );
            let waiting = s.waiting.as_ref().is_some_and(|w| w.game == *game);
            if waiting {
                c.text(
                    rect(end - 152., y, 128., ROW),
                    "Esperando…",
                    13,
                    colors.accent,
                    Bold,
                    Center,
                );
            } else if s.waiting.is_none() {
                let button = rect(end - 144., y + 10., 120., 38.);
                self.button(button, "Jugar", Soft, Command::Play(i));
            }
        }
        self.pagination(c.h - 60.);
    }
}

fn store_tone(colors: &Palette, store: Store) -> u32 {
    match store {
        Store::Steam => colors.accent,
        Store::Epic => colors.purple,
        Store::Riot => colors.red,
    }
}
