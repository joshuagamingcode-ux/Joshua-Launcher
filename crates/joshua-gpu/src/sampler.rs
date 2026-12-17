//! Samplers as the host describes them, from the console's sampler
//! description (`CreateSamplerX`), which names the hardware's sampler
//! fields. (Immediate samplers in shader code come decoded with the
//! translation.)

use windows::Win32::Graphics::Direct3D12::*;

/// The fields both forms share.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fields {
    /// Point 0, bilinear 1, anisotropic point 2, anisotropic bilinear 3.
    mag: u32,
    min: u32,
    /// None 0, point 1, linear 2.
    mip: u32,
    /// Plain 0, minimum 1, maximum 2.
    mode: u32,
    /// Host address modes.
    address: [u32; 3],
    anisotropy: u32,
    /// Host comparison function.
    compare: u32,
    min_lod: f32,
    max_lod: f32,
    bias: f32,
    border: [f32; 4],
}

impl Fields {
    fn host(&self) -> D3D12_SAMPLER_DESC {
        let linear = |f: u32| u32::from(f == 1 || f == 3);
        let aniso = self.mag >= 2 || self.min >= 2;
        // The console compares when the instruction says so, with the
        // sampler's function; the host needs a comparison sampler for that.
        // A sampler given a real test (less ... greater-or-equal) is one;
        // never, always and none are plain samplers.
        const LESS: u32 = 2;
        const GREATER_EQUAL: u32 = 7;
        let compares = (LESS..=GREATER_EQUAL).contains(&self.compare);
        let reduction = match self.mode {
            1 => 2,
            2 => 3,
            _ => u32::from(compares),
        };
        let base = if aniso {
            FILTER_ANISOTROPIC
        } else {
            linear(self.min) << 4 | linear(self.mag) << 2 | u32::from(self.mip == 2)
        };
        let at_least = min_anisotropy();
        let promoted = promote_trilinear(base, reduction, compares, at_least);
        let filter = if promoted { FILTER_ANISOTROPIC } else { base };
        D3D12_SAMPLER_DESC {
            Filter: D3D12_FILTER((reduction << 7 | filter) as i32),
            AddressU: D3D12_TEXTURE_ADDRESS_MODE(self.address[0] as i32),
            AddressV: D3D12_TEXTURE_ADDRESS_MODE(self.address[1] as i32),
            AddressW: D3D12_TEXTURE_ADDRESS_MODE(self.address[2] as i32),
            MipLODBias: self.bias,
            MaxAnisotropy: if aniso {
                raised_anisotropy(reduction << 7 | filter, self.anisotropy).clamp(1, 16)
            } else if promoted {
                at_least
            } else {
                1
            },
            ComparisonFunc: D3D12_COMPARISON_FUNC(self.compare.max(1) as i32),
            BorderColor: self.border,
            MinLOD: self.min_lod,
            // Without a mip filter the console samples mip 0 only.
            MaxLOD: if self.mip == 0 {
                self.min_lod
            } else {
                self.max_lod
            },
        }
    }
}

/// LOD_BIAS_SEC (the console sampler's secondary bias, a signed 1.4 field) added to the
/// primary bias, both made finite and the sum clamped to the host range; a lone primary
/// bias is kept bitwise. Ported from skuza-oss/vodka PR #1578 (hodenbaer; larp b43e9f4e)
/// via VIctory Bogdy 2.4.0.
fn level_bias(primary: f32, secondary: f32) -> f32 {
    let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
    let primary = finite(primary);
    let secondary = finite(secondary).clamp(-2.0, 31.0 / 16.0);
    let sum = if secondary == 0.0 { primary } else { primary + secondary };
    sum.clamp(D3D12_MIP_LOD_BIAS_MIN, D3D12_MIP_LOD_BIAS_MAX)
}

