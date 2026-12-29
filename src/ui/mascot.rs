//! Dibujo de Adi: un robotito limpiador con los colores del logotipo. Son
//! formas vectoriales, nítidas a cualquier escala. Solo se mueve un instante
//! (parpadeo, salto, barrido) y en reposo no pide fotogramas.
use super::*;
use crate::mascot::{Mood, Signals};
use std::f32::consts::{PI, TAU};

const VISOR: u32 = 0x101b3f;
const GLOW: u32 = 0x8deaff;
const LIMB: u32 = 0x2450c8;

/// Centro horizontal y escala de Adi, justo dentro del velocímetro.
pub(super) fn spot(cover: Rect) -> (f32, f32) {
    let scale = cover.h / 178.;
    (cover.x + cover.w - 116. * scale, scale)
}

/// Ancho del bocadillo en el que habla.
const BUBBLE: f32 = 176.;
/// Dónde empieza el bocadillo: los textos de la portada acaban antes.
pub(super) fn bubble_start(cover: Rect) -> f32 {
    let (x, scale) = spot(cover);
    x - 92. * scale - BUBBLE
}

/// Pose de un fotograma. Todo va de 0 a 1 salvo `sweep`, en radianes.
#[derive(Clone, Copy, Default)]
struct Pose {
    /// Ojos cerrados.
    shut: f32,
    hop: f32,
    sweep: f32,
}

