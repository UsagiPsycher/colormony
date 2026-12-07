# Colormony

Colormony is a desktop tool that harmonizes a color palette. You put in rough colors, for example a skin tone, a shirt and a sky. You lock the ones you want to keep, and Colormony shows the smallest change to the other colors that makes the palette fit each classic harmony type. It works offline and gives the same result for the same input.

![Colormony with a six-color palette, the sky blue and a yellow locked, and three proposed harmonies](docs/screenshot.png)

## Use

1. Add colors with the + chip, type hex codes, or paste a list of hex codes anywhere (Ctrl+V). Open… reads `.gpl` palettes and any text file that contains `#rrggbb` codes.
2. Look at the proposals. Each one keeps your locked colors and moves the others into one harmony type. The top half of each chip shows your color and the bottom half shows the proposed color. Proposals are sorted by how much they change the palette.
3. Click a proposed color to keep it. Colormony locks it and recomputes the other colors around it. Use all takes the whole proposal.
4. Save .gpl writes a palette that GIMP, Krita, Inkscape and Aseprite can open. Copy hex copies the codes.

The wheel shows the selected harmony. Gray wedges are the hue zones and lines show how far each color moved. Squares are locked colors. The bar next to the wheel shows lightness (value).

Settings:

- **Pull to center**: at 0, hues move just inside the harmony zone. At 100, they move to the middle of it.
- **Shared light**: mixes a little of the locked colors into the others, the way one colored light or a glaze ties a painting together.
- **Value spacing**: the smallest lightness gap between two colors, so that no two colors read as the same value.

## How it works

All math is done in OKLCH ([Ottosson, 2020](https://bottosson.github.io/posts/oklab/)), where equal distances look roughly equally different.

The hue zones are Matsuda's harmony types (i, V, L, I, T, Y, X), as used in Cohen-Or et al., *Color Harmonization*, SIGGRAPH 2006. For each type, Colormony tries every rotation in 0.5° steps. It keeps the rotations where every locked color sits inside a zone, then picks the one that needs the smallest total move for the free colors, weighted by chroma. Grays have no hue, so they are not moved around the wheel. Results that leave the sRGB gamut have their chroma reduced while keeping hue and lightness.

The algorithm is in `crates/colormony-core` and has no dependencies. The desktop app is Tauri 2 (`src-tauri`) with a TypeScript front end (`src`).

## Build

You need Rust (stable) and Node.js 20 or later.

**Windows**: run `build.bat`. The output is `target\release\colormony.exe`, a single portable file. WebView2 is already part of Windows 10 and 11.

**Linux**: install the WebKitGTK headers, then run `./build.sh`. On Debian or Ubuntu:

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libxdo-dev libssl-dev build-essential
./build.sh            # target/release/colormony
./build.sh --bundle   # .deb and AppImage in target/release/bundle/
```

Development: `npm install`, then `npx tauri dev`. Tests for the algorithm: `cargo test -p colormony-core`.
