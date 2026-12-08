//! The look of the boxes the engine draws over the picture (the stats panel,
//! the explainer, the start's notice, the F1 settings menu and the frame-rate
//! line), after GALIFORNIA's menus ("AI · Galifornia"): a dusk-violet ground, a
//! pink-to-orange edge, smooth letters, numbers in aqua, graphs with their
//! names, values and scales.
//!
//! The boxes keep their sizes: a letter's cell is still 6 x 9 dots and the
//! rim the same, a dot being `scale` pixels, so where a box goes and how much
//! of it is copied does not change. Only what is painted in it does. The
//! boxes are copied over the picture (no blending), so each one is painted
//! whole here, ground and all.
//!
//! The letters are DejaVu Sans Mono, drawn ahead for scales 1 to 4
//! (`estilo_letras.bin`: printable ASCII, a cell 6 x 12 dots of coverage
//! each, the room under the 9 for descenders). DejaVu: "Copyright (c) 2003
//! by Bitstream, Inc. All Rights Reserved. Bitstream Vera is a trademark of
//! Bitstream, Inc. DejaVu changes are in public domain." Bitstream Vera
//! licence: free to reproduce and distribute, with this notice.

/// A letter's cell in dots, as the boxes measure.
pub(super) const CELL: (u32, u32) = (6, 9);
/// The drawn cell's height in dots: the room under the cell for descenders.
const DRAWN: u32 = 12;
const LETTERS: &[u8] = include_bytes!("estilo_letras.bin");

/// The pixels of a swap chain the boxes are copied onto.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Formato {
    Rgba8,
    Bgra8,
    Rgb10a2,
    Rgba16f,
}

impl Formato {
    pub(super) fn bytes(self) -> usize {
        match self {
            Formato::Rgba16f => 8,
            _ => 4,
        }
    }
}

/// A graph under the lines: its samples (0 to 1 of its scale, oldest first),
/// its name and value, its colour, and a line across it at a value.
pub(super) struct Grafica<'a> {
    pub muestras: &'a [f32],
    pub nombre: &'a str,
    pub valor: String,
    pub escala: &'a str,
    pub color: u32,
    pub referencia: Option<(f32, &'a str)>,
}

/// A box as it is laid out in dots.
pub(super) struct Caja<'a> {
    pub lineas: &'a [String],
    /// The box's letters a line, and its lines.
    pub columnas: u32,
    pub filas: u32,
    /// The rim around the text, in dots.
    pub borde: u32,
    pub graficas: &'a [Grafica<'a>],
    /// A graph's height and the gap under it, in dots.
    pub alto_grafica: u32,
    pub hueco_grafica: u32,
    /// The part that is copied (letters, lines): the edges are drawn around it.
    pub visible: (u32, u32),
    /// The first line is a title.
    pub titulo: bool,
    /// A line beginning with `>` is the one picked (the settings menu).
    pub menu: bool,
}

/// The box's size in pixels.
pub(super) fn tamano(c: &Caja, escala: u32) -> (u32, u32) {
    let w = c.columnas * CELL.0 + 2 * c.borde;
    let h = c.filas * CELL.1 + c.graficas.len() as u32 * (c.alto_grafica + c.hueco_grafica) + 2 * c.borde;
    (w * escala, h * escala)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rgb(f32, f32, f32);

fn hex(rgb: u32) -> Rgb {
    Rgb(((rgb >> 16) & 0xFF) as f32 / 255.0, ((rgb >> 8) & 0xFF) as f32 / 255.0, (rgb & 0xFF) as f32 / 255.0)
}

fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let k = k.clamp(0.0, 1.0);
    Rgb(a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k)
}

const FONDO_ARRIBA: u32 = 0x1d1634;
const FONDO_ABAJO: u32 = 0x0b0a17;
const PAPEL: u32 = 0xfff1ec;
const ROSA: u32 = 0xff4e9b;
const NARANJA: u32 = 0xffad75;
const AGUA: u32 = 0x77e1dc;
const ETIQUETA: u32 = 0xe7c9d6;

/// The picture being painted, in sRGB 0..1.
struct Lienzo {
    w: u32,
    h: u32,
    px: Vec<Rgb>,
}

impl Lienzo {
    fn put(&mut self, x: u32, y: u32, c: Rgb, a: f32) {
        if x < self.w && y < self.h && a > 0.0 {
            let p = &mut self.px[(y * self.w + x) as usize];
            *p = mix(*p, c, a);
        }
    }

