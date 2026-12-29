//! Renderer Direct2D de una sola ventana. Comparte pincel y formatos entre
//! fotogramas. Los recursos del dispositivo se recrean si se pierde el destino.
use super::{
    motion::{Motion, mix},
    palette::*,
};
use recent::Recent;
use std::{cell::RefCell, collections::HashMap};
use windows::{
    Win32::{
        Foundation::{GENERIC_READ, HWND},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Imaging::*,
        },
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        UI::{
            Shell::SHDefExtractIconW,
            WindowsAndMessaging::{
                DestroyIcon, HICON, SPI_GETCLIENTAREAANIMATION,
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
            },
        },
    },
    core::{HSTRING, Interface, PCWSTR, Result, w},
};
use windows_numerics::{Matrix3x2, Vector2 as V};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    fn native(self) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.x,
            top: self.y,
            right: self.x + self.w,
            bottom: self.y + self.h,
        }
    }
    fn rounded(self, r: f32) -> D2D1_ROUNDED_RECT {
        D2D1_ROUNDED_RECT {
            rect: self.native(),
            radiusX: r,
            radiusY: r,
        }
    }
    pub fn contains(self, (x, y): (f32, f32)) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn inset(self, n: f32) -> Self {
        rect(self.x + n, self.y + n, self.w - 2. * n, self.h - 2. * n)
    }
    /// Hueco para el texto de un botón, sin que llegue a tocar los bordes.
    pub fn label(self) -> Self {
        rect(self.x + 9., self.y, self.w - 18., self.h)
    }
}
fn color(c: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((c >> 16) & 255) as f32 / 255.,
        g: ((c >> 8) & 255) as f32 / 255.,
        b: (c & 255) as f32 / 255.,
        a,
    }
}
#[derive(Clone, Copy, Hash, Eq, PartialEq)]
pub enum Face {
    Normal,
    Bold,
    Heavy,
    Icon,
    Wrap,
}
#[derive(Clone, Copy, Hash, Eq, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}
/// Caída suave de un halo, parecida a una luz desenfocada: posición y opacidad.
const FALLOFF: [(f32, f32); 5] = [(0., 1.), (0.25, 0.74), (0.5, 0.36), (0.75, 0.1), (1., 0.)];
/// Desde este cuerpo de letra se usa el corte para titulares.
const DISPLAY: u16 = 20;
type GradientKey = Vec<(u32, u32, u32)>;
/// El último valor indica si el texto se lee de derecha a izquierda.
type FormatKey = (u16, Face, Align, bool);
/// Texto, formato, espacio que ocupa (en bits para poder compararlo) y si la
/// letra puede encoger para caber.
type LayoutKey = (String, FormatKey, u32, u32, bool);
/// Tamaños que prueba un texto traducido que no cabe. Cada idioma ocupa distinto:
/// una letra algo menor se lee mejor que una frase cortada.
const TIGHTER: [f32; 6] = [0.97, 0.94, 0.91, 0.88, 0.85, 0.82];
/// Por debajo de este cuerpo la letra ya no se lee bien.
const SMALLEST: f32 = 10.5;
/// Una página muestra unos cien textos.
const TEXTS: usize = 320;

/// Si un texto se lee de derecha a izquierda: lo decide su primera letra.
fn right_to_left(text: &str) -> bool {
    let first = text.chars().find(|c| c.is_alphabetic());
    first.is_some_and(
        |c| matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}'),
    )
}

/// Familias tipográficas de este equipo: las de Windows 11 o las de siempre.
struct Fonts {
    display: PCWSTR,
    text: PCWSTR,
    icons: PCWSTR,
}
impl Fonts {
    fn new(write: &IDWriteFactory) -> Self {
        let mut fonts = None;
        let _ = unsafe { write.GetSystemFontCollection(&mut fonts, false) };
        let pick = |wanted: PCWSTR, fallback: PCWSTR| {
            let (mut index, mut exists) = (0, Default::default());
            let found = fonts.as_ref().is_some_and(|f: &IDWriteFontCollection| {
                unsafe { f.FindFamilyName(wanted, &mut index, &mut exists) }.is_ok()
                    && bool::from(exists)
            });
            if found { wanted } else { fallback }
        };
        Self {
            display: pick(w!("Segoe UI Variable Display"), w!("Segoe UI")),
            text: pick(w!("Segoe UI Variable Text"), w!("Segoe UI")),
            icons: pick(w!("Segoe Fluent Icons"), w!("Segoe MDL2 Assets")),
        }
    }
}

