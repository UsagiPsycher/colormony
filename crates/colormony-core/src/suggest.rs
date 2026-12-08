//! New colors that fit a palette.
//!
//! Candidates are laid on a grid inside the harmony's hue sectors, over a range
//! of lightness and of chroma up to the palette's own saturation. Picks are
//! greedy: each one is far from the palette and from earlier picks, so the set
//! adds something new. A seed shuffles the order of preference: the same seed
//! always gives the same set.

use crate::color::{delta_e, gamut_map, normalize_hue, Oklab, Oklch, Rgb};
use crate::harmony::Sector;

/// Below this OKLab distance a candidate is too close to a palette color.
const TOO_CLOSE: f64 = 0.06;
/// Distance beyond which "more different" stops counting, so picks are not
/// always the extremes.
const ENOUGH: f64 = 0.12;

/// SplitMix64: small, fast, stable across platforms.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn candidates(sectors: &[Sector], max_chroma: f64) -> Vec<Oklab> {
    const OFFSETS: [f64; 7] = [-0.42, -0.28, -0.14, 0.0, 0.14, 0.28, 0.42];
    // Very dark and very light colors are always "far" from a palette, so the
    // grid stops short of them; shading covers those.
    const LIGHTNESS: [f64; 7] = [0.34, 0.43, 0.52, 0.61, 0.7, 0.79, 0.88];
    const CHROMA: [f64; 4] = [0.3, 0.55, 0.8, 1.0];
    let mut out = Vec::new();
    for s in sectors {
        for f in OFFSETS {
            let h = normalize_hue(s.center + f * s.width);
            for l in LIGHTNESS {
                for c in CHROMA {
                    let rgb = gamut_map(Oklch { l, c: c * max_chroma, h });
                    out.push(Oklab::from(rgb));
                }
            }
        }
    }
    out
}

/// Returns up to `count` hex colors inside `sectors` that differ from
/// `palette`. With no sectors the whole wheel is used.
pub fn suggest(palette: &[String], sectors: &[Sector], count: usize, seed: u64) -> Vec<String> {
    let existing: Vec<Oklab> = palette
        .iter()
        .filter_map(|h| Rgb::from_hex(h).ok())
        .map(Oklab::from)
        .collect();
    let max_chroma = existing
        .iter()
        .map(|c| Oklch::from(*c).c)
        .fold(0.0, f64::max)
        .clamp(0.06, 0.3);
    let whole = [Sector { center: 180.0, width: 360.0 }];
    let sectors = if sectors.is_empty() { &whole[..] } else { sectors };

    let pool = candidates(sectors, max_chroma);
    let mut rng = Rng(seed.wrapping_mul(0xA24B_AED4_963E_E407) ^ 0x5851_F42D_4C95_7F2D);
    let weight: Vec<f64> = pool.iter().map(|_| 0.15 + 0.85 * rng.next()).collect();

    let mut taken: Vec<Oklab> = existing.clone();
    let mut picks: Vec<String> = Vec::new();
    while picks.len() < count {
        let mut best: Option<(f64, usize)> = None;
        for (i, c) in pool.iter().enumerate() {
            let d = taken.iter().map(|t| delta_e(*c, *t)).fold(f64::MAX, f64::min);
            if d < TOO_CLOSE {
                continue;
            }
            let score = d.min(ENOUGH) * weight[i];
            if best.map_or(true, |(b, _)| score > b) {
                best = Some((score, i));
            }
        }
        let Some((_, i)) = best else { break };
        taken.push(pool[i]);
        picks.push(Rgb::from(pool[i]).to_hex());
    }
    picks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::hue_delta;
    use crate::harmony::ACHROMATIC;

    fn palette() -> Vec<String> {
        ["#e0ac69", "#c0392b", "#5dade2", "#2e4053"].map(String::from).to_vec()
    }

    fn sectors() -> Vec<Sector> {
        vec![
            Sector { center: 60.0, width: 93.6 },
            Sector { center: 240.0, width: 18.0 },
        ]
    }

    #[test]
    fn gives_the_count_asked() {
        assert_eq!(suggest(&palette(), &sectors(), 6, 0).len(), 6);
    }

    #[test]
    fn same_seed_same_colors_other_seed_other_colors() {
        let a = suggest(&palette(), &sectors(), 6, 1);
        assert_eq!(a, suggest(&palette(), &sectors(), 6, 1));
        assert_ne!(a, suggest(&palette(), &sectors(), 6, 2));
    }

    #[test]
    fn stays_inside_the_sectors() {
        for seed in 0..5 {
            for hex in suggest(&palette(), &sectors(), 6, seed) {
                let c = Oklch::from(Oklab::from(Rgb::from_hex(&hex).unwrap()));
                if c.c < ACHROMATIC {
                    continue;
                }
                let out = sectors()
                    .iter()
                    .map(|s| (hue_delta(s.center, c.h).abs() - s.width / 2.0).max(0.0))
                    .fold(f64::MAX, f64::min);
                assert!(out < 3.0, "{hex} is {out} deg out");
            }
        }
    }

    #[test]
    fn differs_from_the_palette_and_each_other() {
        let picks = suggest(&palette(), &sectors(), 6, 3);
        let mut all: Vec<Oklab> = palette().iter().map(|h| Oklab::from(Rgb::from_hex(h).unwrap())).collect();
        for p in &picks {
            let c = Oklab::from(Rgb::from_hex(p).unwrap());
            assert!(all.iter().all(|o| delta_e(*o, c) >= TOO_CLOSE - 0.01), "{p}");
            all.push(c);
        }
    }
}
