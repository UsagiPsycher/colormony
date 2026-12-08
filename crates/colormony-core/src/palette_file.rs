//! Reading and writing palettes: GIMP/Krita `.gpl`, or any text with hex codes.

use crate::color::Rgb;

/// Writes a GIMP palette, which GIMP, Krita, Inkscape and Aseprite open.
pub fn to_gpl(name: &str, hexes: &[String]) -> String {
    let mut out = format!("GIMP Palette\nName: {}\nColumns: {}\n#\n", name, hexes.len().max(1));
    for hex in hexes {
        if let Ok(c) = Rgb::from_hex(hex) {
            let q = |v: f64| (v * 255.0).round() as u8;
            out.push_str(&format!(
                "{:3} {:3} {:3}\t{}\n",
                q(c.r),
                q(c.g),
                q(c.b),
                c.to_hex()
            ));
        }
    }
    out
}

/// Reads a `.gpl` file, or failing that every `#rrggbb` / `#rgb` in the text.
pub fn parse(text: &str) -> Vec<String> {
    if text.trim_start().starts_with("GIMP Palette") {
        return parse_gpl(text);
    }
    hex_codes(text)
}

fn parse_gpl(text: &str) -> Vec<String> {
    text.lines()
        .skip(1)
        .filter_map(|line| {
            let line = line.trim();
            // Header lines (Name:, Columns:) fail the number parse below, so
            // color names may contain anything, colons included.
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let nums: Vec<u8> = line
                .split_whitespace()
                .take(3)
                .map_while(|t| t.parse().ok())
                .collect();
            (nums.len() == 3).then(|| format!("#{:02x}{:02x}{:02x}", nums[0], nums[1], nums[2]))
        })
        .collect()
}

/// Finds hex color codes in free text. Needs a leading `#` so that words
/// like "face" or "bad" are not taken for colors.
pub fn hex_codes(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let run = bytes[i + 1..]
                .iter()
                .take_while(|b| b.is_ascii_hexdigit())
                .count();
            if run == 6 || run == 3 {
                if let Ok(c) = Rgb::from_hex(&text[i..i + 1 + run]) {
                    found.push(c.to_hex());
                }
            }
            i += 1 + run;
        } else {
            i += 1;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpl_roundtrip() {
        let hexes = vec!["#e0ac69".to_string(), "#5dade2".to_string()];
        assert_eq!(parse(&to_gpl("test", &hexes)), hexes);
    }

    #[test]
    fn reads_krita_style_gpl() {
        let text = "GIMP Palette\nName: x\nColumns: 4\n#\n255   0   0\tRed\n  0 128 255\n";
        assert_eq!(parse(text), vec!["#ff0000", "#0080ff"]);
    }

    #[test]
    fn color_names_may_contain_colons() {
        let text = "GIMP Palette\nName: x\nColumns: 2\n#\n189 100  64\tTerrain: base\n 12  34  56\tShorts: marine\n";
        assert_eq!(parse(text), vec!["#bd6440", "#0c2238"]);
    }

    #[test]
    fn finds_hex_in_free_text() {
        let text = "skin #E0AC69, sky #5dade2; not #12345 nor face; short #fa0";
        assert_eq!(hex_codes(text), vec!["#e0ac69", "#5dade2", "#ffaa00"]);
    }
}
