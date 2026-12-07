//! sRGB <-> OKLab / OKLCH conversions and gamut mapping.
//!
//! OKLab is Björn Ottosson's perceptual color space: equal distances read as
//! roughly equal visual differences, and hue stays stable when lightness or
//! chroma change, which is what hue templates need.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklab {
    pub l: f64,
    pub a: f64,
    pub b: f64,
}

/// Lightness 0..1, chroma 0..~0.4, hue in degrees 0..360.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklch {
    pub l: f64,
    pub c: f64,
    pub h: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseHexError(pub String);

impl fmt::Display for ParseHexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not a hex color: {}", self.0)
    }
}

impl std::error::Error for ParseHexError {}

impl Rgb {
    /// Parses `#rgb`, `#rrggbb`, with or without `#`.
    pub fn from_hex(input: &str) -> Result<Rgb, ParseHexError> {
        let s = input.trim();
        let s = s.strip_prefix('#').unwrap_or(s);
        let err = || ParseHexError(input.to_string());
        if !s.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(err());
        }
        let expanded: String = match s.len() {
            3 => s.chars().flat_map(|c| [c, c]).collect(),
            6 => s.to_string(),
            _ => return Err(err()),
        };
        let byte = |i: usize| u8::from_str_radix(&expanded[i..i + 2], 16).map_err(|_| err());
        Ok(Rgb {
            r: byte(0)? as f64 / 255.0,
            g: byte(2)? as f64 / 255.0,
            b: byte(4)? as f64 / 255.0,
        })
    }

    pub fn to_hex(self) -> String {
        let q = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{:02x}{:02x}{:02x}", q(self.r), q(self.g), q(self.b))
    }

    pub fn in_gamut(self) -> bool {
        const EPS: f64 = 1e-4;
        [self.r, self.g, self.b]
            .iter()
            .all(|v| *v >= -EPS && *v <= 1.0 + EPS)
    }
}

fn to_linear(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn to_gamma(v: f64) -> f64 {
    if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

impl From<Rgb> for Oklab {
    fn from(c: Rgb) -> Oklab {
        let (r, g, b) = (to_linear(c.r), to_linear(c.g), to_linear(c.b));
        let l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b;
        let m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b;
        let s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b;
        let (l, m, s) = (l.cbrt(), m.cbrt(), s.cbrt());
        Oklab {
            l: 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
            a: 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
            b: 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
        }
    }
}

impl From<Oklab> for Rgb {
    fn from(c: Oklab) -> Rgb {
        let l = c.l + 0.3963377774 * c.a + 0.2158037573 * c.b;
        let m = c.l - 0.1055613458 * c.a - 0.0638541728 * c.b;
        let s = c.l - 0.0894841775 * c.a - 1.2914855480 * c.b;
        let (l, m, s) = (l * l * l, m * m * m, s * s * s);
        let r = 4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s;
        let g = -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s;
        let b = -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s;
        Rgb {
            r: to_gamma_signed(r),
            g: to_gamma_signed(g),
            b: to_gamma_signed(b),
        }
    }
}

// Keeps the sign so out-of-gamut values stay detectable.
fn to_gamma_signed(v: f64) -> f64 {
    if v < 0.0 {
        -to_gamma(-v)
    } else {
        to_gamma(v)
    }
}

impl From<Oklab> for Oklch {
    fn from(c: Oklab) -> Oklch {
        let chroma = (c.a * c.a + c.b * c.b).sqrt();
        let h = c.b.atan2(c.a).to_degrees();
        Oklch {
            l: c.l,
            c: chroma,
            h: normalize_hue(h),
        }
    }
}

impl From<Oklch> for Oklab {
    fn from(c: Oklch) -> Oklab {
        let h = c.h.to_radians();
        Oklab {
            l: c.l,
            a: c.c * h.cos(),
            b: c.c * h.sin(),
        }
    }
}

pub fn normalize_hue(h: f64) -> f64 {
    let h = h % 360.0;
    if h < 0.0 {
        h + 360.0
    } else {
        h
    }
}

/// Signed shortest angle from `from` to `to`, in -180..180.
pub fn hue_delta(from: f64, to: f64) -> f64 {
    let d = normalize_hue(to - from);
    if d > 180.0 {
        d - 360.0
    } else {
        d
    }
}

/// Euclidean distance in OKLab.
pub fn delta_e(x: Oklab, y: Oklab) -> f64 {
    ((x.l - y.l).powi(2) + (x.a - y.a).powi(2) + (x.b - y.b).powi(2)).sqrt()
}

/// Brings an OKLCH color into sRGB by lowering chroma at constant lightness
/// and hue, which keeps the color's identity better than clipping channels.
pub fn gamut_map(c: Oklch) -> Rgb {
    let c = Oklch {
        l: c.l.clamp(0.0, 1.0),
        c: c.c.max(0.0),
        h: c.h,
    };
    let rgb = Rgb::from(Oklab::from(c));
    if rgb.in_gamut() {
        return clamp(rgb);
    }
    let (mut lo, mut hi) = (0.0, c.c);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        if Rgb::from(Oklab::from(Oklch { c: mid, ..c })).in_gamut() {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    clamp(Rgb::from(Oklab::from(Oklch { c: lo, ..c })))
}

fn clamp(c: Rgb) -> Rgb {
    Rgb {
        r: c.r.clamp(0.0, 1.0),
        g: c.g.clamp(0.0, 1.0),
        b: c.b.clamp(0.0, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_short_and_long_hex() {
        assert_eq!(Rgb::from_hex("#fff").unwrap().to_hex(), "#ffffff");
        assert_eq!(Rgb::from_hex("3A7BD5").unwrap().to_hex(), "#3a7bd5");
        assert!(Rgb::from_hex("#12345").is_err());
        assert!(Rgb::from_hex("#gggggg").is_err());
    }

    #[test]
    fn roundtrips_through_oklch() {
        for hex in ["#000000", "#ffffff", "#3a7bd5", "#e0ac69", "#ff0000", "#00ff00", "#0000ff"] {
            let rgb = Rgb::from_hex(hex).unwrap();
            let back = Rgb::from(Oklab::from(Oklch::from(Oklab::from(rgb))));
            assert_eq!(back.to_hex(), hex);
        }
    }

    #[test]
    fn white_has_unit_lightness() {
        let w = Oklab::from(Rgb::from_hex("#ffffff").unwrap());
        assert!((w.l - 1.0).abs() < 1e-3 && w.a.abs() < 1e-3 && w.b.abs() < 1e-3);
    }

    #[test]
    fn gamut_map_keeps_hue_and_lightness() {
        let wild = Oklch { l: 0.7, c: 0.4, h: 250.0 };
        let rgb = gamut_map(wild);
        assert!(rgb.in_gamut());
        let back = Oklch::from(Oklab::from(rgb));
        assert!((back.l - 0.7).abs() < 0.01);
        assert!(hue_delta(back.h, 250.0).abs() < 2.0);
    }

    #[test]
    fn hue_delta_takes_the_short_way() {
        assert_eq!(hue_delta(350.0, 10.0), 20.0);
        assert_eq!(hue_delta(10.0, 350.0), -20.0);
    }
}