impl Canvas {
    /// Adi de pie sobre (`x`, `y`). Con `s` = 1 mide unas 100 unidades.
    fn adi(&self, x: f32, y: f32, s: f32, mood: Mood, pose: Pose) {
        // La sombra queda en el suelo y encoge con el salto.
        let spread = 34. * (1. - pose.hop * 0.3) * s;
        self.tint(
            rect(x - spread, y - 4. * s, spread * 2., 9. * s),
            99.,
            0x050b1e,
            0.26,
        );
        let y = y - pose.hop * 15. * s;
        let p = |u: f32, v: f32| (x + u * s, y + v * s);
        let part = |u: f32, v: f32, w: f32, h: f32, radius: f32, color: u32| {
            self.fill(rect(x + u * s, y + v * s, w * s, h * s), radius * s, color);
        };
        // Extremidad con las puntas redondeadas.
        let limb = |a: (f32, f32), b: (f32, f32), w: f32, color: u32| {
            let ((ax, ay), (bx, by)) = (p(a.0, a.1), p(b.0, b.1));
            self.line(ax, ay, bx, by, color, w * s);
            self.dot(ax, ay, w * s / 2., color);
            self.dot(bx, by, w * s / 2., color);
        };
        let arc = |cx: f32, cy: f32, rx: f32, ry: f32, from: f32, to: f32, color, w: f32| {
            let points: Vec<_> = (0..=14)
                .map(|i| {
                    let a = from + (to - from) * i as f32 / 14.;
                    p(cx + rx * a.cos(), cy + ry * a.sin())
                })
                .collect();
            self.polyline(&points, color, w * s);
        };

        for side in [-1., 1.] {
            part(side * 15. - 10., -10., 20., 11., 5.5, LIMB);
        }
        // Antena: la luz resume el estado.
        let light = match mood {
            Mood::Hot => 0xff6b5e,
            Mood::Worried => 0xffb13d,
            Mood::Asleep => 0x8ea2c8,
            Mood::Proud => 0x5fe3a1,
            _ => 0x5fdcff,
        };
        limb((0., -76.), (0., -85.), 3.5, LIMB);
        let (ax, ay) = p(0., -89.);
        self.dot(ax, ay, 5.5 * s, light);

        // Brazo izquierdo, detrás del cuerpo: saluda cuando está contento.
        let left = match mood {
            Mood::Proud => (-48., -52.),
            Mood::Asleep => (-40., -16.),
            _ => (-45., -20.),
        };
        limb((-33., -32.), left, 10., LIMB);

        let body = rect(x - 37. * s, y - 78. * s, 74. * s, 73. * s);
        self.gradient(
            body,
            30. * s,
            (body.x, body.y),
            (body.x + body.w * 0.7, body.y + body.h),
            &[(0., 0x55aaff, 1.), (0.55, 0x1f67ee, 1.), (1., 0x3527b4, 1.)],
        );
        self.tint(
            rect(x - 21. * s, y - 74. * s, 30. * s, 5. * s),
            3. * s,
            0xffffff,
            0.38,
        );
        // Velocímetro en el pecho, como el arco del logotipo.
        arc(0., -9., 9., 9., PI, TAU, 0x9fe6ff, 2.6);
        limb((0., -10.), (4.5, -14.5), 2., 0xffffff);

        self.face(mood, pose, &part, &arc);

        if mood == Mood::Playing {
            arc(0., -50., 39., 30., PI * 1.04, PI * 1.96, 0x232b52, 5.5);
            for side in [-1., 1.] {
                part(side * 39. - 6.5, -60., 13., 25., 6., 0x232b52);
                part(side * 43. - 2., -55., 4., 15., 2., 0xff8a3d);
            }
        }
        if mood == Mood::Hot {
            let (dx, dy) = p(30., -70.);
            self.dot(dx, dy, 4.6 * s, 0x9be7ff);
            self.shape(&[p(25.8, -72.), p(30., -81.), p(34.2, -72.)], 0x9be7ff, 1.);
        }
        match mood {
            Mood::Playing | Mood::Asleep => {
                let hand = if mood == Mood::Asleep {
                    (40., -16.)
                } else {
                    (46., -22.)
                };
                limb((33., -32.), hand, 10., LIMB);
            }
            _ => {
                // La escoba gira alrededor de la mano.
                let hand = (46., -30.);
                let (sin, cos) = pose.sweep.sin_cos();
                let turn =
                    |u: f32, v: f32| (hand.0 + u * cos - v * sin, hand.1 + u * sin + v * cos);
                limb(turn(0., -34.), turn(0., 12.), 4., 0xb9773f);
                let at = |u, v| {
                    let (a, b) = turn(u, v);
                    p(a, b)
                };
                self.shape(
                    &[at(-6., 11.), at(6., 11.), at(12., 30.), at(-12., 30.)],
                    0xffb547,
                    1.,
                );
                self.shape(
                    &[at(-6.6, 11.), at(6.6, 11.), at(8.2, 16.), at(-8.2, 16.)],
                    0xff7a3d,
                    1.,
                );
                limb((33., -32.), hand, 10., LIMB);
            }
        }
        if mood == Mood::Asleep {
            for (u, v, size) in [(31., -84., 14), (43., -96., 19)] {
                let (zx, zy) = p(u, v);
                self.plain(
                    rect(zx - 12., zy - 12., 24., 24.),
                    "z",
                    size,
                    self.colors.text,
                    Heavy,
                    Center,
                );
            }
        }
    }

    fn face(
        &self,
        mood: Mood,
        pose: Pose,
        part: &impl Fn(f32, f32, f32, f32, f32, u32),
        arc: &impl Fn(f32, f32, f32, f32, f32, f32, u32, f32),
    ) {
        part(-29., -64., 58., 39., 17., VISOR);
        for side in [-1., 1.] {
            let u = side * 12.5;
            match mood {
                Mood::Asleep => arc(u, -48., 5.5, 3.5, 0., PI, GLOW, 2.8),
                Mood::Proud => arc(u, -44., 5.5, 6., PI, TAU, GLOW, 3.2),
                _ => {
                    let h = 13. * (1. - pose.shut * 0.86);
                    part(u - 4.5, -48. - h / 2., 9., h, 4.5, GLOW);
                    if pose.shut < 0.4 {
                        part(u - 0.5, -52.5, 3.2, 3.2, 1.6, 0xffffff);
                    }
                }
            }
            part(side * 21. - 3.5, -41., 7., 4., 2., 0xc2608f);
        }
        match mood {
            Mood::Asleep => part(-2.5, -37., 5., 3.5, 1.8, GLOW),
            Mood::Hot => part(-3.5, -38.5, 7., 8., 3.5, GLOW),
            Mood::Worried => arc(0., -31., 5., 4., PI, TAU, GLOW, 2.5),
            _ => arc(0., -37.5, 5.5, 4.5, 0., PI, GLOW, 2.5),
        }
    }

