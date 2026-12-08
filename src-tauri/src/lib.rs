use colormony_core::color::{gamut_map, Oklab, Oklch, Rgb};
use colormony_core::shading::{ramp, Light};
use colormony_core::suggest::suggest;
use colormony_core::{harmonize, palette_file, Sector, Settings, Swatch};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct SwatchIn {
    hex: String,
    locked: bool,
}

#[derive(Deserialize)]
struct SettingsIn {
    strength: f64,
    unify: f64,
    value_gap: f64,
}

#[derive(Serialize)]
struct Lch {
    l: f64,
    c: f64,
    h: f64,
}

#[derive(Serialize, Deserialize)]
struct SectorOut {
    center: f64,
    width: f64,
}

#[derive(Serialize)]
struct ProposalOut {
    code: &'static str,
    name: &'static str,
    sectors: Vec<SectorOut>,
    colors: Vec<String>,
    lch: Vec<Lch>,
    shifts: Vec<f64>,
    total_shift: f64,
}

fn lch_of(hex: &str) -> Lch {
    let c = Rgb::from_hex(hex)
        .map(|rgb| Oklch::from(Oklab::from(rgb)))
        .unwrap_or(Oklch { l: 0.0, c: 0.0, h: 0.0 });
    Lch { l: c.l, c: c.c, h: c.h }
}

#[tauri::command]
fn harmonize_palette(swatches: Vec<SwatchIn>, settings: SettingsIn) -> Result<Vec<ProposalOut>, String> {
    let swatches: Vec<Swatch> = swatches
        .into_iter()
        .map(|s| Swatch { hex: s.hex, locked: s.locked })
        .collect();
    let settings = Settings {
        strength: settings.strength,
        unify: settings.unify,
        value_gap: settings.value_gap,
    };
    let proposals = harmonize(&swatches, settings).map_err(|e| e.to_string())?;
    Ok(proposals
        .into_iter()
        .map(|p| ProposalOut {
            code: p.template.code(),
            name: p.template.name(),
            sectors: p
                .sectors
                .iter()
                .map(|s| SectorOut { center: s.center, width: s.width })
                .collect(),
            lch: p.colors.iter().map(|h| lch_of(h)).collect(),
            colors: p.colors,
            shifts: p.shifts,
            total_shift: p.total_shift,
        })
        .collect())
}

/// OKLCH coordinates of the given colors, for plotting.
#[tauri::command]
fn describe(hexes: Vec<String>) -> Vec<Lch> {
    hexes.iter().map(|h| lch_of(h)).collect()
}

/// `steps` colors around the wheel at constant lightness and chroma.
#[tauri::command]
fn hue_ring(l: f64, c: f64, steps: usize) -> Vec<String> {
    let steps = steps.clamp(1, 1440);
    (0..steps)
        .map(|i| gamut_map(Oklch { l, c, h: i as f64 * 360.0 / steps as f64 }).to_hex())
        .collect()
}

/// `count` new colors inside the harmony's sectors, shuffled by `seed`.
#[tauri::command]
fn suggest_colors(palette: Vec<String>, sectors: Vec<SectorOut>, count: usize, seed: u64) -> Vec<String> {
    let sectors: Vec<Sector> = sectors
        .iter()
        .map(|s| Sector { center: s.center, width: s.width })
        .collect();
    suggest(&palette, &sectors, count.min(24), seed)
}

#[derive(Serialize)]
struct RampOut {
    highlights: Vec<String>,
    base: String,
    shadows: Vec<String>,
}

/// Lights and shadows for each color. `light` is warm, neutral or cool.
#[tauri::command]
fn shade(hexes: Vec<String>, light: String) -> Result<Vec<RampOut>, String> {
    let light = match light.as_str() {
        "warm" => Light::Warm,
        "cool" => Light::Cool,
        _ => Light::Neutral,
    };
    hexes
        .iter()
        .map(|h| {
            ramp(h, light)
                .map(|r| RampOut { highlights: r.highlights, base: r.base, shadows: r.shadows })
                .map_err(|e| e.to_string())
        })
        .collect()
}

#[tauri::command]
fn parse_colors(text: String) -> Vec<String> {
    palette_file::parse(&text)
}

#[tauri::command]
fn read_palette(path: String) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    Ok(palette_file::parse(&text))
}

#[tauri::command]
fn write_palette(path: String, name: String, hexes: Vec<String>) -> Result<(), String> {
    std::fs::write(&path, palette_file::to_gpl(&name, &hexes)).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            harmonize_palette,
            describe,
            hue_ring,
            parse_colors,
            suggest_colors,
            shade,
            read_palette,
            write_palette
        ])
        .run(tauri::generate_context!())
        .expect("error while running colormony");
}