/// The console's sampler description (27 words): flags, magnification,
/// minification, mip and depth filters, filter mode, three address modes,
/// minimum and maximum LOD, LOD bias, secondary bias, anisotropy, its bias
/// and threshold, comparison, border color, then tuning words.
pub(crate) fn console(words: &[u32; 27]) -> D3D12_SAMPLER_DESC {
    let f = |i: usize| f32::from_bits(words[i]);
    Fields {
        mag: words[1],
        min: words[2],
        mip: words[3],
        mode: words[5],
        address: [words[6], words[7], words[8]],
        min_lod: f(9),
        max_lod: f(10),
        bias: level_bias(f(11), f(12)),
        anisotropy: words[13],
        compare: words[16],
        border: [f(17), f(18), f(19), f(20)],
    }
    .host()
}

/// Defaults of the image-sharpness controls (1.2.0): a slightly sharper LOD bias than the
/// console's and the widest plain anisotropy. `0` or `off` in the variable disables either.
const DEFAULT_MIP_BIAS: f32 = -0.5;
const DEFAULT_ANISOTROPY: u32 = 16;

fn anisotropy_setting(value: Option<&str>) -> u32 {
    match value.map(str::trim) {
        None | Some("") => DEFAULT_ANISOTROPY,
        Some(text) => parse_anisotropy(Some(text)),
    }
}

/// `LARP_ANISOTROPY`: a sampler the title made plain anisotropic filters with at least N
/// (2 to 16); unset uses [`DEFAULT_ANISOTROPY`], `0` or another value the title's own.
/// Ported from VIctory Bogdy 2.4.0.
fn min_anisotropy() -> u32 {
    static AT_LEAST: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *AT_LEAST.get_or_init(|| {
        let at_least = anisotropy_setting(std::env::var("LARP_ANISOTROPY").ok().as_deref());
        tracing::info!(at_least, "samplers: minimum anisotropy of plain anisotropic samplers (0: title's own; LARP_ANISOTROPY)");
        at_least
    })
}

fn parse_anisotropy(text: Option<&str>) -> u32 {
    text.map(str::trim)
        .and_then(|t| t.trim_end_matches(['x', 'X']).parse::<u32>().ok())
        .filter(|n| (2..=16).contains(n))
        .unwrap_or(0)
}

/// Plain anisotropic filters (`D3D12_FILTER_ANISOTROPIC` without reduction bits and its
/// point-mip sibling) and plain trilinear (`MIN_MAG_MIP_LINEAR`).
const FILTER_ANISOTROPIC: u32 = 0x55;
const FILTER_TRILINEAR: u32 = 0x15;

/// [`min_anisotropy`] applied to a plain anisotropic filter: `at_least` 0 leaves it alone.
fn raised_anisotropy_with(filter: u32, anisotropy: u32, at_least: u32) -> u32 {
    const PLAIN_ANISOTROPIC: [u32; 2] = [0x55, 0x54];
    if at_least == 0 || !PLAIN_ANISOTROPIC.contains(&filter) {
        return anisotropy;
    }
    anisotropy.max(at_least).min(16)
}

/// Raises a plain trilinear sampler to 16x anisotropic when image sharpening asks for
/// anisotropy: isotropic views look the same, oblique surfaces stay sharp. Comparison,
/// reduction and point/mip-point samplers keep their own filtering.
fn promote_trilinear(base_filter: u32, reduction: u32, compares: bool, at_least: u32) -> bool {
    base_filter == FILTER_TRILINEAR && reduction == 0 && !compares && at_least >= 2
}

fn raised_anisotropy(filter: u32, anisotropy: u32) -> u32 {
    raised_anisotropy_with(filter, anisotropy, min_anisotropy())
}

fn mip_bias_setting(value: Option<&str>) -> Option<f32> {
    match value.map(str::trim) {
        None | Some("") => Some(DEFAULT_MIP_BIAS),
        Some(text) => parse_mip_bias(Some(text)),
    }
}

/// `LARP_MIP_BIAS`: a numeric offset added to the LOD bias of the samplers the title makes;
/// unset uses [`DEFAULT_MIP_BIAS`], `0`/`off` keeps the console's bias. Comparison,
/// minimum/maximum reduction, point and flat-LOD-range samplers keep their bias. Ported from
/// VIctory Bogdy 2.4.0.
fn mip_bias_offset() -> Option<f32> {
    static OFFSET: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *OFFSET.get_or_init(|| {
        let offset = mip_bias_setting(std::env::var("LARP_MIP_BIAS").ok().as_deref());
        tracing::info!(?offset, "samplers: LOD bias offset of title samplers (LARP_MIP_BIAS)");
        offset
    })
}

