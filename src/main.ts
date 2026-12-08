import "@fontsource-variable/schibsted-grotesk";
import "./styles.css";
import {
  describe,
  harmonize,
  hueRing,
  openPalette,
  parseColors,
  savePalette,
  shade,
  suggestColors,
  type Lch,
  type Light,
  type Proposal,
  type Ramp,
  type Settings,
  type Swatch,
} from "./api";
import { drawValues, drawWheel } from "./wheel";

const STORE = "colormony.v1";
const MAX_COLORS = 16;
const HEX = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i;

type State = {
  palette: Swatch[];
  settings: Settings;
  proposals: Proposal[];
  /** The palette the proposals were computed from. */
  basis: Swatch[];
  before: Lch[];
  selected: number;
  error: string | null;
  tab: Tab;
  light: Light;
  seed: number;
  suggestions: string[];
  suggestionsLch: Lch[];
  ramps: Ramp[];
};

type Tab = "harmonies" | "new" | "shading";
const TABS: Tab[] = ["harmonies", "new", "shading"];
const SUGGEST_COUNT = 6;

const sample: Swatch[] = [
  { hex: "#e0ac69", locked: false },
  { hex: "#c0392b", locked: false },
  { hex: "#5dade2", locked: false },
  { hex: "#2e4053", locked: false },
  { hex: "#f4d03f", locked: false },
  { hex: "#27ae60", locked: false },
];

type Saved = Pick<State, "palette" | "settings" | "tab" | "light">;

function load(): Saved {
  const fallback: Saved = {
    palette: sample,
    settings: { strength: 0.25, unify: 0, value_gap: 0.04 },
    tab: "harmonies",
    light: "warm",
  };
  try {
    const raw = localStorage.getItem(STORE);
    if (!raw) return fallback;
    const saved = JSON.parse(raw);
    if (!Array.isArray(saved.palette)) return fallback;
    return {
      palette: saved.palette,
      settings: { ...fallback.settings, ...saved.settings },
      tab: TABS.includes(saved.tab) ? saved.tab : fallback.tab,
      light: ["warm", "neutral", "cool"].includes(saved.light) ? saved.light : fallback.light,
    };
  } catch {
    return fallback;
  }
}

const state: State = {
  ...load(),
  proposals: [],
  basis: [],
  before: [],
  selected: 0,
  error: null,
  seed: 0,
  suggestions: [],
  suggestionsLch: [],
  ramps: [],
};
let ring: string[] = [];

function persist() {
  const { palette, settings, tab, light } = state;
  localStorage.setItem(STORE, JSON.stringify({ palette, settings, tab, light }));
}

function normalizeHex(v: string): string | null {
  const m = v.trim().match(HEX);
  if (!m) return null;
  let h = m[1].toLowerCase();
  if (h.length === 3) h = [...h].map((c) => c + c).join("");
  return "#" + h;
}

const lockIcon = (locked: boolean) =>
  locked
    ? `<svg viewBox="0 0 16 16" aria-hidden="true"><rect x="3" y="7" width="10" height="7" rx="1"/><path d="M5 7V5a3 3 0 0 1 6 0v2" fill="none"/></svg>`
    : `<svg viewBox="0 0 16 16" aria-hidden="true"><rect x="3" y="7" width="10" height="7" rx="1" fill="none"/><path d="M5 7V5a3 3 0 0 1 5.8-1" fill="none"/></svg>`;

// ---------- layout ----------

