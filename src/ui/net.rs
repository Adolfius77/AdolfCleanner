//! Pestaña Conexión de Latencia: la prueba, lo que tardan el router e Internet
//! y qué significa cada cifra.
use super::{
    lag::{ACTIONS, ms},
    *,
};
use crate::{
    i18n::{decimal, percent, tr},
    lag::net::{Kind, Phase, SAMPLES, Test, Trace, Verdict},
};

const TIP: f32 = 78.;
const GAP: f32 = 11.;
/// Milisegundos que llenan el velocímetro y las gráficas de cada tramo.
const FULL: f32 = 120.;
const NEAR: f32 = 12.;
const FAR: f32 = 60.;

/// Título y consejo de cada momento de la prueba.
fn words(test: &Test) -> (&'static str, &'static str) {
    let wifi = test.link.is_some_and(|link| link.kind == Kind::Wifi);
    match test.phase {
        Phase::Idle => (
            "Prueba tu conexión",
            "¿El lag en línea nace en tu casa o en tu proveedor? Tarda 12 segundos.",
        ),
        Phase::Running => (
            "Midiendo tu conexión",
            "Deja el PC tranquilo hasta que se llene la barra.",
        ),
        Phase::Failed => (
            "No se pudo medir la conexión",
            "Reinicia AdolfCleanner y vuelve a probar.",
        ),
        Phase::Done(Verdict::Fine) => (
            "Tu conexión responde bien",
            "Si aún notas lag, elige en el juego un servidor más cercano.",
        ),
        Phase::Done(Verdict::Home) if wifi => (
            "El lag nace en tu Wi-Fi",
            "Usa un cable de red, acércate al router o cambia a la red de 5 GHz.",
        ),
        Phase::Done(Verdict::Home) => (
            "El lag nace en tu casa",
            "Cambia el cable de red o usa otro puerto del router y repite la prueba.",
        ),
        Phase::Done(Verdict::Busy) => (
            "Otra app usa tu conexión",
            "Pausa descargas, copias en la nube y vídeos antes de jugar.",
        ),
        Phase::Done(Verdict::Provider) => (
            "El lag nace en tu proveedor",
            "En casa va bien. Repítela a otra hora y enseña estos datos a tu operador.",
        ),
        Phase::Done(Verdict::Offline) => (
            "Internet no contesta",
            "Revisa el cable o el Wi-Fi. Si usas una VPN, desconéctala.",
        ),
    }
}

