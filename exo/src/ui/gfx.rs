//! Direct2D and DirectWrite as the menus use them: a render target on the
//! window, sized in the design's CSS pixels (the window's DPI does the rest,
//! as a browser does), brushes, paths, and text with the design's letter
//! spacing.

use std::cell::RefCell;
use std::collections::HashMap;

use windows::core::{Interface, Result, HSTRING};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{BOOL, HWND};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

pub type Color = D2D1_COLOR_F;

/// A path's figure: points, whether it closes, and whether its points after
/// the first are cubic Bézier control points, three at a time.
type Figure<'a> = (&'a [(f32, f32)], bool, bool);

/// `#rrggbb` and an alpha.
pub fn hex(rgb: u32, a: f32) -> Color {
    Color {
        r: ((rgb >> 16) & 0xFF) as f32 / 255.0,
        g: ((rgb >> 8) & 0xFF) as f32 / 255.0,
        b: (rgb & 0xFF) as f32 / 255.0,
        a,
    }
}

/// `rgba(r, g, b, a)` as CSS writes it.
pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color { r: f32::from(r) / 255.0, g: f32::from(g) / 255.0, b: f32::from(b) / 255.0, a }
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}

pub fn pt(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

pub fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> D2D1_ELLIPSE {
    D2D1_ELLIPSE { point: pt(cx, cy), radiusX: rx, radiusY: ry }
}

pub fn translate(x: f32, y: f32) -> Matrix3x2 {
    Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: x, M32: y }
}

pub fn scale(sx: f32, sy: f32) -> Matrix3x2 {
    Matrix3x2 { M11: sx, M12: 0.0, M21: 0.0, M22: sy, M31: 0.0, M32: 0.0 }
}

pub const IDENTITY: Matrix3x2 = Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: 0.0, M32: 0.0 };

/// The three faces of the design: Oswald for titles, DM Mono for labels, DM
/// Sans for prose; Windows' nearest of each.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Fuente {
    Display,
    Mono,
    Sans,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// A run of text as the design sets it.
#[derive(Clone, Copy)]
pub struct Txt<'a> {
    pub s: &'a str,
    pub font: Fuente,
    pub size: f32,
    /// CSS `letter-spacing`, in em.
    pub spacing: f32,
    pub upper: bool,
    pub weight: i32,
}

impl<'a> Txt<'a> {
    pub fn new(s: &'a str, font: Fuente, size: f32) -> Self {
        Self { s, font, size, spacing: 0.0, upper: false, weight: 400 }
    }
    pub fn spacing(mut self, em: f32) -> Self {
        self.spacing = em;
        self
    }
    pub fn upper(mut self) -> Self {
        self.upper = true;
        self
    }
    pub fn weight(mut self, w: i32) -> Self {
        self.weight = w;
        self
    }
}

pub struct Gfx {
    pub d2d: ID2D1Factory,
    pub dw: IDWriteFactory,
    pub rt: ID2D1HwndRenderTarget,
    /// The window in CSS pixels.
    pub w: f32,
    pub h: f32,
    /// Device pixels per CSS pixel.
    pub dpr: f32,
    families: [(String, DWRITE_FONT_STRETCH); 3],
    formats: RefCell<HashMap<(Fuente, u32, i32), IDWriteTextFormat>>,
    solid: ID2D1SolidColorBrush,
}