fn parse_mip_bias(text: Option<&str>) -> Option<f32> {
    let v = text?.trim().parse::<f32>().ok().filter(|v| v.is_finite())?;
    let v = v.clamp(-16.0, 16.0);
    (v != 0.0).then_some(v)
}

/// A title sampler with [`mip_bias_offset`] added to its bias where that is defined, and
/// plain trilinear promoted to anisotropic while [`min_anisotropy`] is on.
pub(crate) fn adjust(desc: D3D12_SAMPLER_DESC) -> D3D12_SAMPLER_DESC {
    let mut desc = match mip_bias_offset() {
        Some(offset) => adjust_with(desc, offset),
        None => desc,
    };
    let filter = desc.Filter.0 as u32;
    let reduction = (filter >> 7) & 3;
    let compare = desc.ComparisonFunc != D3D12_COMPARISON_FUNC_NEVER;
    let at_least = min_anisotropy();
    if promote_trilinear(filter & 0x7F, reduction, compare, at_least) {
        desc.Filter = D3D12_FILTER(FILTER_ANISOTROPIC as i32);
        desc.MaxAnisotropy = at_least;
    }
    desc
}

fn adjust_with(mut desc: D3D12_SAMPLER_DESC, offset: f32) -> D3D12_SAMPLER_DESC {
    // (Same exclusions as Bogdy's `mip_bias.rs`: comparison, reduction, point and
    // flat LOD range samplers keep the bias the title gave them.)
    if offset == 0.0 {
        return desc;
    }
    let filter = desc.Filter.0;
    let reduction = (filter >> 7) & 3;
    let point = filter & 0x40 == 0 && filter & 0x14 == 0;
    if reduction != 0 || desc.ComparisonFunc != D3D12_COMPARISON_FUNC_NEVER || desc.MinLOD >= desc.MaxLOD || point {
        return desc;
    }
    let bias = if desc.MipLODBias.is_nan() { 0.0 } else { desc.MipLODBias };
    let now = (bias + offset).clamp(D3D12_MIP_LOD_BIAS_MIN, D3D12_MIP_LOD_BIAS_MAX);
    if now != desc.MipLODBias {
        desc.MipLODBias = now;
    }
    desc
}

#[cfg(test)]
mod tests {
    use super::{
        FILTER_TRILINEAR, adjust_with, anisotropy_setting, console,
        mip_bias_setting, parse_anisotropy, parse_mip_bias, promote_trilinear,
        raised_anisotropy_with,
    };

    #[test]
    fn console_combines_the_two_bias_words() {
        let mut words = [0; 27];
        for (primary, secondary, expected) in [
            (0.0f32, -1.5f32, -1.5),
            (-0.25, -2.0, -2.25),
            (1.0, 3.0, 2.9375),
            (f32::NAN, -4.0, -2.0),
            (0.5, f32::INFINITY, 0.5),
            (15.0, 1.0, super::D3D12_MIP_LOD_BIAS_MAX),
            (-15.0, -2.0, super::D3D12_MIP_LOD_BIAS_MIN),
        ] {
            words[11] = primary.to_bits();
            words[12] = secondary.to_bits();
            assert_eq!(console(&words).MipLODBias, expected);
        }
    }

    #[test]
    fn unset_image_controls_use_the_sharper_defaults_and_zero_turns_them_off() {
        assert_eq!(mip_bias_setting(None), Some(-0.5));
        assert_eq!(mip_bias_setting(Some("  ")), Some(-0.5));
        assert_eq!(mip_bias_setting(Some("0")), None);
        assert_eq!(mip_bias_setting(Some("off")), None);
        assert_eq!(mip_bias_setting(Some("-1.0")), Some(-1.0));
        assert_eq!(anisotropy_setting(None), 16);
        assert_eq!(anisotropy_setting(Some("")), 16);
        assert_eq!(anisotropy_setting(Some("0")), 0);
        assert_eq!(anisotropy_setting(Some("8")), 8);
    }