const app = document.querySelector<HTMLDivElement>("#app")!;
app.innerHTML = `
  <header class="bar">
    <h1 class="mark">Colormony</h1>
    <div class="tools">
      <button type="button" data-act="open" title="Open a .gpl palette or any file with hex codes">Open…</button>
      <button type="button" data-act="save" title="Save the palette as .gpl (GIMP, Krita, Inkscape, Aseprite)">Save .gpl</button>
      <button type="button" data-act="copy" title="Copy the hex codes, one per line">Copy hex</button>
      <button type="button" data-act="clear" title="Remove every color">Clear</button>
    </div>
  </header>
  <section class="palette" aria-label="Your colors">
    <ol class="chips" id="chips"></ol>
    <p class="hint" id="hint">Paste hex codes anywhere (Ctrl+V), or lock a color to build around it.</p>
  </section>
  <main class="stage">
    <section class="look" aria-label="Hue wheel">
      <div class="wheel-wrap">
        <canvas id="wheel" class="wheel" role="img" aria-label="Hue wheel with the selected harmony"></canvas>
        <div class="values-box"><canvas id="values" class="values" role="img" aria-label="Lightness of each color"></canvas></div>
      </div>
      <div class="knobs">
        <label title="0: hues move just inside the harmony. 100: they move to the middle of it.">
          <span>Pull to center</span>
          <input type="range" min="0" max="100" step="1" data-set="strength" />
          <output data-out="strength"></output>
        </label>
        <label title="Mixes a little of the locked colors into the others, like one light over the whole scene. With nothing locked, the palette's average is used.">
          <span>Shared light</span>
          <input type="range" min="0" max="100" step="1" data-set="unify" />
          <output data-out="unify"></output>
        </label>
        <label title="Smallest lightness step between two colors, so none read as the same value. 0 leaves lightness alone.">
          <span>Value spacing</span>
          <input type="range" min="0" max="15" step="1" data-set="value_gap" />
          <output data-out="value_gap"></output>
        </label>
      </div>
    </section>
    <section class="results">
      <div class="tabs" role="tablist" aria-label="Views">
        <button type="button" role="tab" id="tab-harmonies" aria-controls="panel-harmonies" data-tab="harmonies">Harmonies</button>
        <button type="button" role="tab" id="tab-new" aria-controls="panel-new" data-tab="new">New colors</button>
        <button type="button" role="tab" id="tab-shading" aria-controls="panel-shading" data-tab="shading">Shading</button>
      </div>
      <div role="tabpanel" id="panel-harmonies" aria-labelledby="tab-harmonies">
        <ul class="proposals" id="proposals"></ul>
      </div>
      <div role="tabpanel" id="panel-new" aria-labelledby="tab-new">
        <div class="panel-head">
          <label class="fits" title="New colors are picked inside this harmony's hue zones">
            <span>Fits</span>
            <select id="fits"></select>
          </label>
          <button type="button" class="use" id="shuffle" title="Show another set">Shuffle</button>
        </div>
        <ol class="offers" id="offers"></ol>
      </div>
      <div role="tabpanel" id="panel-shading" aria-labelledby="tab-shading">
        <div class="panel-head">
          <div class="seg" role="radiogroup" aria-label="Light">
            <button type="button" role="radio" data-light="warm" title="Warm light (sun, lamp): highlights lean yellow, shadows lean blue">Warm light</button>
            <button type="button" role="radio" data-light="neutral" title="White light: lightness and saturation change, hue stays">Neutral</button>
            <button type="button" role="radio" data-light="cool" title="Cool light (overcast, moon): highlights lean blue, shadows lean warm">Cool light</button>
          </div>
        </div>
        <ol class="ramps" id="ramps"></ol>
      </div>
      <p class="status" id="status" role="status" aria-live="polite"></p>
    </section>
  </main>
  <input type="color" id="picker" class="picker" tabindex="-1" aria-hidden="true" />
`;

const chipsEl = document.getElementById("chips") as HTMLOListElement;
const hintEl = document.getElementById("hint")!;
const listEl = document.getElementById("proposals") as HTMLUListElement;
const statusEl = document.getElementById("status")!;
const wheelEl = document.getElementById("wheel") as HTMLCanvasElement;
const valuesEl = document.getElementById("values") as HTMLCanvasElement;
const picker = document.getElementById("picker") as HTMLInputElement;
const fitsEl = document.getElementById("fits") as HTMLSelectElement;
const offersEl = document.getElementById("offers") as HTMLOListElement;
const rampsEl = document.getElementById("ramps") as HTMLOListElement;

let toastTimer = 0;
function say(text: string) {
  statusEl.textContent = text;
  clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => {
    if (statusEl.textContent === text) statusEl.textContent = "";
  }, 2600);
}

// ---------- palette ----------