impl Gfx {
    pub fn new(hwnd: HWND, px_w: u32, px_h: u32, dpr: f32) -> Result<Self> {
        // SAFETY: plain factory and resource creation on this thread.
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let rt = Self::target(&d2d, hwnd, px_w, px_h, dpr)?;
            let solid = rt.CreateSolidColorBrush(&hex(0xffffff, 1.0), None)?;
            let families = [
                pick(&dw, &[("Bahnschrift SemiCondensed", DWRITE_FONT_STRETCH_NORMAL), ("Bahnschrift", DWRITE_FONT_STRETCH_SEMI_CONDENSED), ("Arial Narrow", DWRITE_FONT_STRETCH_NORMAL)]),
                pick(&dw, &[("Cascadia Mono", DWRITE_FONT_STRETCH_NORMAL), ("Consolas", DWRITE_FONT_STRETCH_NORMAL)]),
                pick(&dw, &[("Segoe UI Variable Text", DWRITE_FONT_STRETCH_NORMAL), ("Segoe UI", DWRITE_FONT_STRETCH_NORMAL)]),
            ];
            Ok(Self {
                d2d,
                dw,
                rt,
                w: px_w as f32 / dpr,
                h: px_h as f32 / dpr,
                dpr,
                families,
                formats: RefCell::new(HashMap::new()),
                solid,
            })
        }
    }

    fn target(d2d: &ID2D1Factory, hwnd: HWND, px_w: u32, px_h: u32, dpr: f32) -> Result<ID2D1HwndRenderTarget> {
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0 * dpr,
            dpiY: 96.0 * dpr,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd,
            pixelSize: D2D_SIZE_U { width: px_w.max(1), height: px_h.max(1) },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };
        // SAFETY: the window is ours and alive.
        let rt = unsafe { d2d.CreateHwndRenderTarget(&props, &hwnd_props)? };
        // SAFETY: plain state of the target.
        unsafe {
            rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }
        Ok(rt)
    }

    /// The target again (after the device was lost).
    pub fn recreate(&mut self, hwnd: HWND, px_w: u32, px_h: u32) -> Result<()> {
        self.rt = Self::target(&self.d2d, hwnd, px_w, px_h, self.dpr)?;
        // SAFETY: a brush of the new target.
        self.solid = unsafe { self.rt.CreateSolidColorBrush(&hex(0xffffff, 1.0), None)? };
        self.w = px_w as f32 / self.dpr;
        self.h = px_h as f32 / self.dpr;
        Ok(())
    }

    pub fn resize(&mut self, px_w: u32, px_h: u32) {
        // SAFETY: plain call on the target.
        let _ = unsafe { self.rt.Resize(&D2D_SIZE_U { width: px_w.max(1), height: px_h.max(1) }) };
        self.w = px_w as f32 / self.dpr;
        self.h = px_h as f32 / self.dpr;
    }

    pub fn solid(&self, c: Color) -> &ID2D1SolidColorBrush {
        // SAFETY: plain call on our brush.
        unsafe { self.solid.SetColor(&c) };
        &self.solid
    }

    fn stops(&self, stops: &[(f32, Color)]) -> Result<ID2D1GradientStopCollection> {
        let stops: Vec<D2D1_GRADIENT_STOP> = stops.iter().map(|&(position, color)| D2D1_GRADIENT_STOP { position, color }).collect();
        // SAFETY: plain resource creation.
        unsafe { self.rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) }
    }

    pub fn linear(&self, x0: f32, y0: f32, x1: f32, y1: f32, stops: &[(f32, Color)]) -> Result<ID2D1LinearGradientBrush> {
        let stops = self.stops(stops)?;
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: pt(x0, y0), endPoint: pt(x1, y1) };
        // SAFETY: plain resource creation.
        unsafe { self.rt.CreateLinearGradientBrush(&props, None, &stops) }
    }

    pub fn radial(&self, cx: f32, cy: f32, rx: f32, ry: f32, stops: &[(f32, Color)]) -> Result<ID2D1RadialGradientBrush> {
        let stops = self.stops(stops)?;
        let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center: pt(cx, cy),
            gradientOriginOffset: pt(0.0, 0.0),
            radiusX: rx,
            radiusY: ry,
        };
        // SAFETY: plain resource creation.
        unsafe { self.rt.CreateRadialGradientBrush(&props, None, &stops) }
    }

    /// A path from figures of points: `(points, closed)`; with `curves`, the
    /// points after the first are taken three at a time as cubic Béziers.
    pub fn path(&self, figures: &[Figure<'_>]) -> Result<ID2D1PathGeometry> {
        // SAFETY: plain geometry creation and filling.
        unsafe {
            let geometry = self.d2d.CreatePathGeometry()?;
            let sink = geometry.Open()?;
            sink.SetFillMode(D2D1_FILL_MODE_WINDING);
            for &(points, closed, curves) in figures {
                let Some(&(x, y)) = points.first() else { continue };
                sink.BeginFigure(pt(x, y), D2D1_FIGURE_BEGIN_FILLED);
                if curves {
                    let (cubes, _) = points[1..].as_chunks::<3>();
                    for c in cubes {
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: pt(c[0].0, c[0].1),
                            point2: pt(c[1].0, c[1].1),
                            point3: pt(c[2].0, c[2].1),
                        });
                    }
                } else {
                    for &(x, y) in &points[1..] {
                        sink.AddLine(pt(x, y));
                    }
                }
                sink.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
            }
            sink.Close()?;
            Ok(geometry)
        }
    }

    /// A path from SVG path data (`M L H V Q T Z`, absolute; what the design's
    /// shapes use), in the units it is written in.
    pub fn svg_path(&self, data: &str) -> Result<ID2D1PathGeometry> {
        // SAFETY: plain geometry creation and filling.
        unsafe {
            let geometry = self.d2d.CreatePathGeometry()?;
            let sink = geometry.Open()?;
            sink.SetFillMode(D2D1_FILL_MODE_WINDING);
            let mut tokens = svg_tokens(data).into_iter().peekable();
            let (mut cx, mut cy) = (0.0f32, 0.0f32);
            let (mut last_ctrl, mut open) = (None::<(f32, f32)>, false);
            let mut cmd = 'M';
            while let Some(token) = tokens.peek().copied() {
                if let SvgTok::Cmd(c) = token {
                    cmd = c;
                    tokens.next();
                    if c == 'Z' || c == 'z' {
                        if open {
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            open = false;
                        }
                        continue;
                    }
                }
                let mut num = || match tokens.next() {
                    Some(SvgTok::Num(v)) => v,
                    _ => 0.0,
                };
                match cmd {
                    'M' => {
                        if open {
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        let (x, y) = (num(), num());
                        sink.BeginFigure(pt(x, y), D2D1_FIGURE_BEGIN_FILLED);
                        open = true;
                        (cx, cy) = (x, y);
                        cmd = 'L';
                        last_ctrl = None;
                    }
                    'L' => {
                        let (x, y) = (num(), num());
                        sink.AddLine(pt(x, y));
                        (cx, cy) = (x, y);
                        last_ctrl = None;
                    }
                    'H' => {
                        cx = num();
                        sink.AddLine(pt(cx, cy));
                        last_ctrl = None;
                    }
                    'V' => {
                        cy = num();
                        sink.AddLine(pt(cx, cy));
                        last_ctrl = None;
                    }
                    'Q' => {
                        let (qx, qy, x, y) = (num(), num(), num(), num());
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: pt(qx, qy), point2: pt(x, y) });
                        last_ctrl = Some((qx, qy));
                        (cx, cy) = (x, y);
                    }
                    'T' => {
                        let (x, y) = (num(), num());
                        let (qx, qy) = last_ctrl.map_or((cx, cy), |(lx, ly)| (2.0 * cx - lx, 2.0 * cy - ly));
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: pt(qx, qy), point2: pt(x, y) });
                        last_ctrl = Some((qx, qy));
                        (cx, cy) = (x, y);
                    }
                    _ => {
                        tokens.next();
                    }
                }
            }
            if open {
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close()?;
            Ok(geometry)
        }
    }

    fn format(&self, font: Fuente, size: f32, weight: i32) -> Result<IDWriteTextFormat> {
        let key = (font, (size * 100.0) as u32, weight);
        if let Some(f) = self.formats.borrow().get(&key) {
            return Ok(f.clone());
        }
        let (family, stretch) = &self.families[font as usize];
        // Somewhat larger than the design's sizes, the small ones more
        // (the player, 2-dic: the labels and notes were hard to read).
        let size = size * if size < 11.0 { 1.12 } else { 1.06 };
        // SAFETY: plain resource creation.
        let format = unsafe {
            self.dw.CreateTextFormat(
                &HSTRING::from(family.as_str()),
                None,
                DWRITE_FONT_WEIGHT(weight),
                DWRITE_FONT_STYLE_NORMAL,
                *stretch,
                size,
                windows::core::w!("es-es"),
            )?
        };
        self.formats.borrow_mut().insert(key, format.clone());
        Ok(format)
    }

    /// A layout of `t`, wrapped at `max_w` (0: one line).
    pub fn layout(&self, t: &Txt, max_w: f32) -> Result<IDWriteTextLayout> {
        let text = if t.upper { t.s.to_uppercase() } else { t.s.to_string() };
        let wide: Vec<u16> = text.encode_utf16().collect();
        let format = self.format(t.font, t.size, t.weight)?;
        // SAFETY: plain resource creation and settings.
        unsafe {
            let layout = self.dw.CreateTextLayout(&wide, &format, if max_w > 0.0 { max_w } else { 100_000.0 }, 100_000.0)?;
            layout.SetWordWrapping(if max_w > 0.0 { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
            if t.spacing != 0.0 {
                if let Ok(spaced) = layout.cast::<IDWriteTextLayout1>() {
                    let _ = spaced.SetCharacterSpacing(0.0, t.spacing * t.size, 0.0, DWRITE_TEXT_RANGE { startPosition: 0, length: wide.len() as u32 });
                }
            }
            Ok(layout)
        }
    }

    pub fn line_height(&self, layout: &IDWriteTextLayout, height: f32) {
        // SAFETY: plain setting.
        let _ = unsafe { layout.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, height, height * 0.8) };
    }

    /// Width and height of a laid-out text.
    pub fn size(layout: &IDWriteTextLayout) -> (f32, f32) {
        let mut m = DWRITE_TEXT_METRICS::default();
        // SAFETY: plain query into our struct.
        let _ = unsafe { layout.GetMetrics(&mut m) };
        (m.widthIncludingTrailingWhitespace, m.height)
    }

    pub fn draw(&self, rt: &ID2D1RenderTarget, layout: &IDWriteTextLayout, x: f32, y: f32, brush: &ID2D1Brush) {
        // SAFETY: drawing between BeginDraw and EndDraw.
        unsafe { rt.DrawTextLayout(pt(x, y), layout, brush, D2D1_DRAW_TEXT_OPTIONS_NONE) };
    }

    pub fn measure(&self, t: &Txt) -> (f32, f32) {
        self.layout(t, 0.0).map_or((0.0, 0.0), |l| Self::size(&l))
    }
}