/// Encoge la letra lo justo para que el texto quepa. Devuelve la parte del tamaño
/// original con la que cabe, o `None` si no cabe ni con la más pequeña.
fn tighten(
    layout: &IDWriteTextLayout,
    length: u32,
    (size, face, ..): FormatKey,
    height: f32,
) -> Result<Option<f32>> {
    let fits = || -> Result<bool> {
        unsafe {
            if face == Face::Wrap {
                let mut text = DWRITE_TEXT_METRICS::default();
                layout.GetMetrics(&mut text)?;
                return Ok(text.height <= height + 0.5);
            }
            // Una sola línea: si no cabe, termina en puntos suspensivos.
            let mut line = [DWRITE_LINE_METRICS::default()];
            layout.GetLineMetrics(Some(&mut line), &mut 0)?;
            Ok(!line[0].isTrimmed.as_bool())
        }
    };
    if fits()? {
        return Ok(Some(1.));
    }
    let all = DWRITE_TEXT_RANGE {
        startPosition: 0,
        length,
    };
    let size = f32::from(size);
    for part in TIGHTER {
        let smaller = (size * part).max(SMALLEST.min(size));
        unsafe { layout.SetFontSize(smaller, all) }?;
        if fits()? {
            return Ok(Some(smaller / size));
        }
    }
    Ok(None)
}

mod recent;
#[cfg(test)]
mod tests;