    fn rect(&mut self, x: u32, y: u32, w: u32, h: u32, c: Rgb, a: f32) {
        for yy in y..(y + h).min(self.h) {
            for xx in x..(x + w).min(self.w) {
                self.put(xx, yy, c, a);
            }
        }
    }
}

/// A letter's coverage at scale `s`, `(x, y)` in its drawn cell.
fn cobertura(ch: u8, s: u32, x: u32, y: u32) -> f32 {
    // Scales past 4 take scale 4's letters, enlarged.
    let base = s.clamp(1, 4);
    let (x, y) = if s > 4 { (x * 4 / s, y * 4 / s) } else { (x, y) };
    let (cw, chh) = (CELL.0 * base, DRAWN * base);
    if x >= cw || y >= chh {
        return 0.0;
    }
    let ch = if (32..127).contains(&ch) { ch } else { b'?' };
    let before: u32 = (1..base).map(|k| 95 * CELL.0 * k * DRAWN * k).sum();
    let at = before + (u32::from(ch - 32) * cw * chh) + y * cw + x;
    LETTERS.get(at as usize).map_or(0.0, |&v| f32::from(v) / 255.0)
}

/// What a letter of a line is: how it is coloured.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Clase {
    Texto,
    Numero,
    Etiqueta,
    Valor,
    Marca,
}

/// The classes of a line's letters: numbers (and their units) in aqua, a
/// word ending in `:` as a label, a menu's `< value >` as a value.
fn clases(line: &str, menu: bool) -> Vec<Clase> {
    let b = line.as_bytes();
    let mut out = vec![Clase::Texto; b.len()];
    // Menu values: from a `<` to the `>` after it.
    if menu {
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'<' && i > 0 {
                if let Some(end) = b[i..].iter().position(|&c| c == b'>') {
                    for c in out.iter_mut().skip(i).take(end + 1) {
                        *c = Clase::Valor;
                    }
                    i += end + 1;
                    continue;
                }
            }
            i += 1;
        }
        if b.first() == Some(&b'>') {
            out[0] = Clase::Marca;
        }
    }
    // Words.
    let mut i = 0;
    let mut after_number = false;
    while i < b.len() {
        if b[i] == b' ' {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && b[i] != b' ' {
            i += 1;
        }
        let word = &line[start..i];
        if out[start] != Clase::Texto {
            after_number = false;
            continue;
        }
        let first = word.as_bytes()[0];
        let numeric = first.is_ascii_digit()
            || ((first == b'-' || first == b'+' || first == b'.' || first == b'x' || first == b'X') && word.len() > 1 && word.as_bytes()[1].is_ascii_digit());
        let bare = word.trim_end_matches([':', ',', ';', '.']);
        let unit = after_number && matches!(bare, "MS" | "GB" | "MB" | "KB" | "US" | "FPS" | "%" | "X" | "MIN" | "S" | "H" | "W");
        let class = if numeric || unit {
            Clase::Numero
        } else if word.ends_with(':') {
            Clase::Etiqueta
        } else {
            Clase::Texto
        };
        after_number = numeric;
        for c in out.iter_mut().take(i).skip(start) {
            *c = class;
        }
    }
    out
}

/// Whether a line is a rule (dashes or equals only).
fn regla(line: &str) -> bool {
    let t = line.trim();
    t.len() >= 3 && t.bytes().all(|c| c == b'-' || c == b'=')
}

