//! Palette harmonization.
//!
//! Hue templates come from Matsuda's color harmony types, as used by
//! Cohen-Or et al., "Color Harmonization" (SIGGRAPH 2006): a palette is
//! harmonious when its hues fall inside the gray sectors of one template,
//! rotated anywhere on the wheel. For each template we search the rotation
//! that keeps every locked color inside a sector and moves the free colors
//! the least, then move them in.
//!
//! Two painting rules run around the hue fit:
//! - shared light: free colors are mixed a little toward the locked colors,
//!   the way a glaze or a colored light ties a picture together;
//! - value structure: free colors are pushed apart in lightness so that no
//!   two colors read as the same value.
//!
//! Everything is deterministic: same input, same output.

use crate::color::{delta_e, gamut_map, hue_delta, normalize_hue, Oklab, Oklch, ParseHexError, Rgb};

/// Below this OKLCH chroma a color reads as gray and its hue is ignored.
pub const ACHROMATIC: f64 = 0.03;

/// Rotation search step, in degrees.
const STEP: f64 = 0.5;

/// How far inside a sector a moved hue lands, in degrees.
const INSET: f64 = 2.0;

/// Largest mix toward the shared light when `unify` is 1.
const MAX_UNIFY: f64 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Template {
    I,
    V,
    L,
    BigI,
    T,
    Y,
    X,
}

impl Template {
    pub const ALL: [Template; 7] = [
        Template::I,
        Template::V,
        Template::L,
        Template::BigI,
        Template::T,
        Template::Y,
        Template::X,
    ];

