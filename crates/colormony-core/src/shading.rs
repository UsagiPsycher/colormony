//! Shading ramps: lights and shadows for one color.
//!
//! Painters rarely shade by adding black. Shadows are lit by the ambient light
//! (the sky outdoors), so they lean toward its hue; lit areas lean toward the
//! key light. Under warm light the ambient target is blue-violet rather than
//! plain blue, so that a yellow's shadows travel through orange instead of
//! turning olive. Chroma rises a little in the first shadow step, then falls in
//! deep shadow and in highlights. This is the "hue shifting" used in
//! illustration and pixel art.

use crate::color::{gamut_map, hue_delta, normalize_hue, Oklab, Oklch, Rgb};
use crate::harmony::ACHROMATIC;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    /// Warm key light (sun, lamp), cool shadows (sky).
    Warm,
    /// No hue shift: lightness and chroma only.
    Neutral,
    /// Cool key light (overcast, moon), warm shadows (bounce light).
    Cool,
}

impl Light {
    /// (key light hue, ambient hue) in OKLCH degrees.
    fn hues(self) -> Option<(f64, f64)> {
        match self {
            Light::Warm => Some((85.0, 295.0)),
            Light::Neutral => None,
            Light::Cool => Some((235.0, 50.0)),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ramp {
    /// Lightest first.
    pub highlights: Vec<String>,
    pub base: String,
    /// Lightest first.
    pub shadows: Vec<String>,
}

const L_MIN: f64 = 0.1;
const L_MAX: f64 = 0.97;
const SHADOW_CHROMA: [f64; 3] = [1.05, 0.9, 0.72];
const LIGHT_CHROMA: [f64; 2] = [0.82, 0.55];

/// Rotates `h` toward `target` by at most `max` degrees.
fn lean(h: f64, target: f64, max: f64) -> f64 {
    let d = hue_delta(h, target);
    normalize_hue(h + d.clamp(-max, max))
}

fn tinted(c: Oklch, tint_hue: Option<f64>, amount: f64) -> Oklch {
    let Some(t) = tint_hue else { return c };
    let lab = Oklab::from(c);
    let r = t.to_radians();
    Oklch::from(Oklab {
        l: lab.l,
        a: lab.a + amount * r.cos(),
        b: lab.b + amount * r.sin(),
    })
}

fn step(base: Oklch, l: f64, chroma: f64, toward: Option<f64>, k: f64) -> String {
    let chromatic = base.c >= ACHROMATIC;
    let h = match toward {
        Some(t) if chromatic => lean(base.h, t, 8.0 * k),
        _ => base.h,
    };
    let c = Oklch { l, c: base.c * chroma, h };
    // A little of the light's own color, so grays get shaded too.
    let c = tinted(c, toward, 0.008 * k);
    gamut_map(c).to_hex()
}

pub fn ramp(hex: &str, light: Light) -> Result<Ramp, crate::color::ParseHexError> {
    let rgb = Rgb::from_hex(hex)?;
    let base = Oklch::from(Oklab::from(rgb));
    let (key, ambient) = match light.hues() {
        Some((k, a)) => (Some(k), Some(a)),
        None => (None, None),
    };
    let lo = base.l.min(L_MIN);
    let shadows = (1..=3)
        .map(|k| {
            let l = lo + (base.l - lo) * (1.0 - 0.22 * k as f64);
            step(base, l, SHADOW_CHROMA[k - 1], ambient, k as f64)
        })
        .collect();
    let hi = base.l.max(L_MAX);
    let mut highlights: Vec<String> = (1..=2)
        .map(|k| {
            let l = base.l + (hi - base.l) * 0.35 * k as f64;
            step(base, l, LIGHT_CHROMA[k - 1], key, k as f64)
        })
        .collect();
    highlights.reverse();
    Ok(Ramp {
        highlights,
        base: rgb.to_hex(),
        shadows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lch(hex: &str) -> Oklch {
        Oklch::from(Oklab::from(Rgb::from_hex(hex).unwrap()))
    }

    fn all(r: &Ramp) -> Vec<String> {
        let mut v = r.highlights.clone();
        v.push(r.base.clone());
        v.extend(r.shadows.clone());
        v
    }

    #[test]
    fn lightness_goes_down_the_ramp() {
        for hex in ["#e0ac69", "#5dade2", "#2e4053", "#f4d03f", "#808080", "#111111", "#fafafa"] {
            for light in [Light::Warm, Light::Neutral, Light::Cool] {
                let r = ramp(hex, light).unwrap();
                let ls: Vec<f64> = all(&r).iter().map(|h| lch(h).l).collect();
                assert!(ls.windows(2).all(|w| w[0] >= w[1] - 3e-3), "{hex} {light:?} {ls:?}");
            }
        }
    }

    #[test]
    fn warm_light_shifts_shadows_toward_the_ambient() {
        let r = ramp("#5dade2", Light::Warm).unwrap();
        let base = lch(&r.base).h;
        let deep = lch(&r.shadows[2]).h;
        assert!(hue_delta(base, deep) > 5.0, "sky blue shadows lean violet");
        assert!(hue_delta(base, 295.0).abs() > hue_delta(deep, 295.0).abs());
    }

    #[test]
    fn yellow_shadows_go_warm_not_green() {
        let r = ramp("#f4d03f", Light::Warm).unwrap();
        let base = lch(&r.base).h;
        for s in &r.shadows {
            assert!(hue_delta(base, lch(s).h) < 0.0, "{s} leans toward green");
        }
    }

    #[test]
    fn neutral_light_keeps_the_hue() {
        let r = ramp("#c0392b", Light::Neutral).unwrap();
        let base = lch(&r.base).h;
        for h in r.shadows.iter().chain(&r.highlights) {
            assert!(hue_delta(base, lch(h).h).abs() < 3.0, "{h}");
        }
    }

    #[test]
    fn base_is_unchanged() {
        assert_eq!(ramp("#5DADE2", Light::Warm).unwrap().base, "#5dade2");
    }
}