function renderPalette() {
  hintEl.hidden = state.palette.some((s) => s.locked);
  const items = state.palette
    .map(
      (s, i) => `
      <li class="chip${s.locked ? " is-locked" : ""}">
        <button type="button" class="swatch" data-pick="${i}" style="--c:${s.hex}" title="Pick a color" aria-label="Color ${i + 1}, ${s.hex}. Pick a new color"></button>
        <div class="chip-row">
          <input class="hex" value="${s.hex}" data-hex="${i}" spellcheck="false" maxlength="7" size="7" aria-label="Hex code of color ${i + 1}" />
          <button type="button" class="icon lock" data-lock="${i}" aria-pressed="${s.locked}" title="${s.locked ? "Locked: harmonies are built around it" : "Lock to keep this color as is"}">${lockIcon(s.locked)}<span class="sr">Lock color ${i + 1}</span></button>
          <button type="button" class="icon drop" data-drop="${i}" title="Remove"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8"/></svg><span class="sr">Remove color ${i + 1}</span></button>
        </div>
      </li>`,
    )
    .join("");
  const add =
    state.palette.length < MAX_COLORS
      ? `<li class="chip add"><button type="button" class="swatch" data-act="add" title="Add a color"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 3v10M3 8h10"/></svg><span class="sr">Add a color</span></button></li>`
      : "";
  chipsEl.innerHTML = items + add;
}

let pickIndex = -1;
chipsEl.addEventListener("click", (e) => {
  const t = (e.target as HTMLElement).closest("button");
  if (!t) return;
  const d = t.dataset;
  if (d.pick !== undefined) {
    pickIndex = Number(d.pick);
    picker.value = state.palette[pickIndex].hex;
    picker.click();
  } else if (d.lock !== undefined) {
    const s = state.palette[Number(d.lock)];
    s.locked = !s.locked;
    changed();
    (chipsEl.querySelector(`[data-lock="${d.lock}"]`) as HTMLElement | null)?.focus();
  } else if (d.drop !== undefined) {
    state.palette.splice(Number(d.drop), 1);
    changed();
  } else if (d.act === "add") {
    const last = state.palette[state.palette.length - 1];
    state.palette.push({ hex: last ? last.hex : "#808080", locked: false });
    changed();
    const inputs = chipsEl.querySelectorAll<HTMLInputElement>(".hex");
    inputs[inputs.length - 1]?.select();
  }
});

picker.addEventListener("input", () => {
  if (pickIndex < 0) return;
  state.palette[pickIndex].hex = picker.value;
  const chip = chipsEl.children[pickIndex] as HTMLElement | undefined;
  chip?.querySelector<HTMLElement>(".swatch")?.style.setProperty("--c", picker.value);
  const input = chip?.querySelector<HTMLInputElement>(".hex");
  if (input) input.value = picker.value;
  schedule();
});
picker.addEventListener("change", () => {
  pickIndex = -1;
  changed();
});

function commitHex(input: HTMLInputElement) {
  const i = Number(input.dataset.hex);
  const hex = normalizeHex(input.value);
  if (!hex) {
    input.setAttribute("aria-invalid", "true");
    say(`“${input.value}” is not a hex code. Use #rrggbb or #rgb.`);
    return;
  }
  input.removeAttribute("aria-invalid");
  if (state.palette[i].hex !== hex) {
    state.palette[i].hex = hex;
    changed();
  }
}

chipsEl.addEventListener("change", (e) => {
  const t = e.target as HTMLInputElement;
  if (t.dataset.hex !== undefined) commitHex(t);
});
chipsEl.addEventListener("keydown", (e) => {
  const t = e.target as HTMLInputElement;
  if (e.key === "Enter" && t.dataset.hex !== undefined) commitHex(t);
});

// ---------- settings ----------

const scale = { strength: 100, unify: 100, value_gap: 100 } as const;

function renderSettings() {
  for (const input of document.querySelectorAll<HTMLInputElement>("[data-set]")) {
    const k = input.dataset.set as keyof Settings;
    input.value = String(Math.round(state.settings[k] * scale[k]));
    document.querySelector(`[data-out="${k}"]`)!.textContent = input.value;
  }
}

document.querySelector(".knobs")!.addEventListener("input", (e) => {
  const t = e.target as HTMLInputElement;
  const k = t.dataset.set as keyof Settings | undefined;
  if (!k) return;
  state.settings[k] = Number(t.value) / scale[k];
  document.querySelector(`[data-out="${k}"]`)!.textContent = t.value;
  persist();
  schedule();
});

// ---------- proposals ----------

