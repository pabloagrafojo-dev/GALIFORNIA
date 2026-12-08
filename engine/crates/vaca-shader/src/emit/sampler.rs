//! Immediate samplers: the console's four sampler words (the GPU's public
//! `SQ_IMG_SAMP_WORD0-3` layout) as a D3D12 static sampler.
//!
//! Word 0: address modes x, y, z (bits 0-8, 3 each), log2 of the maximum
//! anisotropy (9-11), comparison function (12-14), reduction (29-30: 0
//! filtering, 1 minimum, 2 maximum). Word 1: minimum and maximum LOD
//! (0-11, 12-23, unsigned 4.8). Word 2: LOD bias (0-13, signed 5.8),
//! magnification and minification filters (20-21, 22-23: point, linear,
//! anisotropic point, anisotropic linear), mip filter (26-27: none, point,
//! linear). Word 3: border colour (30-31: transparent black, opaque black,
//! opaque white, custom).
//!
//! Comparison is the sampling instruction's, not the sampler's: the console
//! encodes a comparison function in every sampler (D3D's default, less or
//! equal, when unused).

/// A static sampler in D3D12 terms; the integers are the `D3D12_FILTER`,
/// `D3D12_TEXTURE_ADDRESS_MODE`, `D3D12_COMPARISON_FUNC` and
/// `D3D12_STATIC_BORDER_COLOR` values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaticSampler {
    pub filter: u32,
    /// U, V, W.
    pub address: [u32; 3],
    pub mip_lod_bias: f32,
    pub max_anisotropy: u32,
    pub comparison: u32,
    pub border: u32,
    pub min_lod: f32,
    pub max_lod: f32,
}

// The floats come from fixed-point fields: never NaN.
impl Eq for StaticSampler {}

impl StaticSampler {
    /// The filter supported by the host device. Anisotropic point-mip
    /// filtering is optional (`D3D12_OPTIONS19`); older devices retain the
    /// previous linear-mip approximation. Comparison/min/max reduction
    /// bits and the sampler's LOD bounds are unchanged. With
    /// `VACA_ANISO_STATIC=1` the filter is the one [`host_anisotropy`]
    /// gives ([`host_anisotropy_static`]).
    pub fn filter_for_host(&self, aniso_point_mip_supported: bool) -> u32 {
        let filter = if host_anisotropy_static() {
            host_anisotropy(self.filter, self.address, self.max_anisotropy).0
        } else {
            self.filter
        };
        if !aniso_point_mip_supported && filter & !0x180 == 0x54 {
            filter | 1
        } else {
            filter
        }
    }

    /// The maximum anisotropy the host filters with: the title's, or with
    /// `VACA_ANISO_STATIC=1` the one [`host_anisotropy`] gives.
    pub fn max_anisotropy_for_host(&self) -> u32 {
        if host_anisotropy_static() {
            host_anisotropy(self.filter, self.address, self.max_anisotropy).1.clamp(1, 16)
        } else {
            self.max_anisotropy
        }
    }

    /// The mip LOD bias clamped to D3D12's `[-16.0, 15.99]` static-sampler
    /// range (`D3D12_MIP_LOD_BIAS_MIN..=D3D12_MIP_LOD_BIAS_MAX`). The
    /// hardware's signed 14-bit 6.8 field spans `[-32.0, +31.996]`, which
    /// `D3D12SerializeVersionedRootSignature` rejects when left unclamped.
    pub fn mip_lod_bias_for_host(&self) -> f32 {
        if self.mip_lod_bias.is_nan() {
            0.0
        } else {
            self.mip_lod_bias.clamp(-16.0, 15.99)
        }
    }

    /// Decodes the four sampler words.
    pub fn from_words(w: [u32; 4]) -> Self {
        let bits = |word: u32, at: u32, n: u32| word >> at & ((1 << n) - 1);
        // wrap, mirror, clamp, mirror once; the half-border modes have no
        // D3D form and become their nearest.
        let address = |m: u32| [1, 2, 3, 5, 3, 5, 4, 5][m as usize];
        let (mag, min, mip) = (bits(w[2], 20, 2), bits(w[2], 22, 2), bits(w[2], 26, 2));
        let reduction = match bits(w[0], 29, 2) {
            1 => 2,
            2 => 3,
            _ => 0,
        };
        let filter = if mag >= 2 || min >= 2 {
            0x54 | u32::from(mip == 2) | reduction << 7
        } else {
            (min & 1) << 4 | (mag & 1) << 2 | u32::from(mip == 2) | reduction << 7
        };
        let lod = |v: u32| v as f32 / 256.0;
        // Without a mip filter the base level is sampled.
        let (min_lod, max_lod) = if mip == 0 {
            (0.0, 0.0)
        } else {
            (lod(bits(w[1], 0, 12)), lod(bits(w[1], 12, 12)))
        };
        StaticSampler {
            filter,
            address: [0, 3, 6].map(|at| address(bits(w[0], at, 3))),
            mip_lod_bias: ((bits(w[2], 0, 14) << 18) as i32 >> 18) as f32 / 256.0,
            max_anisotropy: 1 << bits(w[0], 9, 3).min(4),
            comparison: bits(w[0], 12, 3) + 1,
            // shortcut: a custom border colour (type 3, a table entry) becomes
            // transparent black; upgrade when a title uses one.
            border: bits(w[3], 30, 2) % 3,
            min_lod,
            max_lod,
        }
    }
}