pub struct Canvas {
    rt: ID2D1RenderTarget,
    factory: ID2D1Factory,
    pub colors: &'static Palette,
    pub motion: Motion,
    write: IDWriteFactory,
    brush: ID2D1SolidColorBrush,
    /// Extremos y uniones redondeados para líneas y arcos.
    round: ID2D1StrokeStyle,
    gradients: RefCell<HashMap<GradientKey, ID2D1LinearGradientBrush>>,
    halos: RefCell<HashMap<u32, ID2D1RadialGradientBrush>>,
    fonts: Fonts,
    formats: RefCell<HashMap<FormatKey, IDWriteTextFormat>>,
    widths: RefCell<Recent<(String, u16, Face), f32>>,
    /// Textos ya compuestos: componer uno cuesta bastante más que pintarlo.
    layouts: RefCell<Recent<LayoutKey, IDWriteTextLayout>>,
    /// Idioma con el que se compuso todo lo anterior.
    edition: u32,
    imaging: Option<IWICImagingFactory>,
    brand: RefCell<Option<(i32, Option<ID2D1Bitmap>)>>,
    /// Iconos de apps por ruta y tamaño en píxeles. `None` si el archivo no tiene.
    icons: RefCell<HashMap<(String, u32), Option<ID2D1Bitmap>>>,
    pub w: f32,
    pub h: f32,
    pub scale: f32,
    pub offset: f32,
    size: (u32, u32),
}
impl Canvas {
    pub fn new(hwnd: HWND, width: u32, height: u32) -> Result<Self> {
        unsafe {
            let d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd,
                pixelSize: D2D_SIZE_U { width, height },
                ..Default::default()
            };
            let rt = d.CreateHwndRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES::default(), &props)?;
            let mut canvas = Self::from_render_target(rt.cast()?, width, height)?;
            // Respeta «Mostrar animaciones en Windows» de la accesibilidad.
            let mut animate = 1i32;
            let _ = SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some((&raw mut animate).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
            canvas.motion.still = animate == 0;
            Ok(canvas)
        }
    }
    fn from_render_target(rt: ID2D1RenderTarget, width: u32, height: u32) -> Result<Self> {
        unsafe {
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let brush = rt.CreateSolidColorBrush(&color(LIGHT.text, 1.), None)?;
            let factory = rt.GetFactory()?;
            let style = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 1.,
                ..Default::default()
            };
            let round = factory.CreateStrokeStyle(&style, None)?;
            let imaging =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok();
            Ok(Self {
                rt,
                factory,
                colors: &LIGHT,
                motion: Motion::default(),
                fonts: Fonts::new(&write),
                write,
                brush,
                round,
                halos: RefCell::default(),
                formats: RefCell::default(),
                gradients: RefCell::default(),
                widths: RefCell::new(Recent::new(TEXTS)),
                layouts: RefCell::new(Recent::new(TEXTS)),
                edition: crate::i18n::edition(),
                imaging,
                brand: RefCell::default(),
                icons: RefCell::default(),
                w: 0.,
                h: 0.,
                scale: 1.,
                offset: 0.,
                size: (width, height),
            })
        }
    }
    pub fn begin(&mut self, width: u32, height: u32, dpi: u32, dark: bool) -> Result<()> {
        self.colors = for_mode(dark);
        // Cada idioma tiene sus formas de letra: lo compuesto en otro no vale.
        if self.edition != crate::i18n::edition() {
            self.edition = crate::i18n::edition();
            self.formats.take();
            self.widths.replace(Recent::new(TEXTS));
            self.layouts.replace(Recent::new(TEXTS));
        }
        unsafe {
            if self.size != (width, height) {
                self.rt
                    .cast::<ID2D1HwndRenderTarget>()?
                    .Resize(&D2D_SIZE_U { width, height })?;
                self.size = (width, height);
            }
            self.scale = (dpi as f32 / 96.)
                .max((width as f32 / 1460.).min(height as f32 / 880.))
                .min(width as f32 / 990.)
                .min(height as f32 / 674.);
            self.rt.SetDpi(96. * self.scale, 96. * self.scale);
            self.w = (width as f32 / self.scale).min(1400.);
            self.h = height as f32 / self.scale;
            self.offset = (width as f32 / self.scale - self.w) / 2.;
            self.motion.frame();
            self.rt.BeginDraw();
            self.rt.Clear(Some(&color(self.colors.bg, 1.)));
            self.rt
                .SetTransform(&Matrix3x2::translation(self.offset, 0.));
            Ok(())
        }
    }
    pub fn end(&self) -> Result<()> {
        unsafe { self.rt.EndDraw(None, None) }
    }
    fn ink(&self, c: u32, opacity: f32) -> &ID2D1SolidColorBrush {
        unsafe {
            self.brush.SetColor(&color(c, opacity));
        }
        &self.brush
    }
    pub fn fill(&self, r: Rect, radius: f32, c: u32) {
        self.tint(r, radius, c, 1.);
    }
    pub fn tint(&self, r: Rect, radius: f32, c: u32, a: f32) {
        unsafe {
            self.rt
                .FillRoundedRectangle(&r.rounded(radius), self.ink(c, a));
        }
    }
    pub fn stroke(&self, r: Rect, radius: f32, c: u32, width: f32) {
        unsafe {
            self.rt
                .DrawRoundedRectangle(&r.rounded(radius), self.ink(c, 1.), width, None);
        }
    }
    /// Dibuja `f` desplazado `dy` píxeles y con la opacidad indicada.
    pub fn layer(&self, opacity: f32, dy: f32, f: impl FnOnce()) {
        if opacity >= 0.999 && dy.abs() < 0.05 {
            return f();
        }
        let base = Matrix3x2::translation(self.offset, 0.);
        unsafe {
            let params = D2D1_LAYER_PARAMETERS {
                contentBounds: D2D_RECT_F {
                    left: f32::MIN,
                    top: f32::MIN,
                    right: f32::MAX,
                    bottom: f32::MAX,
                },
                maskTransform: Matrix3x2::identity(),
                opacity: opacity.clamp(0., 1.),
                ..Default::default()
            };
            self.rt.PushLayer(&params, None);
            self.rt
                .SetTransform(&Matrix3x2::translation(self.offset, dy));
        }
        f();
        unsafe {
            self.rt.SetTransform(&base);
            self.rt.PopLayer();
        }
    }
    /// Limita el dibujo de `f` al rectángulo `r`.
    pub fn clip(&self, r: Rect, f: impl FnOnce()) {
        unsafe {
            self.rt
                .PushAxisAlignedClip(&r.native(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
        f();
        unsafe { self.rt.PopAxisAlignedClip() }
    }
    fn path(&self, points: &[(f32, f32)], closed: bool) -> Option<ID2D1PathGeometry> {
        let (first, rest) = points.split_first()?;
        unsafe {
            let geometry = self.factory.CreatePathGeometry().ok()?;
            let sink = geometry.Open().ok()?;
            sink.BeginFigure(
                V::new(first.0, first.1),
                if closed {
                    D2D1_FIGURE_BEGIN_FILLED
                } else {
                    D2D1_FIGURE_BEGIN_HOLLOW
                },
            );
            for p in rest {
                sink.AddLine(V::new(p.0, p.1));
            }
            sink.EndFigure(if closed {
                D2D1_FIGURE_END_CLOSED
            } else {
                D2D1_FIGURE_END_OPEN
            });
            sink.Close().ok()?;
            Some(geometry)
        }
    }
    /// Línea continua con uniones suaves.
    pub fn polyline(&self, points: &[(f32, f32)], c: u32, width: f32) {
        if let Some(g) = self.path(points, false) {
            unsafe {
                self.rt
                    .DrawGeometry(&g, self.ink(c, 1.), width, &self.round);
            }
        }
    }
    /// Polígono relleno con la opacidad indicada.
    pub fn shape(&self, points: &[(f32, f32)], c: u32, a: f32) {
        if let Some(g) = self.path(points, true) {
            unsafe { self.rt.FillGeometry(&g, self.ink(c, a), None) }
        }
    }
    /// Área bajo una línea, con un degradado que se desvanece hacia `bottom`.
    pub fn area(&self, points: &[(f32, f32)], bottom: f32, c: u32, a: f32) {
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            return;
        };
        let top = points.iter().map(|p| p.1).fold(bottom, f32::min);
        let mut outline = points.to_vec();
        outline.push((last.0, bottom));
        outline.push((first.0, bottom));
        let Some(g) = self.path(&outline, true) else {
            return;
        };
        if let Some(brush) = self.linear((0., top), (0., bottom), &[(0., c, a), (1., c, 0.)]) {
            unsafe {
                self.rt.FillGeometry(&g, &brush, None);
            }
        }
    }
    /// Ancho de un texto ya traducido, en píxeles lógicos.
    pub fn measure(&self, s: &str, sz: u16, face: Face) -> f32 {
        let k = (s.to_string(), sz, face);
        if let Some(w) = self.widths.borrow_mut().get(&k) {
            return w;
        }
        let w = self.layout_width(s, sz, face);
        self.widths.borrow_mut().insert(k, w);
        w
    }
    pub(super) fn layout_width(&self, s: &str, sz: u16, face: Face) -> f32 {
        let Ok(f) = self.format((sz, face, Align::Left, false)) else {
            return 0.;
        };
        let t: Vec<_> = s.encode_utf16().collect();
        unsafe {
            let Ok(layout) = self.write.CreateTextLayout(&t, &f, 10_000., 100.) else {
                return 0.;
            };
            let mut m = DWRITE_TEXT_METRICS::default();
            if layout.GetMetrics(&mut m).is_err() {
                return 0.;
            }
            m.widthIncludingTrailingWhitespace
        }
    }
    /// Dibuja el icono real de un ejecutable. Devuelve `false` si no tiene.
    pub fn app_image(&self, r: Rect, path: &str) -> bool {
        // Tamaño en píxeles reales, redondeado para reutilizar la caché.
        let need = (r.w * self.scale).ceil() as u32;
        let px = [32, 48, 64, 96, 128]
            .into_iter()
            .find(|&p| p >= need)
            .unwrap_or(128);
        let key = (path.to_lowercase(), px);
        let mut icons = self.icons.borrow_mut();
        if !icons.contains_key(&key) {
            if icons.len() >= 256 {
                icons.clear();
            }
            let bitmap = self.load_icon(path, px);
            icons.insert(key.clone(), bitmap);
        }
        let Some(Some(bitmap)) = icons.get(&key) else {
            return false;
        };
        // Una base neutra conserva el contraste de los iconos negros y transparentes.
        if self.colors.dark {
            self.fill(r.inset(-1.), 8., 0xdfe6f5);
            self.draw_icon(r.inset(1.5), bitmap);
        } else {
            self.draw_icon(r, bitmap);
        }
        true
    }
    /// El monograma solo se decodifica al cambiar de escala o dispositivo.
    pub(super) fn brand(&self, r: Rect) -> bool {
        let size = (r.w * self.scale).round() as i32;
        let mut cached = self.brand.borrow_mut();
        if cached.as_ref().is_none_or(|(px, _)| *px != size) {
            let bitmap = crate::window::app_icon(size)
                .ok()
                .and_then(|icon| self.icon_bitmap(*icon));
            *cached = Some((size, bitmap));
        }
        let Some((_, Some(image))) = cached.as_ref() else {
            return false;
        };
        self.draw_icon(r, image);
        true
    }
    fn draw_icon(&self, r: Rect, bitmap: &ID2D1Bitmap) {
        unsafe {
            self.rt.DrawBitmap(
                bitmap,
                Some(&r.native()),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
    }
    /// Lee el logo de una app: el icono principal de un ejecutable o de un
    /// `.ico`, como hace el Explorador, o una imagen PNG/JPG pequeña como las
    /// que guardan Steam y la Microsoft Store. Solo unidades locales, para no
    /// esperar a la red, y nunca imágenes de más de 2 MB.
    fn load_icon(&self, path: &str, px: u32) -> Option<ID2D1Bitmap> {
        let bytes = path.as_bytes();
        let local = bytes.len() > 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && bytes[2] == b'\\';
        let lower = path.to_ascii_lowercase();
        if !local {
            return None;
        }
        if [".png", ".jpg", ".jpeg"].iter().any(|e| lower.ends_with(e)) {
            return self.load_image(path, px);
        }
        // Los iconos de Windows Installer (`Installer\{GUID}\…`) suelen no
        // tener extensión; Windows reconoce el formato por su contenido.
        let installer =
            lower.contains("\\installer\\{") && std::path::Path::new(&lower).extension().is_none();
        if ![".exe", ".ico", ".dll"].iter().any(|e| lower.ends_with(e)) && !installer {
            return None;
        }
        let mut icon = HICON::default();
        unsafe {
            SHDefExtractIconW(&HSTRING::from(path), 0, 0, Some(&mut icon), None, px)
                .ok()
                .ok()?;
            if icon.is_invalid() {
                return None;
            }
            let bitmap = self.icon_bitmap(icon);
            let _ = DestroyIcon(icon);
            bitmap
        }
    }
    /// Decodifica la imagen con los códecs de Windows y la ajusta a `px`.
    fn load_image(&self, path: &str, px: u32) -> Option<ID2D1Bitmap> {
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() > 2 << 20 {
            return None;
        }
        let imaging = self.imaging.as_ref()?;
        unsafe {
            let decoder = imaging
                .CreateDecoderFromFilename(
                    &HSTRING::from(path),
                    None,
                    GENERIC_READ,
                    WICDecodeMetadataCacheOnDemand,
                )
                .ok()?;
            let frame = decoder.GetFrame(0).ok()?;
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h).ok()?;
            if w == 0 || h == 0 || w > 4096 || h > 4096 {
                return None;
            }
            let scaler = imaging.CreateBitmapScaler().ok()?;
            scaler
                .Initialize(&frame, px, px, WICBitmapInterpolationModeHighQualityCubic)
                .ok()?;
            let source = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &scaler).ok()?;
            self.rt.CreateBitmapFromWicBitmap(&source, None).ok()
        }
    }
    fn icon_bitmap(&self, icon: HICON) -> Option<ID2D1Bitmap> {
        let imaging = self.imaging.as_ref()?;
        unsafe {
            let bitmap = imaging.CreateBitmapFromHICON(icon);
            let source =
                WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &bitmap.ok()?).ok()?;
            self.rt.CreateBitmapFromWicBitmap(&source, None).ok()
        }
    }
    /// Tarjeta de cristal: sombra en capas, cuerpo con un leve degradado y un
    /// borde que recoge la luz por arriba.
    pub fn panel(&self, r: Rect) {
        self.sheet(r, 16.);
    }
    pub fn sheet(&self, r: Rect, radius: f32) {
        let p = self.colors;
        let strength = if p.dark { 0.17 } else { 0.028 };
        for (grow, drop, a) in [(5., 9., 0.35), (2.5, 5., 0.6), (0.5, 2., 1.)] {
            self.tint(
                rect(
                    r.x - grow,
                    r.y - grow + drop,
                    r.w + 2. * grow,
                    r.h + 2. * grow,
                ),
                radius + grow,
                p.shadow,
                strength * a,
            );
        }
        let top = if p.dark {
            mix(p.card, WHITE, 0.035)
        } else {
            p.card
        };
        self.gradient(
            r,
            radius,
            (r.x, r.y),
            (r.x, r.y + r.h.min(260.)),
            &[(0., top, 1.), (1., p.card, 1.)],
        );
        self.rim(r, radius);
    }
    /// Borde fino, más claro arriba que abajo.
    pub fn rim(&self, r: Rect, radius: f32) {
        let p = self.colors;
        self.stroke(r.inset(0.5), radius - 0.5, p.line, 1.);
        if p.dark {
            self.edge(r.inset(0.5), radius - 0.5, WHITE, (p.rim, 0.));
        }
    }
    /// Contorno de un color que se desvanece de arriba abajo.
    pub fn edge(&self, r: Rect, radius: f32, c: u32, (top, bottom): (f32, f32)) {
        let stops = [(0., c, top), (0.55, c, bottom), (1., c, bottom)];
        if let Some(brush) = self.linear((r.x, r.y), (r.x, r.y + r.h.min(120.)), &stops) {
            unsafe {
                self.rt
                    .DrawRoundedRectangle(&r.rounded(radius), &brush, 1., None);
            }
        }
    }
    /// Luz difusa con centro en `at` y radios `size`, recortada a `within`.
    pub fn halo(
        &self,
        within: Rect,
        radius: f32,
        at: (f32, f32),
        size: (f32, f32),
        (c, a): (u32, f32),
    ) {
        if let Some(brush) = self.radial(at, size, c, a) {
            unsafe {
                self.rt
                    .FillRoundedRectangle(&within.rounded(radius), &brush);
            }
        }
    }
    /// Superficie con el degradado de la marca. `lift` la aclara y le da más
    /// resplandor al pasar el ratón, de 0 a 1.
    pub fn primary(&self, r: Rect, radius: f32, lift: f32) {
        self.vivid(r, radius, BRAND, lift);
    }
    pub fn vivid(&self, r: Rect, radius: f32, (from, to): (u32, u32), lift: f32) {
        let glow = if self.colors.dark { 0.42 } else { 0.30 } + 0.25 * lift;
        self.halo(
            rect(r.x - 26., r.y - 10., r.w + 52., r.h + 34.),
            20.,
            (r.x + r.w / 2., r.y + r.h - 4.),
            (r.w / 2. + 22., r.h * 0.72),
            (mix(from, to, 0.4), glow),
        );
        self.gradient(
            r,
            radius,
            (r.x, r.y),
            (r.x + r.w, r.y + r.h),
            &[(0., from, 1.), (1., to, 1.)],
        );
        self.tint(r, radius, WHITE, 0.08 * lift);
        self.edge(r.inset(0.5), radius - 0.5, WHITE, (0.42, 0.06));
    }
    /// Arco circular entre dos fracciones de una circunferencia: 0 mira a la
    /// derecha y crece en el sentido de las agujas del reloj.
    pub fn arc(
        &self,
        (x, y): (f32, f32),
        r: f32,
        (from, to): (f32, f32),
        (c, a): (u32, f32),
        width: f32,
    ) {
        let sweep = to - from;
        if sweep <= 0.001 {
            return;
        }
        let point = |turn: f32| {
            let angle = std::f32::consts::TAU * turn;
            V::new(x + r * angle.cos(), y + r * angle.sin())
        };
        unsafe {
            let Ok(geometry) = self.factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geometry.Open() else { return };
            sink.BeginFigure(point(from), D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: point(to),
                size: D2D_SIZE_F {
                    width: r,
                    height: r,
                },
                rotationAngle: 0.,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if sweep > 0.5 {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            if sink.Close().is_ok() {
                self.rt
                    .DrawGeometry(&geometry, self.ink(c, a), width, &self.round);
            }
        }
    }
    /// Medidor circular abierto por abajo, con un resplandor del mismo color.
    pub fn ring(&self, x: f32, y: f32, r: f32, percent: f32, col: u32) {
        self.dial((x, y), r, percent, col, self.colors.track, 4.);
    }
    pub fn dial(&self, at: (f32, f32), r: f32, percent: f32, col: u32, track: u32, width: f32) {
        const FROM: f32 = 0.375;
        const SPAN: f32 = 0.75;
        self.arc(at, r, (FROM, FROM + SPAN), (track, 1.), width);
        let share = (percent / 100.).clamp(0., 1.);
        if share > 0. {
            let span = (FROM, FROM + SPAN * share.max(0.004));
            self.arc(at, r, span, (col, 0.2), width * 2.1);
            self.arc(at, r, span, (col, 1.), width);
        }
    }
    pub fn line(&self, x: f32, y: f32, xx: f32, yy: f32, c: u32, width: f32) {
        unsafe {
            self.rt
                .DrawLine(V::new(x, y), V::new(xx, yy), self.ink(c, 1.), width, None);
        }
    }
    /// Trazo con las puntas redondeadas y opacidad propia.
    pub fn beam(&self, a: (f32, f32), b: (f32, f32), (c, alpha): (u32, f32), width: f32) {
        unsafe {
            self.rt.DrawLine(
                V::new(a.0, a.1),
                V::new(b.0, b.1),
                self.ink(c, alpha),
                width,
                &self.round,
            );
        }
    }
    pub fn dot(&self, x: f32, y: f32, r: f32, c: u32) {
        let circle = D2D1_ELLIPSE {
            point: V::new(x, y),
            radiusX: r,
            radiusY: r,
        };
        unsafe {
            self.rt.FillEllipse(&circle, self.ink(c, 1.));
        }
    }
    pub fn gradient(
        &self,
        r: Rect,
        rad: f32,
        start: (f32, f32),
        end: (f32, f32),
        stops: &[(f32, u32, f32)],
    ) {
        if let Some(brush) = self.linear(start, end, stops) {
            unsafe {
                self.rt.FillRoundedRectangle(&r.rounded(rad), &brush);
            }
        }
    }
    fn radial(
        &self,
        (x, y): (f32, f32),
        size: (f32, f32),
        c: u32,
        a: f32,
    ) -> Option<ID2D1RadialGradientBrush> {
        let mut halos = self.halos.borrow_mut();
        unsafe {
            let brush = if let Some(brush) = halos.get(&c) {
                brush.clone()
            } else {
                let stops = FALLOFF.map(|(position, share)| D2D1_GRADIENT_STOP {
                    position,
                    color: color(c, share),
                });
                let colors = self
                    .rt
                    .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                    .ok()?;
                let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES::default();
                let brush = self
                    .rt
                    .CreateRadialGradientBrush(&props, None, &colors)
                    .ok()?;
                if halos.len() >= 48 {
                    halos.clear();
                }
                halos.insert(c, brush.clone());
                brush
            };
            brush.SetCenter(V::new(x, y));
            brush.SetRadiusX(size.0);
            brush.SetRadiusY(size.1);
            brush.SetOpacity(a.clamp(0., 1.));
            Some(brush)
        }
    }
    // Cada pincel pertenece al destino Direct2D actual. Las tarjetas y las
    // gráficas comparten colores y solo necesitan actualizar los extremos.
    fn linear(
        &self,
        start: (f32, f32),
        end: (f32, f32),
        stops: &[(f32, u32, f32)],
    ) -> Option<ID2D1LinearGradientBrush> {
        let key: GradientKey = stops
            .iter()
            .map(|&(p, c, a)| (p.to_bits(), c, a.to_bits()))
            .collect();
        let mut brushes = self.gradients.borrow_mut();
        let start = V::new(start.0, start.1);
        let end = V::new(end.0, end.1);
        unsafe {
            if let Some(brush) = brushes.get(&key) {
                brush.SetStartPoint(start);
                brush.SetEndPoint(end);
                return Some(brush.clone());
            }
            let stops: Vec<_> = stops
                .iter()
                .map(|&(position, c, a)| D2D1_GRADIENT_STOP {
                    position,
                    color: color(c, a),
                })
                .collect();
            let colors = self
                .rt
                .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                .ok()?;
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: start,
                endPoint: end,
            };
            let brush = self
                .rt
                .CreateLinearGradientBrush(&props, None, &colors)
                .ok()?;
            if brushes.len() >= 96 {
                brushes.clear();
            }
            brushes.insert(key, brush.clone());
            Some(brush)
        }
    }
    fn format(&self, key: FormatKey) -> Result<IDWriteTextFormat> {
        if let Some(f) = self.formats.borrow().get(&key) {
            return Ok(f.clone());
        }
        let (sz, face, align, reversed) = key;
        let family = match face {
            Face::Icon => self.fonts.icons,
            _ if sz >= DISPLAY => self.fonts.display,
            _ => self.fonts.text,
        };
        let weight = match face {
            Face::Bold => DWRITE_FONT_WEIGHT_SEMI_BOLD,
            Face::Heavy => DWRITE_FONT_WEIGHT_BOLD,
            _ => DWRITE_FONT_WEIGHT_NORMAL,
        };
        unsafe {
            let f = self.write.CreateTextFormat(
                family,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                sz as f32,
                &HSTRING::from(crate::i18n::current().tag()),
            )?;
            if reversed {
                f.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?;
            }
            // El principio de un texto que se lee al revés está a la derecha.
            f.SetTextAlignment(match (align, reversed) {
                (Align::Center, _) => DWRITE_TEXT_ALIGNMENT_CENTER,
                (Align::Left, false) | (Align::Right, true) => DWRITE_TEXT_ALIGNMENT_LEADING,
                (Align::Left, true) | (Align::Right, false) => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            if face != Face::Wrap {
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                let ellipsis = self.write.CreateEllipsisTrimmingSign(&f)?;
                f.SetTrimming(
                    &DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        ..Default::default()
                    },
                    &ellipsis,
                )?;
            }
            self.formats.borrow_mut().insert(key, f.clone());
            Ok(f)
        }
    }
    /// Dibuja un texto de la interfaz en el idioma elegido.
    pub fn text(&self, r: Rect, s: &str, sz: u16, c: u32, face: Face, align: Align) {
        if face == Face::Icon {
            self.plain(r, s, sz, c, face, align);
        } else {
            let translated = crate::i18n::tr(s);
            self.write_in(r, &translated, c, (sz, face, align), true);
        }
    }
    /// Dibuja datos del usuario tal cual: nombres de archivos, carpetas y apps.
    pub fn plain(&self, r: Rect, s: &str, sz: u16, c: u32, face: Face, align: Align) {
        #[cfg(test)]
        tests::check_plain(s, face);
        self.write_in(r, s, c, (sz, face, align), false);
    }
    fn write_in(&self, r: Rect, s: &str, c: u32, look: (u16, Face, Align), fit: bool) {
        if s.is_empty() || r.w <= 0. {
            return;
        }
        let (sz, face, align) = look;
        if let Ok(layout) = self.layout(r, s, (sz, face, align, right_to_left(s)), fit) {
            unsafe {
                self.rt.DrawTextLayout(
                    V::new(r.x, r.y),
                    &layout,
                    self.ink(c, 1.),
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
            }
        }
    }
    fn layout(&self, r: Rect, s: &str, format: FormatKey, fit: bool) -> Result<IDWriteTextLayout> {
        let key = (s.to_string(), format, r.w.to_bits(), r.h.to_bits(), fit);
        if let Some(layout) = self.layouts.borrow_mut().get(&key) {
            return Ok(layout);
        }
        let text: Vec<_> = s.encode_utf16().collect();
        let f = self.format(format)?;
        let layout = unsafe { self.write.CreateTextLayout(&text, &f, r.w, r.h.max(0.)) }?;
        if fit {
            let _size = tighten(&layout, text.len() as u32, format, r.h)?;
            #[cfg(test)]
            tests::check_fit(r, s, _size);
        }
        self.layouts.borrow_mut().insert(key, layout.clone());
        Ok(layout)
    }
    pub fn icon(&self, x: f32, y: f32, s: &str, sz: u16, c: u32) {
        self.text(
            rect(x - 18., y - 18., 36., 36.),
            s,
            sz,
            c,
            Face::Icon,
            Align::Center,
        );
    }
}