/// The first family of `candidates` Windows has.
fn pick(dw: &IDWriteFactory, candidates: &[(&str, DWRITE_FONT_STRETCH)]) -> (String, DWRITE_FONT_STRETCH) {
    let mut collection: Option<IDWriteFontCollection> = None;
    // SAFETY: plain queries.
    unsafe {
        if dw.GetSystemFontCollection(&mut collection, false).is_ok() {
            if let Some(collection) = collection {
                for &(name, stretch) in candidates {
                    let (mut index, mut exists) = (0u32, BOOL(0));
                    if collection.FindFamilyName(&HSTRING::from(name), &mut index, &mut exists).is_ok() && exists.as_bool() {
                        return (name.to_string(), stretch);
                    }
                }
            }
        }
    }
    let (name, stretch) = candidates[candidates.len() - 1];
    (name.to_string(), stretch)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum SvgTok {
    Cmd(char),
    Num(f32),
}

fn svg_tokens(data: &str) -> Vec<SvgTok> {
    let mut out = Vec::new();
    let mut number = String::new();
    let flush = |number: &mut String, out: &mut Vec<SvgTok>| {
        if !number.is_empty() {
            if let Ok(v) = number.parse::<f32>() {
                out.push(SvgTok::Num(v));
            }
            number.clear();
        }
    };
    for c in data.chars() {
        if c.is_ascii_alphabetic() && c != 'e' {
            flush(&mut number, &mut out);
            out.push(SvgTok::Cmd(c));
        } else if c == '-' && !number.is_empty() && !number.ends_with('e') {
            flush(&mut number, &mut out);
            number.push(c);
        } else if c.is_ascii_digit() || c == '.' || c == '-' || c == 'e' {
            number.push(c);
        } else {
            flush(&mut number, &mut out);
        }
    }
    flush(&mut number, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::{svg_tokens, SvgTok};

    #[test]
    fn svg_paths_are_read_as_written() {
        let t = svg_tokens("M7 5 H70 L96 73 Q240 602 430 638 T820 630Z");
        assert_eq!(t[0], SvgTok::Cmd('M'));
        assert_eq!(t[1], SvgTok::Num(7.0));
        assert_eq!(t.last(), Some(&SvgTok::Cmd('Z')));
        assert_eq!(svg_tokens("M0 -5-3").len(), 4);
    }
}