/// The anisotropy the host filters with where the title's is not kept
/// (`VACA_ANISO=<n>[,all]`, `n` from 2 to 16, at most 16): the samplers the
/// title made anisotropic filter with `n` at least; with `,all` its plain
/// trilinear ones that repeat both ways (wrap or mirror: the world's tiled
/// materials) become anisotropic with `n` too. Clamped ones (screen-space
/// reads, look-up tables), point and bilinear ones, and comparison and
/// minimum/maximum samplers stay as the title made them. Unset, 0 or 1: the
/// title's own, as before.
///
/// The title asks 2x to 8x of its anisotropic samplers, 4x of most (the
/// static samplers of the cache's list, 2-dic: `55 1 1 1 0 4`, wrap 4x), and
/// plain trilinear of many (`15 1 1 1 ...`): surfaces seen at a slant (the
/// road ahead, pavements, walls along a street) take mip levels made for a
/// much smaller texture on the screen and look blurred. The PC's card does
/// 16x for little. Read once: the samplers are made as the title makes them
/// (those of its view heaps; the static ones of shader code only with
/// [`host_anisotropy_static`]).
pub fn host_anisotropy_asked() -> Option<(u32, bool)> {
    static ASKED: std::sync::OnceLock<Option<(u32, bool)>> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| parse_anisotropy(&std::env::var("VACA_ANISO").ok()?))
}

/// Whether the samplers in shader code (the static samplers of root
/// signatures) follow [`host_anisotropy_asked`] too (`VACA_ANISO_STATIC=1`;
/// off by default: those of the view heaps alone). A root signature with
/// other samplers is a new pipeline for the card's driver, compiled anew:
/// the library's pipelines took 1.2 to 7.6 s each to compile, 7,015 s in
/// all for the 2,544 slowest (the cache's `slow-pipelines.txt`, 2-dic), and
/// the first runs after the change would make them again.
pub fn host_anisotropy_static() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| host_anisotropy_asked().is_some() && std::env::var_os("VACA_ANISO_STATIC").is_some_and(|v| v == "1"))
}

/// `<n>[,all]` as [`host_anisotropy_asked`] reads it.
fn parse_anisotropy(text: &str) -> Option<(u32, bool)> {
    let mut parts = text.split(',');
    let level: u32 = parts.next()?.trim().parse().ok()?;
    let all = parts.any(|p| p.trim().eq_ignore_ascii_case("all"));
    (level >= 2).then_some((level.min(16), all))
}

/// The filter (a `D3D12_FILTER`) and the maximum anisotropy the host samples
/// with, for a sampler the title made with `filter`, the address modes
/// `address` (`D3D12_TEXTURE_ADDRESS_MODE`) and `max_anisotropy`, as
/// [`host_anisotropy_asked`] says.
pub fn host_anisotropy(filter: u32, address: [u32; 3], max_anisotropy: u32) -> (u32, u32) {
    host_anisotropy_with(host_anisotropy_asked(), filter, address, max_anisotropy)
}

fn host_anisotropy_with(asked: Option<(u32, bool)>, filter: u32, address: [u32; 3], max_anisotropy: u32) -> (u32, u32) {
    // `D3D12_FILTER`: the anisotropic bit, the reduction (comparison,
    // minimum, maximum), minification, magnification and mips all linear.
    const ANISOTROPIC: u32 = 0x40;
    const REDUCTION: u32 = 0x180;
    const TRILINEAR: u32 = 0x15;
    const ANISOTROPIC_LINEAR: u32 = 0x55;
    const WRAP: u32 = 1;
    const MIRROR: u32 = 2;
    let Some((level, all)) = asked else {
        return (filter, max_anisotropy);
    };
    if filter & REDUCTION != 0 {
        return (filter, max_anisotropy);
    }
    if filter & ANISOTROPIC != 0 {
        return (filter, max_anisotropy.max(level));
    }
    let repeats = |mode: u32| mode == WRAP || mode == MIRROR;
    if all && filter == TRILINEAR && repeats(address[0]) && repeats(address[1]) {
        return (ANISOTROPIC_LINEAR, level);
    }
    (filter, max_anisotropy)
}

