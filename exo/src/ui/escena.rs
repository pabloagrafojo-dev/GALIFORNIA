//! The pictures of the design (prototype v10): the Galifornia dusk behind the
//! menus (sky, sun with its bands, the city, the sea, the palms and the dark
//! veils), the AI mark with its reflection on the water, and the intro: the
//! mark rising out of dark water under a light.
//!
//! Coordinates are the design's CSS pixels; `w` and `h` the window's.

use std::mem::ManuallyDrop;

use windows::core::Result;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;

use super::gfx::{ellipse, hex, pt, rect, rgba, scale, translate, Gfx, IDENTITY};

/// The mark of the design (`#ai-mark`, viewBox 258×195): a V and an I that
/// read "AI" upside down, and so on the water.
const MARK_V: &str = "M7 5 H70 L96 73 L122 5 H185 L96 190 Z";
const MARK_I: &str = "M197 5 H251 V190 H197 Z";
const MARK_LINE_V: &str = "M12 9 H67 L95 80";
const MARK_LINE_I: &str = "M202 10 V184";
pub const MARK_W: f32 = 258.0;
pub const MARK_H: f32 = 195.0;

/// The palm of the design (viewBox 280×600).
const PALM_TRUNK: &str = "M122 600 Q134 445 144 290 Q148 182 166 75";
const PALM_FRONDS: &str = "M140 305 Q100 196 8 174 Q74 165 130 225 Q73 119 35 100 Q115 117 151 225 Q145 107 181 15 Q188 125 165 225 Q222 119 275 113 Q221 167 171 246 Q240 202 275 210 Q221 266 161 285";

/// The landscape of the design (viewBox 1600×900, drawn mirrored).
const SKYLINE: &str = "M0 620 L0 548 70 548 70 600 115 600 115 505 174 505 174 612 222 612 222 564 280 564 280 622 340 622 340 540 395 540 395 605 452 605 452 490 515 490 515 616 570 616 570 560 635 560 635 612 690 612 690 525 750 525 750 612 810 612 810 540 875 540 875 620 935 620 935 505 995 505 995 612 1054 612 1054 555 1110 555 1110 610 1170 610 1170 485 1235 485 1235 618 1295 618 1295 535 1355 535 1355 615 1420 615 1420 555 1480 555 1480 620 1540 620 1540 510 1600 510 1600 900 0 900Z";
const SEA: &str = "M0 640 Q240 602 430 638 T820 630 T1200 636 T1600 624 L1600 900 L0 900Z";
const WAVES: [&str; 4] = ["M660 695 Q1030 670 1450 690", "M720 724 Q1080 703 1500 721", "M820 755 Q1150 741 1570 752", "M880 785 Q1170 774 1600 785"];
const SEA_DARK: &str = "M0 790 Q280 742 510 788 T1010 780 T1600 770 L1600 900 L0 900Z";

/// `.city-silhouette`'s polygon, in percent of its box.
const CITY: [(f32, f32); 47] = [
    (0., 80.), (4., 80.), (4., 54.), (7., 54.), (7., 69.), (10., 69.), (10., 35.), (13., 35.), (13., 74.), (17., 74.), (17., 48.), (20., 48.),
    (20., 71.), (24., 71.), (24., 25.), (28., 25.), (28., 78.), (33., 78.), (33., 45.), (36., 45.), (36., 72.), (40., 72.), (40., 36.), (44., 36.),
    (44., 78.), (48., 78.), (48., 56.), (52., 56.), (52., 72.), (58., 72.), (58., 40.), (62., 40.), (62., 78.), (67., 78.), (67., 49.), (71., 49.),
    (71., 74.), (76., 74.), (76., 29.), (80., 29.), (80., 78.), (86., 78.), (86., 52.), (90., 52.), (90., 74.), (95., 74.), (95., 58.),
];

/// `.ocean`'s wavy top, in percent of its box.
const OCEAN: [(f32, f32); 10] = [(0., 4.), (13., 13.), (28., 8.), (41., 15.), (55., 7.), (70., 13.), (85., 4.), (100., 11.), (100., 100.), (0., 100.)];

/// The mark's paths and brushes, made once.
pub struct Mark {
    v: ID2D1PathGeometry,
    i: ID2D1PathGeometry,
    line_v: ID2D1PathGeometry,
    line_i: ID2D1PathGeometry,
    fill: ID2D1LinearGradientBrush,
    /// The fill fading downwards, for the reflection.
    fade: ID2D1LinearGradientBrush,
    sheen_v: ID2D1LinearGradientBrush,
    sheen_i: ID2D1LinearGradientBrush,
    edge: ID2D1LinearGradientBrush,
    miter: ID2D1StrokeStyle,
}