/// The box, as rows of `pitch` bytes of `formato`.
pub(super) fn pintar(c: &Caja, escala: u32, formato: Formato, pitch: usize) -> Vec<u8> {
    let s = escala.max(1);
    let (w, h) = tamano(c, s);
    let mut l = Lienzo { w, h, px: vec![hex(FONDO_ABAJO); (w * h) as usize] };
    // The part shown: what the decorations frame.
    let vis_w = ((c.visible.0.min(c.columnas) * CELL.0 + 2 * c.borde) * s).min(w);
    let text_rows = c.visible.1.min(c.filas);
    let vis_h = if c.visible.1 >= c.filas {
        h
    } else {
        ((text_rows * CELL.1 + 2 * c.borde) * s).min(h)
    };

    // The ground: dusk violet, lighter at the top, a little pink on the left.
    let (top, bottom) = (hex(FONDO_ARRIBA), hex(FONDO_ABAJO));
    for y in 0..h {
        let k = y as f32 / vis_h.max(1) as f32;
        let row = mix(top, bottom, k.min(1.0));
        for x in 0..w {
            let glow = (1.0 - x as f32 / (vis_w.max(1) as f32 * 0.55)).max(0.0);
            l.px[(y * w + x) as usize] = mix(row, hex(0x3a1a3f), glow * 0.35);
        }
    }
    // The edge: a hairline round the shown part, and the pink-to-orange bar on the left.
    let hair = (s / 2).max(1);
    let line = hex(0xffebe6);
    l.rect(0, 0, vis_w, hair, line, 0.10);
    l.rect(0, vis_h.saturating_sub(hair), vis_w, hair, line, 0.10);
    l.rect(vis_w.saturating_sub(hair), 0, hair, vis_h, line, 0.10);
    let bar = s.max(2);
    for y in 0..vis_h {
        let k = y as f32 / vis_h.max(1) as f32;
        let colour = mix(hex(ROSA), hex(NARANJA), k);
        for x in 0..bar {
            l.put(x, y, colour, 1.0);
        }
        // A soft glow beside it.
        for x in bar..bar * 4 {
            l.put(x, y, colour, 0.10 * (1.0 - (x - bar) as f32 / (bar * 3) as f32));
        }
    }
    // The top: a line from pink to orange, fading out.
    let reach = (vis_w as f32 * 0.45) as u32;
    for x in 0..reach {
        let k = x as f32 / reach.max(1) as f32;
        l.put(x, 0, mix(hex(ROSA), hex(NARANJA), k), 1.0 - k);
        if hair > 1 {
            l.put(x, 1, mix(hex(ROSA), hex(NARANJA), k), 1.0 - k);
        }
    }

    let (cw, ch) = (CELL.0 * s, CELL.1 * s);
    let left = c.borde * s + s; // past the bar
    let top_y = c.borde * s;
    for (row, text) in c.lineas.iter().enumerate().take(text_rows as usize) {
        let y0 = top_y + row as u32 * ch;
        if regla(text) {
            let from = left + text.find(|ch: char| ch != ' ').unwrap_or(0) as u32 * cw;
            let to = (left + text.trim_end().len() as u32 * cw).min(vis_w.saturating_sub(c.borde * s));
            for x in from..to {
                let k = (x - from) as f32 / (to - from).max(1) as f32;
                l.put(x, y0 + ch / 2, mix(hex(ROSA), hex(NARANJA), k), 0.55 * (1.0 - k * 0.6));
            }
            continue;
        }
        let picked = c.menu && text.starts_with('>');
        if picked {
            // The picked line: a band from pink to nothing.
            let band_w = vis_w.saturating_sub(left);
            for x in 0..band_w {
                let k = x as f32 / band_w.max(1) as f32;
                let a = 0.30 * (1.0 - k).powf(0.8);
                for y in y0.saturating_sub(s)..(y0 + ch).min(h) {
                    l.put(left - s / 2 + x, y, hex(0xff4d9d), a);
                }
            }
        }
        let title = c.titulo && row == 0;
        let classes = clases(text, c.menu);
        for (col, &byte) in text.as_bytes().iter().enumerate() {
            if col as u32 >= c.columnas || byte == b' ' {
                continue;
            }
            let x0 = left + col as u32 * cw;
            let class = classes[col];
            let glyph = if class == Clase::Marca { b'>' } else { byte };
            for gy in 0..DRAWN * s {
                for gx in 0..cw {
                    let mut a = cobertura(glyph, s, gx, gy);
                    if title || class == Clase::Marca {
                        // Bolder: the letter and its neighbour on the left.
                        a = a.max(if gx > 0 { cobertura(glyph, s, gx - 1, gy) } else { 0.0 });
                    }
                    if a <= 0.0 {
                        continue;
                    }
                    let colour = if title {
                        let k = (x0 + gx) as f32 / vis_w.max(1) as f32;
                        mix(hex(0xff78b2), hex(0xffb18b), (k * 1.6).min(1.0))
                    } else {
                        match class {
                            Clase::Numero => hex(AGUA),
                            Clase::Valor => hex(if picked { 0xffffff } else { AGUA }),
                            Clase::Etiqueta => hex(ETIQUETA),
                            Clase::Marca => hex(ROSA),
                            Clase::Texto => hex(if picked { 0xffffff } else { PAPEL }),
                        }
                    };
                    let strength = match class {
                        Clase::Etiqueta => 0.85,
                        Clase::Texto if !picked && !title => 0.92,
                        _ => 1.0,
                    };
                    l.put(x0 + gx, y0 + gy, colour, a * strength);
                }
            }
        }
    }

    // The graphs.
    let gx0 = left;
    let gx1 = (c.borde + c.columnas * CELL.0) * s;
    let gw = gx1.saturating_sub(gx0);
    for (i, g) in c.graficas.iter().enumerate() {
        let y0 = top_y + c.filas * ch + i as u32 * (c.alto_grafica + c.hueco_grafica) * s;
        let gh = c.alto_grafica * s;
        if y0 + gh > vis_h {
            break;
        }
        let colour = hex(g.color);
        // Its ground, and a line every quarter.
        l.rect(gx0, y0, gw, gh, hex(0xffffff), 0.035);
        for q in 1..4 {
            let y = y0 + gh * q / 4;
            for x in (gx0..gx1).step_by((2 * s) as usize) {
                l.put(x, y, hex(0xffffff), 0.07);
            }
        }
        // The samples, the newest on the right, one a dot across.
        let n = g.muestras.len();
        let value_at = |x: u32| -> Option<f32> {
            let from_right = (gx1 - 1 - x) as f32 / s as f32;
            let k = n as f32 - 1.0 - from_right;
            if k < 0.0 || n == 0 {
                return None;
            }
            let (a, b) = (k.floor() as usize, (k.ceil() as usize).min(n - 1));
            let f = k - k.floor();
            Some(g.muestras[a].clamp(0.0, 1.0) * (1.0 - f) + g.muestras[b].clamp(0.0, 1.0) * f)
        };
        let mut prev_top: Option<u32> = None;
        for x in gx0..gx1 {
            let Some(v) = value_at(x) else { continue };
            let top = y0 + gh - 1 - ((gh - 1) as f32 * v).round() as u32;
            for y in top..y0 + gh {
                let k = (y - top) as f32 / gh as f32;
                l.put(x, y, colour, 0.42 - 0.30 * k);
            }
            // The curve: joined to the one before, two pixels thick at scale 2.
            let (a, b) = match prev_top {
                Some(p) => (p.min(top), p.max(top)),
                None => (top, top),
            };
            for y in a..=b {
                for t in 0..(s.max(1)) {
                    l.put(x, y + t, colour, 1.0);
                }
            }
            prev_top = Some(top);
        }
        // The line at a value (30 FPS), with its figure.
        if let Some((at, label)) = g.referencia {
            let y = y0 + gh - 1 - ((gh - 1) as f32 * at.clamp(0.0, 1.0)).round() as u32;
            for x in (gx0..gx1).step_by(s as usize) {
                if (x / (3 * s)) % 2 == 0 {
                    l.put(x, y, hex(0xffffff), 0.35);
                }
            }
            // At the right, on the line (the scale's place: a graph with a line has no scale).
            let lw = (label.len() as u32 + 1) * cw;
            l.rect(gx1.saturating_sub(lw), y.saturating_sub(ch / 2), lw, ch, hex(FONDO_ABAJO), 0.70);
            texto(&mut l, label, gx1.saturating_sub(lw - cw / 2), y.saturating_sub(ch / 2), s, hex(0xffffff), 0.70, false);
        }
        // Its name and value at the top left, its scale at the right.
        let name_len = (g.nombre.len() + 2 + g.valor.len()) as u32;
        let pad = s;
        l.rect(gx0, y0, (name_len + 1) * cw, ch + 2 * pad, hex(FONDO_ABAJO), 0.70);
        texto(&mut l, g.nombre, gx0 + cw / 2, y0 + pad, s, hex(ETIQUETA), 0.95, false);
        texto(&mut l, &g.valor, gx0 + cw / 2 + (g.nombre.len() as u32 + 2) * cw, y0 + pad, s, colour, 1.0, true);
        if !g.escala.is_empty() && g.referencia.is_none() {
            let sw = g.escala.len() as u32 * cw;
            texto(&mut l, g.escala, gx1.saturating_sub(sw + cw / 2), y0 + pad, s, hex(0xffffff), 0.45, false);
        }
    }

    encode(&l, formato, pitch)
}