    #[test]
    fn mip_bias_switch_parses_numbers_and_keeps_special_samplers() {
        assert_eq!(parse_mip_bias(None), None);
        assert_eq!(parse_mip_bias(Some("")), None);
        assert_eq!(parse_mip_bias(Some("0")), None);
        assert_eq!(parse_mip_bias(Some("nonsense")), None);
        assert_eq!(parse_mip_bias(Some("NaN")), None);
        assert_eq!(parse_mip_bias(Some("auto")), None);
        assert_eq!(parse_mip_bias(Some("-0.5")), Some(-0.5));
        assert_eq!(parse_mip_bias(Some(" 99 ")), Some(16.0));
        let mut words = [0; 27];
        words[1..=3].copy_from_slice(&[1, 1, 2]); // bilinear, linear mips
        words[10] = 16.0f32.to_bits();
        words[11] = (-0.25f32).to_bits();
        let plain = console(&words);
        let shifted = adjust_with(plain, -0.5);
        assert_eq!(shifted.MipLODBias, -0.75);
        // Comparison, reduction, point and flat LOD samplers keep their own bias.
        words[16] = 4;
        assert_eq!(adjust_with(console(&words), -0.5).MipLODBias, -0.25);
        words[16] = 0;
        words[5] = 1; // minimum reduction
        assert_eq!(adjust_with(console(&words), -0.5).MipLODBias, -0.25);
        words[5] = 0;
        words[1..=3].copy_from_slice(&[0, 0, 0]); // point
        assert_eq!(adjust_with(console(&words), -0.5).MipLODBias, -0.25);
    }

    #[test]
    fn anisotropy_switch_raises_only_plain_anisotropic_samplers() {
        assert_eq!(parse_anisotropy(None), 0);
        assert_eq!(parse_anisotropy(Some("1")), 0);
        assert_eq!(parse_anisotropy(Some("8x")), 8);
        assert_eq!(parse_anisotropy(Some("16")), 16);
        assert_eq!(parse_anisotropy(Some("99")), 0);
        assert_eq!(raised_anisotropy_with(0x55, 2, 8), 8);
        assert_eq!(raised_anisotropy_with(0x54, 16, 8), 16);
        assert_eq!(raised_anisotropy_with(0x55, 2, 0), 2);
        assert_eq!(raised_anisotropy_with(0x15, 2, 8), 2); // plain bilinear, linear mips
        assert_eq!(raised_anisotropy_with(0x155, 2, 8), 2); // reduction sampler
        // Plain trilinear is promoted to anisotropic 16x unless off, reduced, compared or point-mipped.
        assert!(promote_trilinear(FILTER_TRILINEAR, 0, false, 16));
        assert!(promote_trilinear(FILTER_TRILINEAR, 0, false, 2));
        assert!(!promote_trilinear(FILTER_TRILINEAR, 0, false, 0));
        assert!(!promote_trilinear(FILTER_TRILINEAR, 1, false, 16)); // comparison/point mip reduction
        assert!(!promote_trilinear(FILTER_TRILINEAR, 0, true, 16)); // comparison sampler
        assert!(!promote_trilinear(0x05, 0, false, 16)); // point mips
        assert!(!promote_trilinear(0x55, 0, false, 16)); // already anisotropic
        let mut words = [0; 27];
        words[1] = 3;
        words[2] = 3;
        words[13] = 2;
        assert!(console(&words).MaxAnisotropy >= 2);
        assert_eq!(raised_anisotropy_with(0x55, 2, 16), 16);
    }

    #[test]
    fn console_passes_a_lone_primary_bias_unchanged() {
        let mut words = [0; 27];
        words[10] = 8.0f32.to_bits();
        for filters in [[1, 1, 2], [3, 3, 2], [0, 0, 1], [1, 1, 0]] {
            words[1..=3].copy_from_slice(&filters);
            for bias in [-1.5f32, -0.0, 0.5] {
                words[11] = bias.to_bits();
                assert_eq!(console(&words).MipLODBias.to_bits(), words[11]);
            }
        }
    }
}