impl Mark {
    pub fn new(g: &Gfx) -> Result<Self> {
        let gradient = [(0.0, hex(0x6669ff, 1.0)), (0.22, hex(0xa445d9, 1.0)), (0.47, hex(0xe94aa9, 1.0)), (0.68, hex(0xff7097, 1.0)), (1.0, hex(0xffc17b, 1.0))];
        let fade = [(0.0, hex(0x6669ff, 0.75)), (0.22, hex(0xa445d9, 0.5)), (0.47, hex(0xe94aa9, 0.24)), (0.68, hex(0xff7097, 0.08)), (0.85, hex(0xffc17b, 0.0))];
        let sheen = [(0.0, hex(0xffffff, 0.28)), (0.34, hex(0xffffff, 0.055)), (1.0, hex(0xffffff, 0.0))];
        let edge = [(0.0, hex(0xff8ad1, 1.0)), (0.55, hex(0xff4f9e, 1.0)), (1.0, hex(0xffbf80, 1.0))];
        let props = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: D2D1_CAP_STYLE_FLAT,
            endCap: D2D1_CAP_STYLE_FLAT,
            dashCap: D2D1_CAP_STYLE_FLAT,
            lineJoin: D2D1_LINE_JOIN_MITER_OR_BEVEL,
            miterLimit: 2.0,
            dashStyle: D2D1_DASH_STYLE_SOLID,
            dashOffset: 0.0,
        };
        Ok(Self {
            v: g.svg_path(MARK_V)?,
            i: g.svg_path(MARK_I)?,
            line_v: g.svg_path(MARK_LINE_V)?,
            line_i: g.svg_path(MARK_LINE_I)?,
            fill: g.linear(0.0, 5.0, 0.0, 190.0, &gradient)?,
            fade: g.linear(0.0, 5.0, 0.0, 190.0, &fade)?,
            sheen_v: g.linear(7.0, 5.0, 185.0, 190.0, &sheen)?,
            sheen_i: g.linear(197.0, 5.0, 251.0, 190.0, &sheen)?,
            edge: g.linear(0.0, 5.0, 0.0, 190.0, &edge)?,
            // SAFETY: plain resource creation.
            miter: unsafe { g.d2d.CreateStrokeStyle(&props, None)? },
        })
    }

    /// The mark `w` wide with its top left at `(x, y)`: read as "AI" (`upright`,
    /// as the menus show it) or as the water shows it; `alpha` over all.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, g: &Gfx, rt: &ID2D1RenderTarget, x: f32, y: f32, w: f32, upright: bool, alpha: f32, reflection: bool) {
        let k = w / MARK_W;
        let place = if upright {
            scale(k, -k) * translate(x, y + MARK_H * k)
        } else {
            scale(k, k) * translate(x, y)
        };
        let fill: &ID2D1Brush = if reflection { &self.fade } else { &self.fill };
        // SAFETY: drawing between BeginDraw and EndDraw; brushes of this target.
        unsafe {
            let mut before = IDENTITY;
            rt.GetTransform(&mut before);
            rt.SetTransform(&(place * before));
            for brush in [fill, &self.sheen_v, &self.sheen_i, &self.edge] {
                brush.SetOpacity(alpha);
            }
            let dark = g.solid(hex(0x2c1048, alpha * if reflection { 0.35 } else { 1.0 }));
            for (shape, sheen) in [(&self.v, &self.sheen_v), (&self.i, &self.sheen_i)] {
                rt.FillGeometry(shape, fill, None);
                rt.DrawGeometry(shape, dark, 8.0, &self.miter);
                rt.FillGeometry(shape, sheen, None);
                if !reflection {
                    rt.DrawGeometry(shape, &self.edge, 2.1, &self.miter);
                }
            }
            if !reflection {
                rt.DrawGeometry(&self.line_v, g.solid(hex(0xfff0ff, 0.28 * alpha)), 1.15, None);
                rt.DrawGeometry(&self.line_i, g.solid(hex(0xfff0ff, 0.24 * alpha)), 1.1, None);
            }
            for brush in [fill, &self.sheen_v, &self.sheen_i, &self.edge] {
                brush.SetOpacity(1.0);
            }
            rt.SetTransform(&before);
        }
    }

    /// The mark's reflection under `y` (the water's edge), `w` wide and `h`
    /// tall at most, in bands moved by ripples at time `t`: `alpha` at the
    /// edge, fading downwards as `mask` says (position 0..1, alpha).
    #[allow(clippy::too_many_arguments)]
    pub fn reflection(&self, g: &Gfx, rt: &ID2D1RenderTarget, x: f32, y: f32, w: f32, h: f32, t: f32, alpha: f32, ripple: f32, mask: &[(f32, f32)]) {
        let bands = 26;
        let band = h / bands as f32;
        for b in 0..bands {
            let top = y + b as f32 * band;
            let at = (b as f32 + 0.5) / bands as f32;
            let m = sample(mask, at);
            if m <= 0.003 {
                continue;
            }
            let depth = 0.35 + at;
            let dx = ripple * depth * ((t * 1.6 + b as f32 * 0.55).sin() * 0.7 + (t * 0.9 - b as f32 * 0.23).sin() * 0.3);
            // SAFETY: drawing between BeginDraw and EndDraw.
            unsafe {
                rt.PushAxisAlignedClip(&rect(x - 40.0, top, w + 80.0, band + 0.6), D2D1_ANTIALIAS_MODE_ALIASED);
            }
            self.draw(g, rt, x + dx, y, w, false, alpha * m, true);
            // SAFETY: as above.
            unsafe { rt.PopAxisAlignedClip() };
        }
    }
}