impl View<'_> {
    pub(super) fn net_cover(&mut self, r: Rect) {
        let test = &self.state.lag.net;
        let (title, text) = words(test);
        self.cover_words(r, title, text, art::MIST);
        let delay = test.internet.delay();
        let value = match delay {
            Some(time) => decimal(time, usize::from(time < 10.)),
            None => "—".into(),
        };
        self.cover_dial(r, (delay.unwrap_or(0.) / FULL).min(1.), &value, "ms");
        if test.running() || test.phase == Phase::Running {
            return self.cover_progress(r, test.share(), Command::NetTest);
        }
        let label = if test.phase == Phase::Idle {
            "Empezar"
        } else {
            "Repetir"
        };
        let button = rect(r.x + 26., r.y + ACTIONS, 152., 37.);
        self.cover_button(button, label, Command::NetTest);
    }
    /// Un panel para cada tramo y, debajo, cómo leerlos.
    pub(super) fn net_panels(&mut self, area: Rect) {
        let test = &self.state.lag.net;
        // Hay routers que ignoran estas preguntas: sus datos se dejan en blanco en
        // vez de pintarlos como si todo se perdiera.
        let nothing = Trace::default();
        let silent = !test.router.answered();
        let router = if silent { &nothing } else { &test.router };
        let half = ((area.w - 14.) / 2.).floor();
        let height = area.h - TIP - GAP;
        let kind = test.link.map(|link| {
            let name = match link.kind {
                Kind::Cable => "Cable",
                Kind::Wifi => "Wi-Fi",
                Kind::Other => "Otra red",
            };
            format!("{} · {}", tr(name), tr(&link.label()))
        });
        self.net_card(
            rect(area.x, area.y, half, height),
            (ROUTER, self.c.colors.cyan),
            "Tu router",
            kind.as_deref().unwrap_or("—"),
            (router, NEAR),
        );
        self.net_card(
            rect(area.x + half + 14., area.y, area.w - half - 14., height),
            (GLOBE, self.c.colors.purple),
            "Internet",
            "1.1.1.1 · Cloudflare",
            (&test.internet, FAR),
        );
        let (title, text) = if test.phase == Phase::Idle {
            (
                "Qué hace la prueba",
                "Pregunta 100 veces a tu router y a un servidor público. No envía ningún dato tuyo ni cambia nada.",
            )
        } else if silent && !test.running() && test.internet.answered() {
            (
                "Tu router no contesta a la prueba",
                "Algunos no responden a estas preguntas y no es una avería. Guíate por el resultado de Internet.",
            )
        } else {
            (
                "Cómo leerlo",
                "Si la variación es alta, los rivales dan saltos. Lo perdido son acciones tuyas que no llegan al servidor.",
            )
        };
        let tip = rect(area.x, area.y + height + GAP, area.w, TIP);
        self.advice_card(tip, INFO, title, text, None);
    }
    fn net_card(
        &self,
        r: Rect,
        (glyph, tone): (&str, u32),
        title: &str,
        detail: &str,
        (trace, scale): (&Trace, f32),
    ) {
        let c = self.c;
        let colors = c.colors;
        c.panel(r);
        let tile = rect(r.x + 18., r.y + 16., 38., 38.);
        c.tint(tile, 12., tone, 0.13);
        c.icon(tile.x + 19., tile.y + 19., glyph, 18, tone);
        let end = r.x + r.w - 20.;
        let value = trace.delay().map_or("—".into(), ms);
        let wide = c.measure(&crate::i18n::tr(&value), 25, Heavy);
        c.text(
            rect(end - wide - 4., r.y + 16., wide + 4., 38.),
            &value,
            25,
            colors.text,
            Heavy,
            Right,
        );
        let left = tile.x + 50.;
        let room = end - wide - 16. - left;
        c.text(
            rect(left, r.y + 15., room, 22.),
            title,
            15,
            colors.text,
            Bold,
            Left,
        );
        c.plain(
            rect(left, r.y + 36., room, 19.),
            detail,
            12,
            colors.muted,
            Normal,
            Left,
        );
        let foot = r.y + r.h - 58.;
        self.net_bars(
            rect(r.x + 20., r.y + 70., r.w - 40., foot - r.y - 82.),
            (trace, scale),
            tone,
        );
        let lost = (!trace.0.is_empty()).then(|| trace.lost());
        let third = (r.w - 40.) / 3.;
        for (i, (label, value, bad)) in [
            (
                "Variación",
                trace.jitter().map(ms),
                trace.jitter().is_some_and(|jitter| jitter > scale / 4.),
            ),
            ("Pico", trace.peak().map(ms), trace.spiky()),
            (
                "Perdidos",
                lost.map(|share| percent(format_args!("{share:.0}"))),
                trace.lost() > 0.,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let x = r.x + 20. + i as f32 * third;
            c.text(
                rect(x, foot, third - 8., 19.),
                label,
                12,
                colors.muted,
                Normal,
                Left,
            );
            c.text(
                rect(x, foot + 18., third - 8., 24.),
                value.as_deref().unwrap_or("—"),
                16,
                if bad { colors.orange } else { colors.text },
                Bold,
                Left,
            );
        }
    }
    /// Una barra por aviso: más alta si tardó más y roja si se perdió.
    fn net_bars(&self, r: Rect, (trace, scale): (&Trace, f32), tone: u32) {
        let c = self.c;
        c.fill(r, 10., c.colors.inset);
        let slot = (r.w - 16.) / SAMPLES as f32;
        let wide = slot * 0.62;
        let tall = r.h - 16.;
        let top = trace.peak().unwrap_or(0.).max(scale);
        for (i, time) in trace.0.iter().take(SAMPLES).enumerate() {
            let x = r.x + 8. + i as f32 * slot;
            let (height, ink, strength) = match time {
                Some(time) => ((time / top * tall).max(3.), tone, 0.85),
                None => (tall, c.colors.red, 0.55),
            };
            let bar = rect(x, r.y + r.h - 8. - height, wide, height);
            c.tint(bar, wide / 2., ink, strength);
        }
    }
}