    /// Adi quieta, para acompañar pantallas vacías e informes.
    pub(super) fn adi_still(&self, x: f32, y: f32, s: f32, mood: Mood) {
        self.adi(x, y, s, mood, Pose::default());
    }
}

impl View<'_> {
    /// Adi en la portada de Resumen. Al tocarla salta y dice algo útil.
    pub(super) fn mascot(&mut self, cover: Rect) {
        let s = self.state;
        if !s.prefs.mascot {
            return;
        }
        let c = self.c;
        let mood = s.mascot.mood(s.signals());
        let (x, scale) = spot(cover);
        let y = cover.y + cover.h - 15. * scale;
        let hot = self.target(
            rect(x - 50. * scale, y - 98. * scale, 112. * scale, 103. * scale),
            Command::Poke,
        );
        let blink = c.motion.pulse(("blink", s.mascot.blinks), 20.);
        let jump = c.motion.pulse(("hop", s.mascot.pokes), 6.);
        let mut pose = Pose {
            shut: (blink * PI).sin(),
            hop: (jump * PI).sin(),
            sweep: 0.12,
        };
        if mood == Mood::Busy {
            let t = c.motion.pulse(("sweep", s.monitor.samples), 4.);
            pose.sweep += (t * TAU).sin() * 0.3;
        }
        // Se inclina hacia arriba un poco al pasar el ratón.
        pose.hop = pose
            .hop
            .max(0.18 * c.motion.ease("adi", f32::from(hot), QUICK));
        c.adi(x, y, scale, mood, pose);
        if let Some(line) = s.mascot.line() {
            // A la izquierda del velocímetro, sin taparlo.
            self.bubble(line, bubble_start(cover), cover.y + 12.);
        }
    }

    /// Bocadillo con su pico hacia la derecha, donde está Adi.
    fn bubble(&self, line: &str, left: f32, top: f32) {
        let colors = self.c.colors;
        let c = self.c;
        let text = c.measure(&crate::i18n::tr(line), 13, Bold);
        // El ajuste por palabras deja huecos: se reserva algo más de ancho.
        let lines = (text * 1.22 / (BUBBLE - 26.)).ceil().clamp(1., 4.);
        let r = rect(left, top, BUBBLE, 20. + lines * 18.);
        let right = r.x + r.w;
        let shown = c.motion.appear(("bubble", line), SOFT);
        c.layer(shown, (1. - shown) * 6., || {
            let beak = [
                (right - 2., r.y + 22.),
                (right + 10., r.y + 33.),
                (right - 2., r.y + 38.),
            ];
            c.tint(rect(r.x, r.y + 2., r.w, r.h), 13., colors.shadow, 0.16);
            c.fill(r, 13., colors.card);
            c.stroke(r, 13., colors.line, 1.);
            c.shape(&beak, colors.card, 1.);
            c.text(
                rect(r.x + 13., r.y + 4., r.w - 24., r.h - 8.),
                line,
                13,
                colors.text,
                Wrap,
                Left,
            );
        });
    }
}

impl crate::state::State {
    /// Lo que Adi necesita saber, con las mediciones que ya tiene la app.
    pub fn signals(&self) -> Signals {
        Signals {
            playing: self.fps.active.is_some() || self.game().is_some(),
            busy: self.busy() || self.tuning() || self.disk.busy(),
            gpu_temp: self.monitor.gpu_temp,
            free: self.monitor.disk.map(|d| 100. - d.percent()),
            score: self
                .health
                .map(|h| crate::health::score(&crate::health::parts(h, self.monitor.disk))),
        }
    }
}