/// A piecewise-linear curve at `x`.
fn sample(curve: &[(f32, f32)], x: f32) -> f32 {
    let mut prev = curve[0];
    if x <= prev.0 {
        return prev.1;
    }
    for &p in &curve[1..] {
        if x <= p.0 {
            let k = (x - prev.0) / (p.0 - prev.0).max(1e-6);
            return prev.1 + (p.1 - prev.1) * k;
        }
        prev = p;
    }
    prev.1
}

pub fn clamp(lo: f32, v: f32, hi: f32) -> f32 {
    v.max(lo).min(hi)
}

/// The dusk behind the menus, drawn once into a bitmap (and a blurred one
/// for the screens over it).
pub struct Mundo {
    pub sharp: Option<ID2D1Bitmap>,
    pub blurred: Option<ID2D1Bitmap>,
    size: (f32, f32),
}

impl Mundo {
    pub fn new() -> Self {
        Self { sharp: None, blurred: None, size: (0.0, 0.0) }
    }

    pub fn forget(&mut self) {
        self.sharp = None;
        self.blurred = None;
    }

    /// The bitmaps for the window's size, made if they are not.
    pub fn ensure(&mut self, g: &Gfx, mark: &Mark) -> Result<()> {
        if self.sharp.is_some() && self.size == (g.w, g.h) {
            return Ok(());
        }
        self.size = (g.w, g.h);
        // SAFETY: plain resource creation and drawing into our own targets.
        unsafe {
            let full = g.rt.CreateCompatibleRenderTarget(Some(&D2D_SIZE_F { width: g.w, height: g.h }), None, None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE)?;
            full.BeginDraw();
            draw_world(g, &full)?;
            full.EndDraw(None, None)?;
            let sharp = full.GetBitmap()?;
            // The screens over the menus blur what is behind them (9 px): the
            // dusk and the mark, drawn small and stretched back.
            let with_mark = g.rt.CreateCompatibleRenderTarget(Some(&D2D_SIZE_F { width: g.w, height: g.h }), None, None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE)?;
            with_mark.BeginDraw();
            with_mark.DrawBitmap(&sharp, None, 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            let (bx, by, bw) = brand_mark_place(g.w, g.h);
            mark.draw(g, &with_mark, bx, by, bw, true, 1.0, false);
            with_mark.EndDraw(None, None)?;
            let behind = with_mark.GetBitmap()?;
            let small_size = D2D_SIZE_F { width: (g.w / 10.0).max(8.0), height: (g.h / 10.0).max(8.0) };
            let small = g.rt.CreateCompatibleRenderTarget(Some(&small_size), None, None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE)?;
            small.BeginDraw();
            small.DrawBitmap(&behind, Some(&rect(0.0, 0.0, small_size.width, small_size.height)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            small.EndDraw(None, None)?;
            self.blurred = Some(small.GetBitmap()?);
            self.sharp = Some(sharp);
        }
        Ok(())
    }
}

/// Where the menus put the mark: the right column (`.brand-block`).
pub fn brand_mark_place(w: f32, h: f32) -> (f32, f32, f32) {
    let mark_w = clamp(185.0, 0.21 * w, 300.0);
    let right = w - 8.5 * w / 100.0;
    let x = right - mark_w;
    // Kicker, mark and reflection, centred in the column, 5vh up.
    let block_h = 14.0 + 21.0 + mark_w * MARK_H / MARK_W + clamp(58.0, 0.072 * w, 102.0);
    let top = 0.12 * h + (h * 0.78 - block_h) / 2.0 - 0.05 * h;
    (x, top + 35.0, mark_w)
}

fn draw_world(g: &Gfx, rt: &ID2D1RenderTarget) -> Result<()> {
    let (w, h) = (g.w, g.h);
    // SAFETY: drawing between BeginDraw and EndDraw on targets of ours.
    unsafe {
        // .menu-world
        let sky = g.linear(0.0, 0.0, 0.0, h, &[(0.0, hex(0x14132d, 1.0)), (0.30, hex(0x48315f, 1.0)), (0.54, hex(0xc65381, 1.0)), (0.69, hex(0xffb27b, 1.0)), (0.81, hex(0x27394b, 1.0)), (1.0, hex(0x071522, 1.0))])?;
        rt.FillRectangle(&rect(0.0, 0.0, w, h), &sky);

        // .sun-halo, behind the landscape.
        let halo = clamp(240.0, 0.30 * w, 440.0);
        let (hx, hy) = (0.12 * w + halo / 2.0, 0.12 * h + halo / 2.0);
        let glow = g.radial(hx, hy, halo * 0.9, halo * 0.9, &[(0.0, rgba(255, 111, 142, 0.28)), (0.6, rgba(255, 111, 142, 0.12)), (1.0, rgba(255, 111, 142, 0.0))])?;
        rt.FillEllipse(&ellipse(hx, hy, halo * 0.9, halo * 0.9), &glow);
        let sun = g.radial(hx - 0.07 * halo, hy - 0.08 * halo, halo * 0.5, halo * 0.5, &[(0.0, hex(0xfff0bf, 1.0)), (0.25, hex(0xffc28a, 1.0)), (0.54, hex(0xff7b9f, 1.0)), (0.72, rgba(170, 76, 191, 0.2)), (0.76, rgba(170, 76, 191, 0.0))])?;
        rt.FillEllipse(&ellipse(hx, hy, halo / 2.0, halo / 2.0), &sun);

        // .landscape: the SVG, mirrored, covering the window, at .83.
        let layer = rt.CreateLayer(None)?;
        let params = D2D1_LAYER_PARAMETERS {
            contentBounds: rect(-1e6, -1e6, 2e6, 2e6),
            geometricMask: ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: IDENTITY,
            opacity: 0.83,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        rt.PushLayer(&params, &layer);
        let s = (w / 1600.0).max(h / 900.0);
        let (ox, oy) = ((w - 1600.0 * s) / 2.0, (h - 900.0 * s) / 2.0);
        rt.SetTransform(&(scale(-s, s) * translate(ox + 1600.0 * s, oy)));
        let svg_sky = g.linear(0.0, 0.0, 0.0, 900.0, &[(0.0, hex(0x1a1433, 1.0)), (0.48, hex(0xad4e87, 1.0)), (0.74, hex(0xffb27d, 1.0)), (1.0, hex(0x253a4a, 1.0))])?;
        rt.FillRectangle(&rect(0.0, 0.0, 1600.0, 900.0), &svg_sky);
        let svg_glow = g.radial(1125.0, 340.0, 224.0, 224.0, &[(0.0, hex(0xff9a9d, 0.23)), (0.75, hex(0xff9a9d, 0.2)), (1.0, hex(0xff9a9d, 0.0))])?;
        rt.FillEllipse(&ellipse(1125.0, 340.0, 224.0, 224.0), &svg_glow);
        let svg_sun = g.linear(1035.0, 190.0, 1215.0, 490.0, &[(0.0, hex(0xffe9ab, 1.0)), (0.58, hex(0xff9a83, 1.0)), (1.0, hex(0xf4569e, 1.0))])?;
        rt.FillEllipse(&ellipse(1125.0, 340.0, 150.0, 150.0), &svg_sun);
        let block = g.solid(hex(0x4d285a, 0.37));
        rt.FillRectangle(&rect(0.0, 520.0, 1600.0, 380.0), block);
        rt.FillGeometry(&g.svg_path(SKYLINE)?, g.solid(hex(0x4d285a, 0.37)), None);
        let sea = g.linear(0.0, 602.0, 0.0, 900.0, &[(0.0, hex(0xf58e96, 0.48)), (0.18, hex(0x244457, 1.0)), (1.0, hex(0x061522, 1.0))])?;
        rt.FillGeometry(&g.svg_path(SEA)?, &sea, None);
        for wave in WAVES {
            rt.DrawGeometry(&g.svg_path(wave)?, g.solid(hex(0xffd5c1, 0.21)), 2.0, None);
        }
        rt.FillGeometry(&g.svg_path(SEA_DARK)?, g.solid(hex(0x071322, 0.65)), None);
        rt.SetTransform(&IDENTITY);
        rt.PopLayer();

        // The halo's bands (`.sun-halo:after`), seen through the landscape.
        let band_brush = g.solid(rgba(56, 28, 76, 0.17 * 0.64 * 0.5));
        let mut y = hy - halo / 2.0;
        while y < hy + halo / 2.0 {
            let dy = (y - hy).abs();
            let half = (halo * halo / 4.0 - dy * dy).max(0.0).sqrt();
            rt.FillRectangle(&rect(hx - half, y + 0.104 * halo / 1.6, half * 2.0, 0.017 * halo), band_brush);
            y += 0.165 * halo;
        }

        // .city-silhouette
        let (cx, cy, cw, ch) = (0.0, 0.52 * h, 0.65 * w, 0.25 * h);
        let mut city: Vec<(f32, f32)> = CITY.iter().map(|&(px, py)| (cx + px / 100.0 * cw, cy + py / 100.0 * ch)).collect();
        city.extend([(cx + cw, cy + ch), (cx, cy + ch)]);
        let city_brush = g.linear(0.0, cy, 0.0, cy + ch, &[(0.0, rgba(14, 14, 30, 0.2 * 0.7)), (1.0, rgba(7, 10, 20, 0.95 * 0.7))])?;
        rt.FillGeometry(&g.path(&[(&city, true, false)])?, &city_brush, None);

        // .ocean, with its lines.
        let (oy0, oh) = (0.69 * h, 0.31 * h);
        let ocean: Vec<(f32, f32)> = OCEAN.iter().map(|&(px, py)| (px / 100.0 * w, oy0 + py / 100.0 * oh)).collect();
        let ocean_shape = g.path(&[(&ocean, true, false)])?;
        let ocean_brush = g.linear(0.0, oy0, 0.0, h, &[(0.0, rgba(255, 170, 155, 0.25)), (0.28, rgba(25, 51, 70, 0.86)), (1.0, hex(0x061421, 1.0))])?;
        rt.FillGeometry(&ocean_shape, &ocean_brush, None);
        let mask_params = D2D1_LAYER_PARAMETERS {
            contentBounds: rect(0.0, oy0, w, oh),
            geometricMask: ManuallyDrop::new(Some(ocean_shape.clone().into())),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: IDENTITY,
            opacity: 0.48,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        let ocean_layer = rt.CreateLayer(None)?;
        rt.PushLayer(&mask_params, &ocean_layer);
        let line = g.solid(rgba(255, 211, 183, 0.22));
        let tilt = (3.0f32).to_radians().tan();
        let mut y = oy0;
        while y < h + w * tilt {
            rt.DrawLine(pt(0.0, y), pt(w, y - w * tilt), line, 1.0, None);
            y += 9.0;
        }
        rt.PopLayer();
        ManuallyDrop::into_inner(mask_params.geometricMask);

        // The palms.
        palm(g, rt, -0.01 * w, 0.14 * h, clamp(165.0, 0.21 * w, 305.0), 0.70 * h, 0.68, false)?;
        let right_w = clamp(120.0, 0.14 * w, 205.0);
        palm(g, rt, w - 0.01 * w - right_w, 0.34 * h, right_w, 0.54 * h, 0.43, true)?;

        // .menu-world:before — dark on the left, where the menu is, and below.
        let left = g.linear(0.0, 0.0, w, 0.0, &[(0.0, rgba(8, 7, 18, 0.79)), (0.26, rgba(9, 7, 19, 0.58)), (0.57, rgba(11, 7, 20, 0.08)), (1.0, rgba(7, 8, 18, 0.02))])?;
        rt.FillRectangle(&rect(0.0, 0.0, w, h), &left);
        let below = g.linear(0.0, h, 0.0, h * 0.58, &[(0.0, rgba(5, 8, 17, 0.72)), (1.0, rgba(5, 8, 17, 0.0))])?;
        rt.FillRectangle(&rect(0.0, h * 0.58, w, h * 0.42), &below);
        // .menu-world:after — the vignette.
        let (vx, vy) = (0.68 * w, 0.47 * h);
        let (rx, ry) = (0.68 * w * 1.414, 0.53 * h * 1.414);
        let vignette = g.radial(vx, vy, rx, ry, &[(0.0, rgba(6, 7, 17, 0.0)), (0.10, rgba(6, 7, 17, 0.0)), (0.34, rgba(6, 7, 17, 0.06)), (1.0, rgba(5, 5, 14, 0.46))])?;
        rt.FillRectangle(&rect(0.0, 0.0, w, h), &vignette);
    }
    Ok(())
}

/// A palm of the design in the box `(x, y, w, h)` (`xMidYMid meet`).
#[allow(clippy::too_many_arguments)]
fn palm(g: &Gfx, rt: &ID2D1RenderTarget, x: f32, y: f32, w: f32, h: f32, alpha: f32, mirrored: bool) -> Result<()> {
    let k = (w / 280.0).min(h / 600.0);
    let (ox, oy) = (x + (w - 280.0 * k) / 2.0, y + (h - 600.0 * k) / 2.0);
    let place = if mirrored { scale(-k, k) * translate(ox + 280.0 * k, oy) } else { scale(k, k) * translate(ox, oy) };
    let props = D2D1_STROKE_STYLE_PROPERTIES {
        startCap: D2D1_CAP_STYLE_ROUND,
        endCap: D2D1_CAP_STYLE_ROUND,
        dashCap: D2D1_CAP_STYLE_ROUND,
        lineJoin: D2D1_LINE_JOIN_ROUND,
        miterLimit: 4.0,
        dashStyle: D2D1_DASH_STYLE_SOLID,
        dashOffset: 0.0,
    };
    // SAFETY: drawing between BeginDraw and EndDraw.
    unsafe {
        let round = g.d2d.CreateStrokeStyle(&props, None)?;
        rt.SetTransform(&(translate(0.0, 12.0 / k) * place));
        rt.DrawGeometry(&g.svg_path(PALM_TRUNK)?, g.solid(rgba(3, 5, 12, 0.2 * alpha)), 22.0, &round);
        rt.SetTransform(&place);
        let c = hex(0x080b18, alpha);
        rt.DrawGeometry(&g.svg_path(PALM_TRUNK)?, g.solid(c), 20.0, &round);
        rt.FillGeometry(&g.svg_path(PALM_FRONDS)?, g.solid(c), None);
        rt.SetTransform(&IDENTITY);
    }
    Ok(())
}

/// The intro over its dark water, at `t` seconds since it began (`None`: not
/// begun, the water at rest).
pub struct Intro {
    streaks: Vec<(f32, f32, f32, f32, f32)>,
}

/// The intro's moments (seconds since the click).
pub const RISE_AT: f32 = 1.13;
pub const RISE_FOR: f32 = 4.85;
pub const FADE_AT: f32 = 8.25;
pub const MENU_AT: f32 = 9.55;
pub const MENU_FOR: f32 = 2.55;

impl Intro {
    pub fn new() -> Self {
        // A fixed scatter of streaks on the water: x, y (0..1 of the water),
        // length, speed, phase.
        let mut seed = 0x9e37_79b9u32;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed % 10_000) as f32 / 10_000.0
        };
        let streaks = (0..90).map(|_| (next(), next(), 0.03 + next() * 0.16, 0.2 + next() * 0.9, next() * std::f32::consts::TAU)).collect();
        Self { streaks }
    }

    /// How bright the light is (the design's `activity`).
    pub fn activity(t: Option<f32>) -> f32 {
        match t {
            None => 0.035,
            Some(t) if t < RISE_AT => 0.035,
            Some(t) => {
                let p = ((t - RISE_AT) / 4.65).clamp(0.0, 1.0);
                0.035 + 0.965 * (1.0 - (1.0 - p).powi(3))
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    pub fn draw(&self, g: &Gfx, rt: &ID2D1RenderTarget, mark: &Mark, t: Option<f32>, clock: f32, reduced: bool) -> Result<()> {
        let (w, h) = (g.w, g.h);
        let water = 0.58 * h;
        let v = Self::activity(t);
        // Everything but the water fades out from FADE_AT.
        let shown = t.map_or(1.0, |t| 1.0 - ((t - FADE_AT) / 1.25).clamp(0.0, 1.0));
        // SAFETY: drawing between BeginDraw and EndDraw.
        unsafe {
            let (rx, ry) = (0.5 * w * 1.414, 0.58 * h * 1.414);
            let bg = g.radial(0.5 * w, water, rx, ry, &[(0.0, hex(0x0d101b, 1.0)), (0.6, hex(0x030309, 1.0)), (1.0, hex(0x010106, 1.0))])?;
            rt.FillRectangle(&rect(0.0, 0.0, w, h), &bg);
            // The water: darker, with moving streaks and a pool of light.
            let deep = g.linear(0.0, water, 0.0, h, &[(0.0, rgba(3, 4, 12, 0.55)), (1.0, rgba(1, 2, 6, 0.85))])?;
            rt.FillRectangle(&rect(0.0, water, w, h - water), &deep);
            let streak = g.solid(rgba(150, 70, 160, 1.0));
            for &(sx, sy, len, speed, phase) in &self.streaks {
                let y = water + 4.0 + sy * sy * (h - water - 8.0);
                let x = ((sx + clock * speed * 0.004).fract()) * (w + 400.0) - 200.0;
                let shimmer = 0.5 + 0.5 * (clock * speed + phase).sin();
                let a = (0.025 + 0.05 * shimmer) * (0.3 + 0.7 * v) * (1.0 - sy * 0.5);
                streak.SetOpacity(a);
                rt.FillEllipse(&ellipse(x, y, len * w * (0.5 + sy), 0.7 + sy * 1.2), streak);
            }
            streak.SetOpacity(1.0);
            let pool = g.radial(0.5 * w, water, 0.19 * w, 0.14 * h, &[(0.0, rgba(140, 70, 125, 0.19 * v)), (1.0, rgba(140, 70, 125, 0.0))])?;
            rt.FillEllipse(&ellipse(0.5 * w, water, 0.19 * w, 0.14 * h), &pool);
            let band = g.linear(0.0, water - 0.02 * h, 0.0, water + 0.02 * h, &[(0.0, rgba(20, 9, 23, 0.0)), (0.5, rgba(80, 34, 90, 0.18 + 0.36 * v)), (1.0, rgba(20, 9, 23, 0.0))])?;
            rt.FillRectangle(&rect(0.0, water - 0.02 * h, w, 0.04 * h), &band);

            // The light from above (`.light-cone`, `.light-core`).
            let light = (0.035 + v * 0.63) * shown;
            let cone_w = (0.94 * w).min(960.0);
            let cone = g.radial(0.5 * w, -0.05 * h, 0.42 * cone_w * 1.2, 1.08 * 0.91 * h, &[(0.0, rgba(255, 239, 226, 0.145 * light)), (0.35, rgba(255, 213, 218, 0.085 * light)), (0.68, rgba(204, 143, 255, 0.035 * light)), (1.0, rgba(204, 143, 255, 0.0))])?;
            rt.FillRectangle(&rect(0.0, 0.0, w, h), &cone);
            for (spread, a) in [(1.0, 0.05), (0.8, 0.04), (0.6, 0.035)] {
                let top_half = 0.05 * cone_w * spread;
                let bottom_half = 0.34 * cone_w * spread;
                let beam = g.linear(0.0, -0.05 * h, 0.0, 0.86 * h, &[(0.0, rgba(255, 239, 226, a * light)), (0.48, rgba(255, 179, 198, a * 0.5 * light)), (1.0, rgba(255, 179, 198, 0.0))])?;
                let trapezoid = [(0.5 * w - top_half, -0.05 * h), (0.5 * w + top_half, -0.05 * h), (0.5 * w + bottom_half, 0.86 * h), (0.5 * w - bottom_half, 0.86 * h)];
                rt.FillGeometry(&g.path(&[(&trapezoid, true, false)])?, &beam, None);
            }
            let core_w = (0.76 * w).min(780.0);
            let core_h = clamp(118.0, 0.23 * h, 220.0);
            let core_a = (0.018 + v * 0.49) * shown;
            let core = g.radial(0.5 * w, water - 0.02 * core_h, core_w / 2.0, core_h / 2.0, &[(0.0, rgba(255, 178, 190, 0.17 * core_a)), (0.26, rgba(255, 181, 173, 0.105 * core_a)), (0.54, rgba(164, 117, 244, 0.045 * core_a)), (0.76, rgba(164, 117, 244, 0.0))])?;
            rt.FillEllipse(&ellipse(0.5 * w, water - 0.02 * core_h, core_w / 2.0, core_h / 2.0), &core);

            if let Some(t) = t {
                let mark_w = (540.0f32).min(0.62 * w).min(0.62 * h);
                let mark_h = mark_w * MARK_H / MARK_W;
                let submerge = clamp(13.0, 0.032 * h, 26.0);
                // The glow on the water, breathing, from 2 s.
                if t > 2.0 {
                    let p = ((t - 2.0) / 5.2).rem_euclid(2.0);
                    let p = if p > 1.0 { 2.0 - p } else { p };
                    let p = 0.5 - 0.5 * (std::f32::consts::PI * p).cos();
                    let (gw, gh) = ((0.74 * w).min(900.0) * (1.0 + 0.26 * p), 0.19 * h * (1.0 - 0.28 * p));
                    let ga = (1.0 - 0.44 * p) * shown;
                    let glow = g.radial(0.5 * w, water - 0.4 * gh + gh / 2.0, gw / 2.0, gh / 2.0, &[(0.0, rgba(255, 93, 158, 0.18 * ga)), (0.28, rgba(150, 85, 255, 0.095 * ga)), (0.44, rgba(255, 177, 132, 0.055 * ga)), (0.72, rgba(255, 177, 132, 0.0))])?;
                    rt.FillEllipse(&ellipse(0.5 * w, water - 0.4 * gh + gh / 2.0, gw / 2.0, gh / 2.0), &glow);
                }
                // The reflection, from 2.05 s.
                if t > RISE_AT + 0.92 {
                    let p = ((t - RISE_AT - 0.92) / 2.9).clamp(0.0, 1.0);
                    let a = if p < 0.55 { 0.82 * p / 0.55 } else { 0.82 - 0.14 * (p - 0.55) / 0.45 };
                    let ripple = if reduced { 0.0 } else { 7.0 };
                    mark.reflection(g, rt, 0.5 * w - mark_w / 2.0, water, mark_w, mark_h, clock, a * 0.73 * shown, ripple, &[(0.0, 0.76), (0.36, 0.49), (0.70, 0.22), (1.0, 0.0)]);
                }
                // The mark rising out of the water: only what is above it shows.
                if t > RISE_AT {
                    let p = ((t - RISE_AT) / RISE_FOR).clamp(0.0, 1.0);
                    let (dy, k, a) = rise(p, h);
                    let x = 0.5 * w - mark_w * k / 2.0;
                    let y = water + submerge - mark_h + dy + mark_h * (1.0 - k) / 2.0;
                    rt.PushAxisAlignedClip(&rect(0.0, 0.0, w, water), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                    let shadow = g.radial(0.5 * w, y + mark_h * k * 0.55, mark_w * 0.62, mark_h * 0.62, &[(0.0, rgba(255, 78, 155, 0.14 * a * shown)), (1.0, rgba(255, 78, 155, 0.0))])?;
                    rt.FillEllipse(&ellipse(0.5 * w, y + mark_h * k * 0.55, mark_w * 0.62, mark_h * 0.62), &shadow);
                    mark.draw(g, rt, x, y, mark_w * k, true, a * shown, false);
                    rt.PopAxisAlignedClip();
                }
                // Rings on the water, from 2.5 s, every 4.8 s, three of them.
                if !reduced {
                    for delay in [1.45f32, 2.1, 2.8] {
                        let since = t - 1.05 - delay;
                        if since < 0.0 {
                            continue;
                        }
                        let p = (since / 4.8).fract();
                        let e = 1.0 - (1.0 - p).powi(2);
                        let (sx, sy) = (0.12 + (9.4 - 0.12) * e, 0.34 + (4.1 - 0.34) * e);
                        let a = if p < 0.1 { 0.5 * p / 0.1 } else { 0.5 * (1.0 - (p - 0.1) / 0.9) };
                        let (rw, rh) = (0.10 * w * sx / 2.0, 0.04 * h * sy / 2.0);
                        rt.DrawEllipse(&ellipse(0.5 * w, water, rw, rh), g.solid(rgba(255, 185, 211, 0.48 * a * shown)), 1.0, None);
                    }
                }
            }

            // The vignette.
            let vig = g.radial(0.5 * w, 0.48 * h, 0.5 * w * 1.414, 0.52 * h * 1.414, &[(0.0, rgba(0, 0, 0, 0.0)), (0.05, rgba(0, 0, 0, 0.0)), (0.48, rgba(0, 0, 0, 0.12)), (1.0, rgba(0, 0, 0, 0.82))])?;
            rt.FillRectangle(&rect(0.0, 0.0, w, h), &vig);
            let top = g.linear(0.0, 0.0, 0.0, h, &[(0.0, rgba(0, 0, 0, 0.45)), (0.36, rgba(0, 0, 0, 0.0)), (1.0, rgba(0, 0, 0, 0.24))])?;
            rt.FillRectangle(&rect(0.0, 0.0, w, h), &top);
        }
        Ok(())
    }
}

/// The rise (`object-rise`, 4.85 s): offset, scale and opacity at `p` (0..1).
fn rise(p: f32, h: f32) -> (f32, f32, f32) {
    let ease = |x: f32| 1.0 - (1.0 - x).powi(3);
    let vh = h / 100.0;
    let keys = [(0.0, 100.0 * vh, 0.82), (0.65, -1.7 * vh, 1.018), (0.79, 0.55 * vh, 0.996), (0.91, -0.18 * vh, 1.003), (1.0, 0.0, 1.0)];
    let mut out = (0.0, 1.0);
    for pair in keys.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if p <= b.0 {
            let k = ease(((p - a.0) / (b.0 - a.0)).clamp(0.0, 1.0));
            out = (a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k);
            break;
        }
    }
    let alpha = (p / 0.38).clamp(0.0, 1.0);
    (out.0, out.1, alpha)
}