    /// Matsuda's letter for the type.
    pub fn code(self) -> &'static str {
        match self {
            Template::I => "i",
            Template::V => "V",
            Template::L => "L",
            Template::BigI => "I",
            Template::T => "T",
            Template::Y => "Y",
            Template::X => "X",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Template::I => "Single hue",
            Template::V => "Analogous",
            Template::L => "Right angle",
            Template::BigI => "Complementary",
            Template::T => "Half wheel",
            Template::Y => "Analogous + accent",
            Template::X => "Double analogous",
        }
    }

    /// Sectors as (center offset, width) in degrees. L is not symmetric, so
    /// its mirror image is listed as a second variant.
    fn variants(self) -> Vec<Vec<(f64, f64)>> {
        match self {
            Template::I => vec![vec![(0.0, 18.0)]],
            Template::V => vec![vec![(0.0, 93.6)]],
            Template::L => vec![
                vec![(0.0, 18.0), (90.0, 79.2)],
                vec![(0.0, 18.0), (-90.0, 79.2)],
            ],
            Template::BigI => vec![vec![(0.0, 18.0), (180.0, 18.0)]],
            Template::T => vec![vec![(0.0, 180.0)]],
            Template::Y => vec![vec![(0.0, 93.6), (180.0, 18.0)]],
            Template::X => vec![vec![(0.0, 93.6), (180.0, 93.6)]],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Swatch {
    pub hex: String,
    pub locked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// 0: move hues just inside the template. 1: move them to sector centers.
    pub strength: f64,
    /// 0..1: how much the free colors take on the locked colors' light.
    pub unify: f64,
    /// Smallest lightness gap between two colors, in OKLCH L (0..0.2).
    pub value_gap: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            strength: 0.25,
            unify: 0.0,
            value_gap: 0.04,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sector {
    /// Center hue, degrees.
    pub center: f64,
    /// Width, degrees.
    pub width: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Proposal {
    pub template: Template,
    pub sectors: Vec<Sector>,
    /// One hex per input swatch, same order. Locked swatches are unchanged.
    pub colors: Vec<String>,
    /// OKLab distance from each input color, x100 (about 1 = just visible).
    pub shifts: Vec<f64>,
    /// Sum of `shifts`.
    pub total_shift: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HarmonizeError {
    Hex(ParseHexError),
    Empty,
    /// The locked colors do not fit inside any template.
    LockedClash,
}

impl std::fmt::Display for HarmonizeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HarmonizeError::Hex(e) => e.fmt(f),
            HarmonizeError::Empty => write!(f, "no colors"),
            HarmonizeError::LockedClash => {
                write!(f, "the locked colors do not fit any harmony together")
            }
        }
    }
}

impl std::error::Error for HarmonizeError {}

impl From<ParseHexError> for HarmonizeError {
    fn from(e: ParseHexError) -> Self {
        HarmonizeError::Hex(e)
    }
}

struct Entry {
    original: Oklab,
    lch: Oklch,
    locked: bool,
}

/// Returns one proposal per template that can hold the locked colors,
/// smallest change first. Proposals that end up identical are merged.
pub fn harmonize(swatches: &[Swatch], settings: Settings) -> Result<Vec<Proposal>, HarmonizeError> {
    if swatches.is_empty() {
        return Err(HarmonizeError::Empty);
    }
    let settings = Settings {
        strength: settings.strength.clamp(0.0, 1.0),
        unify: settings.unify.clamp(0.0, 1.0),
        value_gap: settings.value_gap.clamp(0.0, 0.2),
    };
    let mut entries = Vec::with_capacity(swatches.len());
    for s in swatches {
        let lab = Oklab::from(Rgb::from_hex(&s.hex)?);
        entries.push(Entry {
            original: lab,
            lch: Oklch::from(lab),
            locked: s.locked,
        });
    }

    let unified = unify(&entries, settings.unify);

    let mut proposals: Vec<Proposal> = Vec::new();
    for template in Template::ALL {
        let Some(sectors) = best_rotation(template, &unified, &entries) else {
            continue;
        };
        let proposal = apply(template, sectors, &unified, &entries, swatches, settings);
        if !proposals.iter().any(|p| p.colors == proposal.colors) {
            proposals.push(proposal);
        }
    }
    if proposals.is_empty() {
        return Err(HarmonizeError::LockedClash);
    }
    // Stable sort keeps template order on ties.
    proposals.sort_by(|a, b| a.total_shift.total_cmp(&b.total_shift));
    Ok(proposals)
}

/// Mixes free colors toward the locked colors' average a/b ("shared light").
/// With nothing locked, toward the chroma-weighted average of the palette.
fn unify(entries: &[Entry], amount: f64) -> Vec<Oklch> {
    let t = amount * MAX_UNIFY;
    let key_from = |filter: &dyn Fn(&Entry) -> bool| {
        let picked: Vec<&Entry> = entries.iter().filter(|e| filter(e)).collect();
        if picked.is_empty() {
            return None;
        }
        let n = picked.len() as f64;
        let a = picked.iter().map(|e| e.original.a).sum::<f64>() / n;
        let b = picked.iter().map(|e| e.original.b).sum::<f64>() / n;
        Some((a, b))
    };
    let key = key_from(&|e: &Entry| e.locked).or_else(|| key_from(&|_: &Entry| true));
    entries
        .iter()
        .map(|e| match key {
            Some((ka, kb)) if !e.locked && t > 0.0 => Oklch::from(Oklab {
                l: e.original.l,
                a: e.original.a + t * (ka - e.original.a),
                b: e.original.b + t * (kb - e.original.b),
            }),
            _ => e.lch,
        })
        .collect()
}

fn sectors_at(variant: &[(f64, f64)], rotation: f64) -> Vec<Sector> {
    variant
        .iter()
        .map(|&(offset, width)| Sector {
            center: normalize_hue(rotation + offset),
            width,
        })
        .collect()
}

/// Angular distance from `h` to the sector (0 when inside).
fn outside_by(h: f64, s: &Sector) -> f64 {
    (hue_delta(s.center, h).abs() - s.width / 2.0).max(0.0)
}

fn nearest(h: f64, sectors: &[Sector]) -> Sector {
    *sectors
        .iter()
        .min_by(|x, y| {
            let dx = (outside_by(h, x), hue_delta(x.center, h).abs());
            let dy = (outside_by(h, y), hue_delta(y.center, h).abs());
            dx.partial_cmp(&dy).unwrap()
        })
        .unwrap()
}

/// Chord length of a hue move at chroma `c`: the OKLab distance it costs.
fn hue_cost(c: f64, degrees: f64) -> f64 {
    2.0 * c * (degrees.to_radians() / 2.0).sin()
}

fn best_rotation(template: Template, lch: &[Oklch], entries: &[Entry]) -> Option<Vec<Sector>> {
    let mut best: Option<(f64, Vec<Sector>)> = None;
    for variant in template.variants() {
        let steps = (360.0 / STEP) as usize;
        for i in 0..steps {
            let sectors = sectors_at(&variant, i as f64 * STEP);
            let mut cost = 0.0;
            let mut centering = 0.0;
            let mut fits = true;
            for (c, e) in lch.iter().zip(entries) {
                if c.c < ACHROMATIC {
                    continue;
                }
                let s = nearest(c.h, &sectors);
                let out = outside_by(c.h, &s);
                if e.locked {
                    if out > 1e-9 {
                        fits = false;
                        break;
                    }
                } else {
                    cost += hue_cost(c.c, out);
                }
                // Tie-break: prefer sectors centered on the colors.
                centering += hue_cost(c.c, hue_delta(s.center, c.h).abs());
            }
            if !fits {
                continue;
            }
            let score = cost + 1e-3 * centering;
            if best.as_ref().map_or(true, |(b, _)| score < *b - 1e-12) {
                best = Some((score, sectors));
            }
        }
    }
    best.map(|(_, s)| s)
}

fn apply(
    template: Template,
    sectors: Vec<Sector>,
    lch: &[Oklch],
    entries: &[Entry],
    swatches: &[Swatch],
    settings: Settings,
) -> Proposal {
    let mut out: Vec<Oklch> = lch
        .iter()
        .zip(entries)
        .map(|(c, e)| {
            if e.locked || c.c < ACHROMATIC {
                return *c;
            }
            let s = nearest(c.h, &sectors);
            let d = hue_delta(s.center, c.h);
            let half = s.width / 2.0;
            let inside = if d.abs() > half {
                d.signum() * (half - INSET.min(half))
            } else {
                d
            };
            let target = inside * (1.0 - settings.strength);
            Oklch {
                h: normalize_hue(s.center + target),
                ..*c
            }
        })
        .collect();

    separate_values(&mut out, entries, settings.value_gap);

    let mut colors = Vec::with_capacity(out.len());
    let mut shifts = Vec::with_capacity(out.len());
    for ((c, e), s) in out.iter().zip(entries).zip(swatches) {
        if e.locked {
            colors.push(Rgb::from_hex(&s.hex).map(|r| r.to_hex()).unwrap_or_default());
            shifts.push(0.0);
            continue;
        }
        let rgb = gamut_map(*c);
        let shift = delta_e(e.original, Oklab::from(rgb)) * 100.0;
        colors.push(rgb.to_hex());
        shifts.push(round2(shift));
    }
    let total_shift = round2(shifts.iter().sum());
    Proposal {
        template,
        sectors,
        colors,
        shifts,
        total_shift,
    }
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Pushes free colors apart in lightness until neighbors differ by `gap`.
/// Locked colors never move; two free neighbors share the move.
fn separate_values(colors: &mut [Oklch], entries: &[Entry], gap: f64) {
    if gap <= 0.0 || colors.len() < 2 {
        return;
    }
    const LO: f64 = 0.03;
    const HI: f64 = 0.98;
    for _ in 0..200 {
        let mut order: Vec<usize> = (0..colors.len()).collect();
        order.sort_by(|&a, &b| colors[a].l.total_cmp(&colors[b].l).then(a.cmp(&b)));
        let mut moved = false;
        for w in order.windows(2) {
            let (lo, hi) = (w[0], w[1]);
            let deficit = gap - (colors[hi].l - colors[lo].l);
            if deficit <= 1e-6 {
                continue;
            }
            let (free_lo, free_hi) = (!entries[lo].locked, !entries[hi].locked);
            let (down, up) = match (free_lo, free_hi) {
                (true, true) => (deficit / 2.0, deficit / 2.0),
                (true, false) => (deficit, 0.0),
                (false, true) => (0.0, deficit),
                (false, false) => continue,
            };
            let before = (colors[lo].l, colors[hi].l);
            colors[lo].l = (colors[lo].l - down).clamp(LO, HI);
            colors[hi].l = (colors[hi].l + up).clamp(LO, HI);
            if (colors[lo].l, colors[hi].l) != before {
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sw(hex: &str, locked: bool) -> Swatch {
        Swatch {
            hex: hex.into(),
            locked,
        }
    }

    fn hue(hex: &str) -> f64 {
        Oklch::from(Oklab::from(Rgb::from_hex(hex).unwrap())).h
    }

    // Skin, shirt, sky: a character in front of a blue sky.
    fn scene() -> Vec<Swatch> {
        vec![
            sw("#e0ac69", false),
            sw("#c0392b", false),
            sw("#5dade2", true),
            sw("#2e4053", false),
            sw("#f4d03f", false),
            sw("#27ae60", false),
        ]
    }

    #[test]
    fn locked_colors_never_change() {
        for p in harmonize(&scene(), Settings::default()).unwrap() {
            assert_eq!(p.colors[2], "#5dade2");
            assert_eq!(p.shifts[2], 0.0);
        }
    }

    #[test]
    fn locked_hues_sit_inside_a_sector() {
        for p in harmonize(&scene(), Settings::default()).unwrap() {
            let h = hue("#5dade2");
            assert!(p.sectors.iter().any(|s| outside_by(h, s) < 1e-6));
        }
    }

    #[test]
    fn free_chromatic_hues_end_inside_the_template() {
        let settings = Settings {
            value_gap: 0.0,
            ..Settings::default()
        };
        for p in harmonize(&scene(), settings).unwrap() {
            for hex in &p.colors {
                let c = Oklch::from(Oklab::from(Rgb::from_hex(hex).unwrap()));
                if c.c < ACHROMATIC {
                    continue;
                }
                let worst = p.sectors.iter().map(|s| outside_by(c.h, s)).fold(f64::MAX, f64::min);
                // Hex rounding and gamut mapping can nudge hue a little.
                assert!(worst < 3.0, "{:?} {} is {worst} deg outside", p.template, hex);
            }
        }
    }

    #[test]
    fn is_deterministic() {
        let a = harmonize(&scene(), Settings::default()).unwrap();
        let b = harmonize(&scene(), Settings::default()).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn sorted_by_shift() {
        let ps = harmonize(&scene(), Settings::default()).unwrap();
        assert!(ps.windows(2).all(|w| w[0].total_shift <= w[1].total_shift));
    }

    #[test]
    fn harmonious_palette_barely_moves() {
        // Three blues within a few degrees: already a single-hue palette.
        let palette = vec![sw("#1f4e79", false), sw("#2e75b6", false), sw("#9dc3e6", false)];
        let settings = Settings {
            strength: 0.0,
            unify: 0.0,
            value_gap: 0.0,
        };
        let best = &harmonize(&palette, settings).unwrap()[0];
        assert!(best.total_shift < 0.5, "{best:?}");
    }

    #[test]
    fn grays_keep_their_place_on_the_wheel() {
        let palette = vec![sw("#808080", false), sw("#ff0000", true)];
        let settings = Settings {
            value_gap: 0.0,
            ..Settings::default()
        };
        for p in harmonize(&palette, settings).unwrap() {
            assert_eq!(p.colors[0], "#808080");
        }
    }

    #[test]
    fn clashing_locks_are_reported() {
        // Three locked primaries 120 degrees apart fit no template.
        let palette = vec![sw("#ff0000", true), sw("#00ff00", true), sw("#0000ff", true)];
        assert_eq!(
            harmonize(&palette, Settings::default()),
            Err(HarmonizeError::LockedClash)
        );
    }

    #[test]
    fn value_gap_separates_free_colors() {
        let palette = vec![sw("#777777", false), sw("#787878", false), sw("#797979", true)];
        let settings = Settings {
            value_gap: 0.08,
            ..Settings::default()
        };
        let p = &harmonize(&palette, settings).unwrap()[0];
        let mut ls: Vec<f64> = p
            .colors
            .iter()
            .map(|h| Oklab::from(Rgb::from_hex(h).unwrap()).l)
            .collect();
        ls.sort_by(f64::total_cmp);
        assert!(ls.windows(2).all(|w| w[1] - w[0] > 0.07), "{ls:?}");
        assert_eq!(p.colors[2], "#797979");
    }

    #[test]
    fn unify_pulls_toward_the_locked_color() {
        let entry = |hex: &str, locked| {
            let lab = Oklab::from(Rgb::from_hex(hex).unwrap());
            Entry {
                original: lab,
                lch: Oklch::from(lab),
                locked,
            }
        };
        let entries = vec![entry("#c0392b", false), entry("#2e86c1", true)];
        let key = entries[1].original;
        let glazed = unify(&entries, 1.0);
        let before = delta_e(entries[0].original, key);
        let after = delta_e(Oklab::from(glazed[0]), key);
        assert!(after < before * 0.7, "{before} -> {after}");
        assert_eq!(glazed[1], entries[1].lch);
        assert!((glazed[0].l - entries[0].lch.l).abs() < 1e-9);
    }

    #[test]
    fn bad_hex_is_an_error() {
        assert!(matches!(
            harmonize(&[sw("nope", false)], Settings::default()),
            Err(HarmonizeError::Hex(_))
        ));
    }
}