/// One line of text at `(x, y)` in pixels.
#[allow(clippy::too_many_arguments)]
fn texto(l: &mut Lienzo, s_: &str, x: u32, y: u32, s: u32, colour: Rgb, alpha: f32, bold: bool) {
    let cw = CELL.0 * s;
    for (i, &b) in s_.as_bytes().iter().enumerate() {
        if b == b' ' {
            continue;
        }
        let x0 = x + i as u32 * cw;
        for gy in 0..DRAWN * s {
            for gx in 0..cw {
                let mut a = cobertura(b, s, gx, gy);
                if bold {
                    a = a.max(if gx > 0 { cobertura(b, s, gx - 1, gy) } else { 0.0 });
                }
                l.put(x0 + gx, y + gy, colour, a * alpha);
            }
        }
    }
}

fn half(v: f32) -> u16 {
    // f32 to f16 for values 0..4 (no subnormals needed at these sizes).
    if v <= 0.0 {
        return 0;
    }
    let bits = v.to_bits();
    let exp = ((bits >> 23) & 0xFF) as i32 - 127 + 15;
    if exp <= 0 {
        return 0;
    }
    let mant = (bits >> 13) & 0x3FF;
    ((exp as u32) << 10 | mant) as u16
}

fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn encode(l: &Lienzo, formato: Formato, pitch: usize) -> Vec<u8> {
    let bytes = formato.bytes();
    let mut out = vec![0u8; pitch * l.h as usize];
    for y in 0..l.h {
        let row = pitch * y as usize;
        for x in 0..l.w {
            let Rgb(r, g, b) = l.px[(y * l.w + x) as usize];
            let at = row + x as usize * bytes;
            let q = |v: f32, max: f32| (v.clamp(0.0, 1.0) * max).round() as u32;
            match formato {
                Formato::Rgba8 => out[at..at + 4].copy_from_slice(&[q(r, 255.0) as u8, q(g, 255.0) as u8, q(b, 255.0) as u8, 255]),
                Formato::Bgra8 => out[at..at + 4].copy_from_slice(&[q(b, 255.0) as u8, q(g, 255.0) as u8, q(r, 255.0) as u8, 255]),
                Formato::Rgb10a2 => {
                    let v = q(r, 1023.0) | q(g, 1023.0) << 10 | q(b, 1023.0) << 20 | 3 << 30;
                    out[at..at + 4].copy_from_slice(&v.to_le_bytes());
                }
                Formato::Rgba16f => {
                    for (i, v) in [linear(r), linear(g), linear(b), 1.0].into_iter().enumerate() {
                        out[at + 2 * i..at + 2 * i + 2].copy_from_slice(&half(v).to_le_bytes());
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_all_there() {
        let want: u32 = (1..=4).map(|k| 95 * CELL.0 * k * DRAWN * k).sum();
        assert_eq!(LETTERS.len() as u32, want);
        // An `A` has ink, a space none.
        assert!((0..CELL.0 * 2).any(|x| (0..DRAWN * 2).any(|y| cobertura(b'A', 2, x, y) > 0.5)));
        assert!((0..CELL.0 * 2).all(|x| (0..DRAWN * 2).all(|y| cobertura(b' ', 2, x, y) == 0.0)));
    }

    #[test]
    fn numbers_and_units_are_told_apart() {
        let c = clases("FPS 23.4  FRAME 42.7 MS", false);
        assert_eq!(c[0], Clase::Texto);
        assert_eq!(c[4], Clase::Numero);
        assert_eq!(c[21], Clase::Numero); // MS after a number
        let m = clases(">  FULLSCREEN   < ON >", true);
        assert_eq!(m[0], Clase::Marca);
        assert_eq!(m[17], Clase::Valor);
    }

    #[test]
    fn a_box_keeps_its_size_and_formats() {
        let lines = vec!["TITLE".to_string(), "FPS 20.0".to_string()];
        for f in [Formato::Rgba8, Formato::Bgra8, Formato::Rgb10a2, Formato::Rgba16f] {
            let c = Caja { lineas: &lines, columnas: 40, filas: 2, borde: 3, graficas: &[], alto_grafica: 16, hueco_grafica: 3, visible: (40, 2), titulo: true, menu: false };
            let (w, h) = tamano(&c, 2);
            assert_eq!((w, h), ((40 * 6 + 6) * 2, (2 * 9 + 6) * 2));
            let pitch = (w as usize * f.bytes()).next_multiple_of(256);
            assert_eq!(pintar(&c, 2, f, pitch).len(), pitch * h as usize);
        }
    }
}