#[cfg(test)]
mod anisotropy_tests {
    use super::{host_anisotropy_with, parse_anisotropy};

    #[test]
    fn the_setting_is_read_whole() {
        assert_eq!(parse_anisotropy("16,all"), Some((16, true)));
        assert_eq!(parse_anisotropy(" 8 "), Some((8, false)));
        assert_eq!(parse_anisotropy("32,ALL"), Some((16, true)));
        assert_eq!(parse_anisotropy("1,all"), None);
        assert_eq!(parse_anisotropy("0"), None);
        assert_eq!(parse_anisotropy(""), None);
        assert_eq!(parse_anisotropy("x"), None);
    }

    #[test]
    fn unset_keeps_the_titles_samplers() {
        for (filter, address, max) in [(0x55, [1, 1, 1], 4), (0x15, [1, 1, 1], 1), (0x95, [3, 3, 3], 1), (0x54, [3, 3, 3], 2)] {
            assert_eq!(host_anisotropy_with(None, filter, address, max), (filter, max));
        }
    }

    #[test]
    fn anisotropic_samplers_are_raised_never_lowered() {
        let asked = Some((16, false));
        assert_eq!(host_anisotropy_with(asked, 0x55, [1, 1, 1], 4), (0x55, 16));
        assert_eq!(host_anisotropy_with(asked, 0x54, [3, 3, 3], 2), (0x54, 16));
        assert_eq!(host_anisotropy_with(Some((8, false)), 0x55, [3, 3, 3], 16), (0x55, 16));
        // Plain trilinear stays without `all`.
        assert_eq!(host_anisotropy_with(asked, 0x15, [1, 1, 1], 1), (0x15, 1));
    }

    #[test]
    fn with_all_repeating_trilinear_samplers_become_anisotropic() {
        let asked = Some((16, true));
        assert_eq!(host_anisotropy_with(asked, 0x15, [1, 1, 1], 1), (0x55, 16));
        assert_eq!(host_anisotropy_with(asked, 0x15, [2, 2, 2], 1), (0x55, 16));
        assert_eq!(host_anisotropy_with(asked, 0x15, [1, 1, 4], 1), (0x55, 16));
        // Clamped in either direction, bilinear, point: as they are.
        assert_eq!(host_anisotropy_with(asked, 0x15, [3, 3, 3], 1), (0x15, 1));
        assert_eq!(host_anisotropy_with(asked, 0x15, [3, 1, 1], 1), (0x15, 1));
        assert_eq!(host_anisotropy_with(asked, 0x14, [1, 1, 1], 1), (0x14, 1));
        assert_eq!(host_anisotropy_with(asked, 0x00, [1, 1, 1], 1), (0x00, 1));
    }