function renderProposals() {
  if (state.error) {
    listEl.innerHTML = "";
    statusEl.textContent = shownError = state.error;
    return;
  }
  if (!state.basis.length) {
    listEl.innerHTML = "";
    return;
  }
  listEl.innerHTML = state.proposals
    .map((p, pi) => {
      const chips = p.colors
        .map((c, i) => {
          const s = state.basis[i];
          const same = c === s.hex;
          return `
          <li class="pair${s.locked ? " is-locked" : ""}">
            <span class="was" style="--c:${s.hex}" title="Yours: ${s.hex}"></span>
            ${
              s.locked
                ? `<span class="now" style="--c:${c}" title="Locked: ${c}"></span>`
                : `<button type="button" class="now" style="--c:${c}" data-keep="${pi}:${i}" title="${same ? "Unchanged" : `Keep ${c} and lock it`} (change ${p.shifts[i].toFixed(1)})"><span class="sr">Keep ${c} for color ${i + 1}</span></button>`
            }
            <span class="code">${c}</span>
          </li>`;
        })
        .join("");
      return `
        <li class="proposal${pi === state.selected ? " is-selected" : ""}" data-p="${pi}">
          <div class="p-head">
            <button type="button" class="p-name" data-show="${pi}" aria-pressed="${pi === state.selected}" title="Matsuda type ${p.code}. Show on the wheel">${p.name}</button>
            <span class="p-shift" title="How far the colors moved from yours, in OKLab ×100. About 1 is just visible.">change ${p.total_shift.toFixed(1)}</span>
            <button type="button" class="use" data-use="${pi}">Use all</button>
          </div>
          <ol class="pairs">${chips}</ol>
        </li>`;
    })
    .join("");
}

listEl.addEventListener("click", (e) => {
  const t = (e.target as HTMLElement).closest("button");
  if (!t) return;
  const d = t.dataset;
  if (d.show !== undefined) {
    select(Number(d.show));
  } else if (d.use !== undefined) {
    const p = state.proposals[Number(d.use)];
    state.palette = p.colors.map((hex, i) => ({ hex, locked: state.basis[i].locked }));
    say(`Using ${p.name.toLowerCase()}.`);
    changed();
  } else if (d.keep !== undefined) {
    const [pi, i] = d.keep.split(":").map(Number);
    const hex = state.proposals[pi].colors[i];
    state.palette = state.basis.map((s) => ({ ...s }));
    state.palette[i] = { hex, locked: true };
    say(`Kept ${hex} and locked it.`);
    changed();
  }
});

listEl.addEventListener("pointerover", (e) => {
  const li = (e.target as HTMLElement).closest<HTMLElement>(".proposal");
  if (li) select(Number(li.dataset.p), false);
});
listEl.addEventListener("focusin", (e) => {
  const li = (e.target as HTMLElement).closest<HTMLElement>(".proposal");
  if (li) select(Number(li.dataset.p), false);
});

function select(i: number, sticky = true) {
  if (i === state.selected && !sticky) return;
  state.selected = i;
  listEl.querySelectorAll<HTMLElement>(".proposal").forEach((li) => {
    const on = Number(li.dataset.p) === i;
    li.classList.toggle("is-selected", on);
    li.querySelector(".p-name")?.setAttribute("aria-pressed", String(on));
  });
  fitsEl.value = String(i);
  draw();
  if (state.tab === "new") refreshSuggestions();
}

// ---------- drawing ----------

function draw() {
  const p = state.proposals[state.selected];
  const locked = state.basis.map((s) => s.locked);
  const colorsBefore = state.basis.map((s) => s.hex);
  drawWheel(wheelEl, {
    ring,
    sectors: p?.sectors ?? [],
    before: state.before,
    after: p?.lch ?? state.before,
    colorsBefore,
    colorsAfter: p?.colors ?? colorsBefore,
    locked,
    extra: state.tab === "new" ? state.suggestionsLch : [],
    extraColors: state.tab === "new" ? state.suggestions : [],
  });
  const lch = p?.lch ?? state.before;
  drawValues(
    valuesEl,
    lch.map((c) => c.l),
    p?.colors ?? colorsBefore,
    locked,
  );
}

new ResizeObserver(() => draw()).observe(wheelEl);

// ---------- compute ----------

let timer = 0;
let shownError: string | null = null;
let ticket = 0;
function schedule() {
  clearTimeout(timer);
  timer = window.setTimeout(compute, 40);
}

