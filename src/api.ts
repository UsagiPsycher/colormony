import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";

export type Swatch = { hex: string; locked: boolean };
export type Settings = { strength: number; unify: number; value_gap: number };
export type Lch = { l: number; c: number; h: number };
export type Sector = { center: number; width: number };
export type Proposal = {
  code: string;
  name: string;
  sectors: Sector[];
  colors: string[];
  lch: Lch[];
  shifts: number[];
  total_shift: number;
};

export const harmonize = (swatches: Swatch[], settings: Settings) =>
  invoke<Proposal[]>("harmonize_palette", { swatches, settings });

export const describe = (hexes: string[]) => invoke<Lch[]>("describe", { hexes });

export const hueRing = (l: number, c: number, steps: number) =>
  invoke<string[]>("hue_ring", { l, c, steps });

export const parseColors = (text: string) => invoke<string[]>("parse_colors", { text });

const filters = [
  { name: "Palette", extensions: ["gpl", "txt", "css", "json"] },
  { name: "All files", extensions: ["*"] },
];

export async function openPalette(): Promise<string[] | null> {
  const path = await open({ multiple: false, directory: false, filters });
  if (typeof path !== "string") return null;
  return invoke<string[]>("read_palette", { path });
}

export async function savePalette(hexes: string[]): Promise<boolean> {
  const path = await save({
    defaultPath: "palette.gpl",
    filters: [{ name: "GIMP / Krita palette", extensions: ["gpl"] }],
  });
  if (!path) return false;
  const name = path.split(/[\\/]/).pop()!.replace(/\.gpl$/i, "") || "Colormony";
  await invoke("write_palette", { path, name, hexes });
  return true;
}

export type Light = "warm" | "neutral" | "cool";
export type Ramp = { highlights: string[]; base: string; shadows: string[] };

export const suggestColors = (palette: string[], sectors: Sector[], count: number, seed: number) =>
  invoke<string[]>("suggest_colors", { palette, sectors, count, seed });

export const shade = (hexes: string[], light: Light) => invoke<Ramp[]>("shade", { hexes, light });