    #[test]
    fn comparison_and_minimum_maximum_samplers_are_left() {
        let asked = Some((16, true));
        assert_eq!(host_anisotropy_with(asked, 0x95, [1, 1, 1], 1), (0x95, 1));
        assert_eq!(host_anisotropy_with(asked, 0xD5, [1, 1, 1], 4), (0xD5, 4));
        assert_eq!(host_anisotropy_with(asked, 0x115, [1, 1, 1], 1), (0x115, 1));
        assert_eq!(host_anisotropy_with(asked, 0x1D5, [3, 3, 3], 16), (0x1D5, 16));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn console_compiled_samplers_decode() {
        // Words the console compiler wrote for static samplers of known
        // descriptions.
        let point = StaticSampler::from_words([0x3088, 0x0054_0100, 0x1400_0080, 0x8000_0000]);
        assert_eq!(
            point,
            StaticSampler {
                filter: 0,
                address: [1, 2, 3],
                mip_lod_bias: 0.5,
                max_anisotropy: 1,
                comparison: 4,
                border: 2,
                min_lod: 1.0,
                max_lod: 5.25,
            }
        );
        let aniso = StaticSampler::from_words([0x369E, 0x00FF_F000, 0x18F0_3E00, 0x8000_0000]);
        assert_eq!(
            (aniso.filter, aniso.address, aniso.max_anisotropy),
            (0x55, [4, 5, 3], 8)
        );
        assert_eq!((aniso.mip_lod_bias, aniso.max_lod), (-2.0, 4095.0 / 256.0));
        let compare = StaticSampler::from_words([0x3006, 0x00FF_F000, 0x1450_0000, 0x4000_0000]);
        assert_eq!(
            (compare.filter, compare.address, compare.border),
            (0x14, [4, 1, 1], 1)
        );
        let minimum =
            StaticSampler::from_words([0x2000_3003, 0x00FF_F000, 0x1850_0000, 0x8000_0000]);
        assert_eq!((minimum.filter, minimum.address[0]), (0x115, 5));
        let mag_mip = StaticSampler::from_words([0x3002, 0, 0x1810_0000, 0x8000_0000]);
        assert_eq!((mag_mip.filter, mag_mip.max_lod), (0x05, 0.0));
        let max_aniso =
            StaticSampler::from_words([0x4000_3800, 0x00FF_F000, 0x18F0_0F00, 0x8000_0000]);
        assert_eq!(
            (
                max_aniso.filter,
                max_aniso.max_anisotropy,
                max_aniso.mip_lod_bias
            ),
            (0x1D5, 16, 15.0)
        );
    }

    #[test]
    fn anisotropic_samplers_preserve_mip_point_filtering() {
        for (reduction, base) in [(0u32, 0x54u32), (1, 0x154), (2, 0x1D4)] {
            let w0 = reduction << 29;
            for mip in [0u32, 1] {
                let w2 = (mip << 26) | 0x00F0_0000; // mag = 3, min = 3
                let s = StaticSampler::from_words([w0, 0x00FF_F000, w2, 0]);
                assert_eq!(s.filter, base, "reduction={reduction} mip={mip}");
            }
            let w2 = (2 << 26) | 0x00F0_0000; // mip = 2 (linear)
            let s = StaticSampler::from_words([w0, 0x00FF_F000, w2, 0]);
            assert_eq!(s.filter, base | 1, "reduction={reduction} mip=2");
        }
        // Mixed anisotropic mag (2) with linear min (1) and point mip (1).
        let mixed = StaticSampler::from_words([0, 0, (1 << 26) | (1 << 22) | (2 << 20), 0]);
        assert_eq!(mixed.filter, 0x54);
    }

    #[test]
    fn host_filter_falls_back_without_changing_reduction_or_lod() {
        for (filter, fallback) in [(0x54, 0x55), (0xD4, 0xD5), (0x154, 0x155), (0x1D4, 0x1D5)] {
            for mip in [0u32, 1] {
                let s = StaticSampler {
                    filter,
                    ..StaticSampler::from_words([0, 0x0054_0100, (mip << 26) | 0x00F0_0000, 0])
                };
                assert_eq!(s.filter_for_host(false), fallback);
                assert_eq!(s.filter_for_host(true), filter);
                assert_eq!(
                    (s.min_lod, s.max_lod),
                    if mip == 0 { (0.0, 0.0) } else { (1.0, 5.25) }
                );
            }
        }
    }

    #[test]
    fn host_filter_keeps_other_filters_unchanged() {
        for reduction in [0, 0x80, 0x100, 0x180] {
            for base in [0, 1, 4, 5, 0x10, 0x11, 0x14, 0x15, 0x55] {
                let s = StaticSampler {
                    filter: base | reduction,
                    ..StaticSampler::from_words([0; 4])
                };
                assert_eq!(s.filter_for_host(false), s.filter);
                assert_eq!(s.filter_for_host(true), s.filter);
            }
        }
    }

    #[test]
    fn mip_lod_bias_for_host_clamps_to_d3d12_bounds() {
        let cases = [
            (0x2000, -16.0_f32), // -32.0
            (0x2800, -16.0),     // -24.0
            (0x3000, -16.0),     // -16.0
            (0x0080, 0.5),
            (0x0FFD, 4093.0 / 256.0), // 15.98828125 -> within D3D12 range
            (0x0FFE, 15.99),          // 15.9921875 -> clamped to 15.99
            (0x1800, 15.99),          // +24.0
            (0x1FFF, 15.99),          // +31.99609375
        ];
        for (raw, expected) in cases {
            let s = StaticSampler::from_words([0, 0, raw, 0]);
            assert_eq!(s.mip_lod_bias_for_host(), expected, "raw bias {raw:#x}");
        }
        let nan = StaticSampler {
            mip_lod_bias: f32::NAN,
            ..StaticSampler::from_words([0; 4])
        };
        assert_eq!(nan.mip_lod_bias_for_host(), 0.0);
    }
}
