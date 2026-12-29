//! Ilustraciones originales. Las coordenadas están en unidades de diseño y se
//! escalan al tamaño de cada portada, incluso al cambiar de monitor.
use super::*;

/// Texto secundario sobre las portadas, iguales en los dos temas.
pub(super) const MIST: u32 = 0xd3dbfb;
/// Azul oscuro para el texto de los botones blancos.
pub(super) const DEEP: u32 = 0x1a2470;
const RADIUS: f32 = 20.;
/// Recorrido del velocímetro: abierto por abajo, como el del logotipo.
const START: f32 = 0.395;
const SWEEP: f32 = 0.71;

impl Canvas {
    /// Portada: azul profundo iluminado con los colores de la marca.
    pub(super) fn aurora(&self, r: Rect) {
        // La portada también ilumina lo que tiene debajo.
        self.halo(
            rect(r.x - 24., r.y + r.h * 0.4, r.w + 48., r.h * 0.6 + 34.),
            34.,
            (r.x + r.w * 0.62, r.y + r.h - 4.),
            (r.w * 0.52, 40.),
            (0x4f4df6, if self.colors.dark { 0.55 } else { 0.38 }),
        );
        self.gradient(
            r,
            RADIUS,
            (r.x, r.y),
            (r.x + r.w, r.y + r.h),
            &[(0., 0x101b57, 1.), (0.5, 0x1f2d97, 1.), (1., 0x4a21b2, 1.)],
        );
        for ((u, v), (w, h), light) in [
            ((0.58, -0.2), (0.42, 1.3), (0x2f86ff, 0.72)),
            ((1.03, 1.05), (0.46, 1.5), (0xb34dff, 0.72)),
            ((0.84, 0.42), (0.22, 0.85), (0x2bd4ff, 0.34)),
            ((0.02, 1.3), (0.36, 0.95), (0x2a5bff, 0.5)),
        ] {
            let at = (r.x + r.w * u, r.y + r.h * v);
            self.halo(r, RADIUS, at, (r.w * w, r.h * h), light);
        }
        self.edge(r.inset(0.5), RADIUS - 0.5, WHITE, (0.4, 0.08));
    }

    /// Velocímetro de la portada. `share` va de 0 a 1.
    pub(super) fn gauge(&self, at: (f32, f32), r: f32, share: f32) {
        const PARTS: u32 = 24;
        const TICKS: u32 = 30;
        let width = r * 0.1;
        self.arc(at, r, (START, START + SWEEP), (WHITE, 0.13), width);
        let share = share.clamp(0., 1.);
        for i in 0..PARTS {
            let (a, b) = (i as f32 / PARTS as f32, (i + 1) as f32 / PARTS as f32);
            if a >= share {
                break;
            }
            let hue = if a < 0.5 {
                mix(0x3fe0ff, 0x8fb0ff, a * 2.)
            } else {
                mix(0x8fb0ff, 0xff8be0, a * 2. - 1.)
            };
            let span = (START + SWEEP * a, START + SWEEP * b.min(share));
            self.arc(at, r, span, (hue, 1.), width);
        }
        for i in 0..=TICKS {
            let turn = i as f32 / TICKS as f32;
            let angle = std::f32::consts::TAU * (START + SWEEP * turn);
            let long = i % 5 == 0;
            let (from, to) = (r - width * 1.35, r - width * if long { 2.3 } else { 1.8 });
            let on = turn <= share;
            self.beam(
                (at.0 + from * angle.cos(), at.1 + from * angle.sin()),
                (at.0 + to * angle.cos(), at.1 + to * angle.sin()),
                (WHITE, if on { 0.75 } else { 0.26 }),
                if long { 2. } else { 1.2 },
            );
        }
    }

    /// Aguja del velocímetro, para cuando Adi está oculta.
    pub(super) fn needle(&self, at: (f32, f32), r: f32, share: f32) {
        let angle = std::f32::consts::TAU * (START + SWEEP * share.clamp(0., 1.));
        let tip = (at.0 + r * 0.66 * angle.cos(), at.1 + r * 0.66 * angle.sin());
        self.beam(at, tip, (WHITE, 1.), r * 0.05);
        self.dot(at.0, at.1, r * 0.12, WHITE);
        self.dot(at.0, at.1, r * 0.055, 0x4a3fd8);
    }

    /// Portada con el mando de juego a la derecha.
    pub(super) fn hero(&self, r: Rect) {
        self.aurora(r);
        self.controller(
            r.x + r.w - (r.h * 0.95).max(135.),
            r.y + r.h * 0.5,
            r.h / 140.,
        );
    }

    fn controller(&self, cx: f32, cy: f32, s: f32) {
        let p = |u: f32, v: f32| (cx + (u + v * 0.11) * s, cy + (v - u * 0.11) * s);
        let circle = |u, v, r: f32, hue| {
            let (x, y) = p(u, v);
            self.dot(x, y, r * s, hue)
        };
        self.halo(
            rect(cx - 95. * s, cy - 95. * s, 190. * s, 190. * s),
            95. * s,
            (cx, cy),
            (95. * s, 95. * s),
            (0x8f7bff, 0.75),
        );
        for (u, v, r) in [
            (-100., -25., 8.),
            (91., -33., 5.),
            (103., 30., 10.),
            (-81., 37., 4.),
        ] {
            self.shape(&sparkle(cx + u * s, cy + v * s, r * s), WHITE, 0.8);
        }
        let outline = [
            (-69., 28.),
            (-63., -8.),
            (-57., -25.),
            (-49., -32.),
            (-40., -35.),
            (-26., -35.),
            (-18., -31.),
            (18., -31.),
            (26., -35.),
            (40., -35.),
            (49., -32.),
            (57., -25.),
            (63., -8.),
            (69., 28.),
            (68., 36.),
            (63., 42.),
            (55., 44.),
            (48., 42.),
            (29., 21.),
            (-29., 21.),
            (-48., 42.),
            (-55., 44.),
            (-63., 42.),
            (-68., 36.),
        ];
        for (dy, hue) in [(6., 0x2a2480), (3., 0xa9adf0), (0., 0xf6f8ff)] {
            self.shape(&outline.map(|(u, v)| p(u, v + dy)), hue, 1.);
        }
        let buttons = 0x343868;
        for u in [-18., 18.] {
            circle(u, 8., 10., 0xd3dcff);
            circle(u, 8., 7.5, 0x343868);
            circle(u, 7., 5., 0x565d96);
        }
        for (u, v, color) in [
            (39., -21., 0x7b3ff2),
            (29., -11., 0x2b7cf6),
            (49., -11., 0xe0479b),
            (39., -1., 0xf08a3c),
        ] {
            circle(u, v, 4.3, color);
        }
        for (a, b) in [
            ((-49., -11.), (-29., -11.)),
            ((-39., -21.), (-39., -1.)),
            ((-7., -18.), (7., -18.)),
        ] {
            let (x, y) = p(a.0, a.1);
            let (xx, yy) = p(b.0, b.1);
            self.line(x, y, xx, yy, buttons, 6. * s);
        }
    }
}
