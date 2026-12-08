import type { Lch, Sector } from "./api";

// Chroma that reaches the inner edge of the ring. sRGB tops out near 0.32.
const MAX_C = 0.3;
const RING = 14;

export type WheelInput = {
  ring: string[];
  sectors: Sector[];
  before: Lch[];
  after: Lch[];
  colorsBefore: string[];
  colorsAfter: string[];
  locked: boolean[];
  /** Candidate colors, drawn as diamonds. */
  extra: Lch[];
  extraColors: string[];
};

function point(cx: number, cy: number, r: number, lch: Lch) {
  const rad = (lch.h * Math.PI) / 180;
  const d = Math.min(lch.c / MAX_C, 1) * r;
  // Hue 0 to the right, counter-clockwise like a math wheel.
  return { x: cx + Math.cos(rad) * d, y: cy - Math.sin(rad) * d };
}

export function drawWheel(canvas: HTMLCanvasElement, w: WheelInput) {
  const size = canvas.clientWidth;
  const dpr = window.devicePixelRatio || 1;
  canvas.width = Math.round(size * dpr);
  canvas.height = Math.round(size * dpr);
  const ctx = canvas.getContext("2d")!;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, size, size);

  const cx = size / 2;
  const cy = size / 2;
  const outer = size / 2 - 2;
  const inner = outer - RING;

  // Hue ring.
  const n = w.ring.length;
  w.ring.forEach((hex, i) => {
    const a0 = -((i - 0.6) * 2 * Math.PI) / n;
    const a1 = -((i + 0.6) * 2 * Math.PI) / n;
    ctx.beginPath();
    ctx.arc(cx, cy, outer, a0, a1, true);
    ctx.arc(cx, cy, inner, a1, a0, false);
    ctx.closePath();
    ctx.fillStyle = hex;
    ctx.fill();
  });

  // Template sectors: lighter wedges, the gray that hues must land in.
  for (const s of w.sectors) {
    const a0 = (-(s.center - s.width / 2) * Math.PI) / 180;
    const a1 = (-(s.center + s.width / 2) * Math.PI) / 180;
    ctx.beginPath();
    ctx.moveTo(cx, cy);
    ctx.arc(cx, cy, inner - 3, a0, a1, true);
    ctx.closePath();
    ctx.fillStyle = "rgba(255,255,255,0.16)";
    ctx.fill();
    ctx.strokeStyle = "rgba(255,255,255,0.55)";
    ctx.lineWidth = 1;
    ctx.stroke();
  }

  // Chroma guide: half and full chroma.
  ctx.strokeStyle = "rgba(0,0,0,0.18)";
  ctx.setLineDash([2, 4]);
  for (const f of [0.5, 1]) {
    ctx.beginPath();
    ctx.arc(cx, cy, (inner - 3) * f, 0, Math.PI * 2);
    ctx.stroke();
  }
  ctx.setLineDash([]);

  const r = inner - 3;
  // Moves first, so dots sit on top.
  w.before.forEach((b, i) => {
    const a = w.after[i];
    if (!a) return;
    const p0 = point(cx, cy, r, b);
    const p1 = point(cx, cy, r, a);
    if (Math.hypot(p1.x - p0.x, p1.y - p0.y) < 2) return;
    ctx.beginPath();
    ctx.moveTo(p0.x, p0.y);
    ctx.lineTo(p1.x, p1.y);
    ctx.strokeStyle = "rgba(255,255,255,0.8)";
    ctx.lineWidth = 1.5;
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(p0.x, p0.y, 4, 0, Math.PI * 2);
    ctx.fillStyle = w.colorsBefore[i];
    ctx.fill();
    ctx.strokeStyle = "rgba(0,0,0,0.6)";
    ctx.lineWidth = 1;
    ctx.stroke();
  });

  w.extra.forEach((e, i) => {
    const p = point(cx, cy, r, e);
    ctx.beginPath();
    ctx.moveTo(p.x, p.y - 9);
    ctx.lineTo(p.x + 9, p.y);
    ctx.lineTo(p.x, p.y + 9);
    ctx.lineTo(p.x - 9, p.y);
    ctx.closePath();
    ctx.fillStyle = w.extraColors[i];
    ctx.fill();
    ctx.lineWidth = 1.5;
    ctx.strokeStyle = "#ffffff";
    ctx.stroke();
  });

  w.after.forEach((a, i) => {
    const p = point(cx, cy, r, a);
    ctx.beginPath();
    if (w.locked[i]) {
      ctx.rect(p.x - 8, p.y - 8, 16, 16);
    } else {
      ctx.arc(p.x, p.y, 8.5, 0, Math.PI * 2);
    }
    ctx.fillStyle = w.colorsAfter[i];
    ctx.fill();
    ctx.lineWidth = 2;
    ctx.strokeStyle = "#ffffff";
    ctx.stroke();
    ctx.lineWidth = 1;
    ctx.strokeStyle = "rgba(0,0,0,0.55)";
    ctx.stroke();
  });
}

export function drawValues(canvas: HTMLCanvasElement, values: number[], colors: string[], locked: boolean[]) {
  const w = canvas.clientWidth;
  const h = canvas.clientHeight;
  const dpr = window.devicePixelRatio || 1;
  canvas.width = Math.round(w * dpr);
  canvas.height = Math.round(h * dpr);
  const ctx = canvas.getContext("2d")!;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, w, h);

  // Gray scale from black (bottom) to white (top), in OKLab lightness steps.
  const bar = 10;
  const steps = 20;
  for (let i = 0; i < steps; i++) {
    const l = 1 - (i + 0.5) / steps;
    const lin = l * l * l;
    const v = Math.round((lin <= 0.0031308 ? 12.92 * lin : 1.055 * lin ** (1 / 2.4) - 0.055) * 255);
    ctx.fillStyle = `rgb(${v},${v},${v})`;
    ctx.fillRect(0, (i * h) / steps, bar, h / steps + 1);
  }
  ctx.strokeStyle = "rgba(0,0,0,0.35)";
  ctx.lineWidth = 1;
  ctx.strokeRect(0.5, 0.5, bar - 1, h - 1);
  values.forEach((l, i) => {
    const y = (1 - l) * (h - 12) + 6;
    ctx.fillStyle = colors[i];
    ctx.strokeStyle = "#ffffff";
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    if (locked[i]) ctx.rect(bar + 4, y - 5, 18, 10);
    else ctx.roundRect(bar + 4, y - 5, 18, 10, 5);
    ctx.fill();
    ctx.stroke();
  });
}