async function compute() {
  const mine = ++ticket;
  const palette = state.palette.map((s) => ({ ...s }));
  if (!palette.length) {
    state.proposals = [];
    state.basis = [];
    state.before = [];
    state.error = null;
    renderProposals();
    statusEl.textContent = "Add a color, or paste a few hex codes.";
    renderFits();
    await refreshExtras();
    draw();
    return;
  }
  try {
    const [before, proposals] = await Promise.all([
      describe(palette.map((s) => s.hex)),
      harmonize(palette, state.settings),
    ]);
    if (mine !== ticket) return;
    state.before = before;
    state.basis = palette;
    state.proposals = proposals;
    state.error = null;
    state.selected = Math.min(state.selected, proposals.length - 1);
    if (shownError && statusEl.textContent === shownError) statusEl.textContent = "";
    shownError = null;
  } catch (err) {
    if (mine !== ticket) return;
    state.proposals = [];
    state.basis = palette;
    state.before = await describe(palette.map((s) => s.hex)).catch(() => []);
    state.error = /locked colors/.test(String(err))
      ? "These locked colors don't fit one harmony together. Unlock one of them."
      : String(err);
  }
  renderProposals();
  renderFits();
  await refreshExtras();
  draw();
}

function changed() {
  persist();
  renderPalette();
  schedule();
}

// ---------- header actions ----------

async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}

document.querySelector(".tools")!.addEventListener("click", async (e) => {
  const t = (e.target as HTMLElement).closest<HTMLButtonElement>("button[data-act]");
  if (!t) return;
  const hexes = state.palette.map((s) => s.hex);
  try {
    switch (t.dataset.act) {
      case "open": {
        const found = await openPalette();
        if (!found) return;
        if (!found.length) return say("No colors found in that file.");
        setPalette(found);
        say(found.length > MAX_COLORS ? `Opened the first ${MAX_COLORS} of ${found.length} colors.` : `Opened ${found.length} colors.`);
        break;
      }
      case "save":
        if (!hexes.length) return say("Nothing to save yet.");
        if (await savePalette(hexes)) say("Saved.");
        break;
      case "copy":
        if (!hexes.length) return say("Nothing to copy yet.");
        say((await copyText(hexes.join("\n"))) ? "Copied." : "The clipboard is not available.");
        break;
      case "clear":
        state.palette = [];
        changed();
        break;
    }
  } catch (err) {
    say(String(err));
  }
});

function setPalette(hexes: string[]) {
  state.palette = hexes.slice(0, MAX_COLORS).map((hex) => ({ hex, locked: false }));
  state.selected = 0;
  changed();
}

document.addEventListener("paste", async (e) => {
  const target = e.target as HTMLElement;
  if (target instanceof HTMLInputElement && target.type !== "range") return;
  const text = e.clipboardData?.getData("text") ?? "";
  const found = await parseColors(text.includes("#") ? text : text.replace(/\b([0-9a-f]{6})\b/gi, "#$1"));
  if (!found.length) return;
  e.preventDefault();
  if (found.length === 1) {
    if (state.palette.length >= MAX_COLORS) return say(`${MAX_COLORS} colors at most.`);
    state.palette.push({ hex: found[0], locked: false });
    changed();
    say(`Added ${found[0]}.`);
  } else {
    setPalette(found);
    say(found.length > MAX_COLORS ? `Pasted the first ${MAX_COLORS} of ${found.length} colors.` : `Pasted ${found.length} colors.`);
  }
});

// ---------- tabs ----------

const tabButtons = [...document.querySelectorAll<HTMLButtonElement>("[role=tab]")];

function renderTabs() {
  for (const b of tabButtons) {
    const on = b.dataset.tab === state.tab;
    b.setAttribute("aria-selected", String(on));
    b.tabIndex = on ? 0 : -1;
    document.getElementById(`panel-${b.dataset.tab}`)!.hidden = !on;
  }
}

function setTab(tab: Tab, focus = false) {
  state.tab = tab;
  persist();
  renderTabs();
  if (focus) document.getElementById(`tab-${tab}`)!.focus();
  refreshExtras().then(draw);
}

const tabsEl = document.querySelector<HTMLElement>(".tabs")!;
tabsEl.addEventListener("click", (e) => {
  const b = (e.target as HTMLElement).closest<HTMLButtonElement>("[role=tab]");
  if (b) setTab(b.dataset.tab as Tab);
});
tabsEl.addEventListener("keydown", (e) => {
  const i = TABS.indexOf(state.tab);
  const keys: Record<string, number> = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: TABS.length - 1 };
  const next = keys[e.key];
  if (next === undefined) return;
  e.preventDefault();
  setTab(TABS[(next + TABS.length) % TABS.length], true);
});

// ---------- new colors ----------

function addColor(hex: string) {
  if (state.palette.length >= MAX_COLORS) return say(`${MAX_COLORS} colors at most.`);
  state.palette.push({ hex, locked: false });
  say(`Added ${hex}.`);
  changed();
}

