# ASCII Wallpaper

A real-time procedural ASCII wallpaper suite powered by Rust/WebAssembly and WebGL, featuring the signature ASCII Knight alongside 29 animated ASCII scenes from [bas3line/ascii](https://github.com/bas3line/ascii), paired with a `Doto` dot-matrix odometer clock and realtime Kanpur weather.

**Live Site**: [https://asciiart-wallpaper.vercel.app](https://asciiart-wallpaper.vercel.app)

---

## Features

- **30 Animated ASCII Wallpapers**:
  - **ASCII Knight**: Procedural knight breathing and swaying simulation, multi-strand Bezier cloth physics for the wind-swept red cloak with tattering and embers, and depth-sorted procedural grass blades.
  - **29 `ascii.net` Scenes**: Alpine Dawn, Amer Fort, Aurora Fjord, Black Prism, Cloud Sea, Command City, Deep Reef, Desert Night, Earthrise, Gangaur Ghat, Jal Mahal, Jungle Falls, Kite Festival, Kyoto Dusk, Lake Pichola, Lantern Lake, Marine Drive, Misty Forest, Night Coast, Night Highway, Ocean Sunset, Prism City, Saturn Rise, Snow Train, Storm Plains, Taj Dawn, Tokyo Rain, Varanasi Ghats, and Volcano Night.
  - **Theme Switcher**: Top-right picker with color swatches, prev/next controls, keyboard navigation (`ArrowLeft` / `ArrowRight` or `[` / `]`), and `localStorage` persistence.
- **Rust/WASM + WebGL Performance Pipeline**:
  - Simulation logic for all 30 wallpapers is compiled from Rust (`wasm32-unknown-unknown`, release LTO) into 4 compact WebAssembly modules (`wasm/knight.wasm`, `wasm/scenes_a.wasm`, `wasm/scenes_b.wasm`, `wasm/scenes_c.wasm`) with zero per-frame heap allocations.
  - Shared WebGL2/WebGL1 renderer (`renderer/webgl-ascii.js`) with a 16x16 DPI-aware glyph atlas, single-upload `RGBA8` cell textures (`texSubImage2D`), shader-level `cover`/`contain` viewport fitting, and 3-pass FBO bloom for ASCII Knight.
  - Automatic 2D-canvas fallback if WebGL or WebAssembly is unavailable, plus automatic pause/resume on tab visibility, viewport intersection, page lifecycle, and Lively/Wallpaper Engine pause events.
- **Doto Odometer Clock & Realtime Weather**:
  - Unified `Doto` dot-matrix typeface across day (`// SUNDAY`), time, `AM`/`PM`, date, weather, and year, with a two-dot pulsing colon.
  - Vertical odometer roll animations on digit, date, and weather updates, plus click-to-preview on day, date, and year.
  - Click the time to toggle `12h` / `24h` format (persisted in `localStorage`).
  - Realtime Kanpur weather via Open-Meteo (`26.4499, 80.3319`), cached for 15 minutes and refreshable on click.
  - Borderless radial scrim behind the clock widget for legibility over bright scenes.

---

## Getting Started

### 1. Live Web App
Open [https://asciiart-wallpaper.vercel.app](https://asciiart-wallpaper.vercel.app) in any modern browser.

### 2. Local Development Server
Because the app loads ES modules (`renderer/webgl-ascii.js`) and `.wasm` binaries (`wasm/*.wasm`), serve the directory over HTTP rather than opening via `file://`:

Using Node.js:
```bash
npx serve .
```

Using Python:
```bash
python -m http.server 3000
```
Then open `http://localhost:3000`.

### 3. Rebuilding the Rust/WASM Modules (Optional)
Requires `rustup target add wasm32-unknown-unknown`:
```bash
cargo build --manifest-path rust/knight/Cargo.toml --target wasm32-unknown-unknown --release
cargo build --manifest-path rust/scenes-a/Cargo.toml --target wasm32-unknown-unknown --release
cargo build --manifest-path rust/scenes-b/Cargo.toml --target wasm32-unknown-unknown --release
cargo build --manifest-path rust/scenes-c/Cargo.toml --target wasm32-unknown-unknown --release
```

---

## Using as a Windows Live Wallpaper

### Method 1: Lively Wallpaper (Recommended)
1. Install **Lively Wallpaper** from the [Microsoft Store](https://apps.microsoft.com/detail/9ntm2qc6qws7) or [GitHub Releases](https://github.com/rocksdanister/lively/releases).
2. Click **Add Wallpaper (+)**.
3. Choose either:
   - **URL**: Paste `https://asciiart-wallpaper.vercel.app/` (include `https://` and avoid `www.`).
   - **File**: Browse and select `index.html` from this folder (keep `renderer/`, `wasm/`, and `themes/` alongside it).
4. Click **OK** to apply.

### Method 2: Wallpaper Engine (Steam)
1. Open Wallpaper Engine and go to **Wallpaper Editor** -> **Create Wallpaper**.
2. Select **Web Wallpaper** and point to `index.html` or enter `https://asciiart-wallpaper.vercel.app/`.
3. Save and apply.

---

## License

This project is open-source under the [MIT License](LICENSE). Scene themes in `themes/` and `rust/scenes-*` are adapted from [bas3line/ascii](https://github.com/bas3line/ascii) (MIT License).
