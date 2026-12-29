//! Colores sRGB de cada superficie y función. La paleta pertenece al lienzo.
//! Los dos temas comparten las mismas vistas y los mismos controles.
pub struct Palette {
    pub dark: bool,
    pub bg: u32,
    pub card: u32,
    pub inset: u32,
    pub dim: u32,
    pub line: u32,
    pub track: u32,
    pub text: u32,
    pub sub: u32,
    pub muted: u32,
    pub on_accent: u32,
    pub accent: u32,
    pub indigo: u32,
    pub active: u32,
    pub active_hover: u32,
    pub active_edge: u32,
    pub sidebar_top: u32,
    pub sidebar_bottom: u32,
    pub cyan: u32,
    pub purple: u32,
    pub pink: u32,
    pub orange: u32,
    pub red: u32,
    pub warning_bg: u32,
    pub control: u32,
    pub switch_off: u32,
    pub shadow: u32,
    pub hidden: u32,
    /// Luz del borde superior de cada tarjeta, de 0 a 1.
    pub rim: f32,
    /// Intensidad de las luces del fondo.
    pub aurora: f32,
}

/// Degradado de la marca, de azul a violeta. Lleva texto blanco en los dos temas.
pub const BRAND: (u32, u32) = (0x2b66f6, 0x7b3ff2);
/// Degradado de las acciones que borran o quitan una protección.
pub const DANGER: (u32, u32) = (0xc42347, 0xa31d62);
/// Tinta sobre el degradado y sobre las portadas.
pub const WHITE: u32 = 0xffffff;

pub static LIGHT: Palette = Palette {
    dark: false,
    bg: 0xf3f5fb,
    card: 0xffffff,
    inset: 0xecf0f8,
    dim: 0xe2e8f4,
    line: 0xdbe1ee,
    track: 0xccd4e5,
    text: 0x10142a,
    sub: 0x3e4862,
    muted: 0x545f78,
    on_accent: 0xffffff,
    accent: 0x1d56d6,
    indigo: 0x5a3fd0,
    active: 0xe2eaff,
    active_hover: 0xd5e0ff,
    active_edge: 0xb3c5f7,
    sidebar_top: 0xf8f9fe,
    sidebar_bottom: 0xe9edf8,
    cyan: 0x00647f,
    purple: 0x6b35c9,
    pink: 0xa8246f,
    orange: 0x934400,
    red: 0xb81f3c,
    warning_bg: 0xffeddb,
    control: 0x7080a0,
    switch_off: 0x8592ad,
    shadow: 0x1a2a66,
    hidden: 0x343e53,
    rim: 1.,
    aurora: 0.55,
};
pub static DARK: Palette = Palette {
    dark: true,
    bg: 0x090b12,
    card: 0x151926,
    inset: 0x0f121c,
    dim: 0x242a3c,
    line: 0x262d40,
    track: 0x353e55,
    text: 0xf5f7ff,
    sub: 0xbcc5da,
    muted: 0x98a4be,
    on_accent: 0x0a1430,
    accent: 0x86b6ff,
    indigo: 0xb0a4ff,
    active: 0x1c2850,
    active_hover: 0x243263,
    active_edge: 0x37498a,
    sidebar_top: 0x10131f,
    sidebar_bottom: 0x0b0d16,
    cyan: 0x5fdcf7,
    purple: 0xc0a3ff,
    pink: 0xff9dd0,
    orange: 0xffc088,
    red: 0xff93a5,
    warning_bg: 0x3a281f,
    control: 0x7d8cab,
    switch_off: 0x4d5975,
    shadow: 0x000000,
    hidden: 0x71809b,
    rim: 0.13,
    aurora: 1.,
};

pub fn for_mode(dark: bool) -> &'static Palette {
    if dark { &DARK } else { &LIGHT }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(rgb: u32) -> f64 {
        let channel = |shift: u32| {
            let v = f64::from((rgb >> shift) & 255) / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }

    fn readable(fg: u32, bg: u32) {
        let a = luminance(fg);
        let b = luminance(bg);
        let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
        assert!(ratio >= 4.5, "{fg:06x} / {bg:06x} = {ratio:.2}");
    }

    #[test]
    fn labels_and_selected_controls_have_contrast() {
        for colors in [&LIGHT, &DARK] {
            for ink in [
                colors.text,
                colors.sub,
                colors.muted,
                colors.indigo,
                colors.accent,
                colors.cyan,
                colors.purple,
                colors.pink,
                colors.orange,
                colors.red,
            ] {
                for surface in [colors.bg, colors.inset, colors.card, colors.dim] {
                    readable(ink, surface);
                }
            }
            for surface in [colors.active, colors.active_hover] {
                readable(colors.accent, surface);
            }
            for fill in [
                colors.accent,
                colors.indigo,
                colors.cyan,
                colors.purple,
                colors.pink,
                colors.orange,
            ] {
                readable(colors.on_accent, fill);
            }
        }
        for bg in [BRAND.0, BRAND.1, DANGER.0, DANGER.1] {
            readable(WHITE, bg);
        }
    }
}