function renderFits() {
  fitsEl.innerHTML = state.proposals.map((p, i) => `<option value="${i}">${p.name}</option>`).join("");
  fitsEl.value = String(state.selected);
  fitsEl.disabled = !state.proposals.length;
}

fitsEl.addEventListener("change", () => select(Number(fitsEl.value)));

let suggestTicket = 0;
async function refreshSuggestions() {
  const mine = ++suggestTicket;
  const p = state.proposals[state.selected];
  let found: string[] = [];
  let lch: Lch[] = [];
  if (p) {
    // Stay clear of both your colors and the harmonized ones.
    const existing = [...new Set([...state.basis.map((s) => s.hex), ...p.colors])];
    found = await suggestColors(existing, p.sectors, SUGGEST_COUNT, state.seed);
    lch = await describe(found);
  }
  if (mine !== suggestTicket) return;
  state.suggestions = found;
  state.suggestionsLch = lch;
  renderOffers();
  draw();
}

function renderOffers() {
  const full = state.palette.length >= MAX_COLORS;
  offersEl.innerHTML = state.suggestions
    .map(
      (c) => `
      <li class="offer">
        <button type="button" class="offer-chip" style="--c:${c}" data-add="${c}" ${full ? "disabled" : ""} title="Add ${c} to the palette"><span class="sr">Add ${c} to the palette</span></button>
        <span class="code">${c}</span>
      </li>`,
    )
    .join("");
}

offersEl.addEventListener("click", (e) => {
  const b = (e.target as HTMLElement).closest<HTMLButtonElement>("[data-add]");
  if (b) addColor(b.dataset.add!);
});

document.getElementById("shuffle")!.addEventListener("click", () => {
  state.seed += 1;
  refreshSuggestions();
});

// ---------- shading ----------

const LIGHTS: Light[] = ["warm", "neutral", "cool"];
const segEl = document.querySelector<HTMLElement>(".seg")!;

async function refreshRamps() {
  const hexes = state.basis.map((s) => s.hex);
  state.ramps = hexes.length ? await shade(hexes, state.light) : [];
  renderRamps();
}

function renderRamps() {
  for (const b of segEl.querySelectorAll<HTMLButtonElement>("[data-light]")) {
    const on = b.dataset.light === state.light;
    b.setAttribute("aria-checked", String(on));
    b.tabIndex = on ? 0 : -1;
  }
  const full = state.palette.length >= MAX_COLORS;
  const cell = (c: string, label: string) =>
    `<button type="button" class="shade" style="--c:${c}" data-add="${c}" ${full ? "disabled" : ""} title="${label}: ${c}. Add to the palette"><span class="sr">Add ${label.toLowerCase()} ${c}</span></button>`;
  rampsEl.innerHTML = state.ramps
    .map(
      (r) => `
      <li class="ramp">
        ${r.highlights.map((c, i) => cell(c, i === 0 ? "Highlight" : "Light")).join("")}
        <span class="shade is-base" style="--c:${r.base}" title="Your color: ${r.base}"></span>
        ${r.shadows.map((c, i) => cell(c, ["Shade", "Shadow", "Deep shadow"][i])).join("")}
      </li>`,
    )
    .join("");
}

rampsEl.addEventListener("click", (e) => {
  const b = (e.target as HTMLElement).closest<HTMLButtonElement>("[data-add]");
  if (b) addColor(b.dataset.add!);
});

function setLight(light: Light, focus = false) {
  state.light = light;
  persist();
  refreshRamps().then(() => {
    if (focus) segEl.querySelector<HTMLElement>(`[data-light="${light}"]`)!.focus();
  });
}

segEl.addEventListener("click", (e) => {
  const b = (e.target as HTMLElement).closest<HTMLButtonElement>("[data-light]");
  if (b) setLight(b.dataset.light as Light);
});
segEl.addEventListener("keydown", (e) => {
  if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
  e.preventDefault();
  const i = LIGHTS.indexOf(state.light) + (e.key === "ArrowRight" ? 1 : -1);
  setLight(LIGHTS[(i + LIGHTS.length) % LIGHTS.length], true);
});

async function refreshExtras() {
  try {
    if (state.tab === "new") await refreshSuggestions();
    if (state.tab === "shading") await refreshRamps();
  } catch (err) {
    say(String(err));
  }
}

// ---------- start ----------

renderPalette();
renderSettings();
renderTabs();
hueRing(0.72, 0.12, 360)
  .then((r) => (ring = r))
  .finally(compute);
