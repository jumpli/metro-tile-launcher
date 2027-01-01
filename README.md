# Metro Tile Launcher

A Windows 8 Metro-inspired home launcher for **Gizlet OS / XF45V**. It fuses My Pocket, Store, Now Playing, quick device controls, controller-driven search and all 22 built-in Settings categories into one live-tile workspace, with 12 curated colour themes and dedicated Metro geometric icons for every system feature.

It is a custom home launcher: it never runs games itself. It asks the Gizlet OS host proxy (`GIZLET_HOST_SOCK`) to launch apps or open system pages and exits immediately.

## Features

- **Live tiles** in four sizes (Small, Medium, Wide, Large) and four animations: `Peek` (vertical slide), `Flip` (3D Y-axis flip), `Cycle` (three faces) and `Static`.
- **Semantic Zoom** (Y): zoom out to see all four groups — Pinned, Recent, All Apps, Discover — and jump between them.
- **Tile flyout menu** (X): resize, change live style, pin/unpin, app details, Store page. Layout and preferences are saved per profile in `GIZLET_SAVE_DIR/metro-tiles.json`.
- **Settings hub**: all 22 system categories (`gizlet_launcher::app::Category`) as Metro tiles, each with its own two-tone icon and current status value.
- **12 colour themes**: Classic Black, Classic White, Metro Blue, Neon Green, Aqua Cyan, Coral Sunset, Cherry Crimson, Cyber Violet, Neon Pop, Champagne Gold, Graphite and Sakura Light. Switch with `L2 / R2`, the **Theme** tile, or the flyout menu; the choice is saved automatically and recolours the canvas, bars, system tiles, icons, search keyboard and focus outlines together.
- **Theme-aware Metro icons**: every system feature and Settings category uses a dedicated geometric glyph (panes, speaker, sun, battery, gear, palette dots, dual rings, store bag, update arrow, magnifier, profile, home, scan, signal arcs, star, diamond) drawn with a contrast-safe foreground plus the live theme accent — no Win98-style outlined boxes.
- **Lightweight frosted glass**: the soft light blooms and chevrons are pre-baked once per theme into a render texture (one texture blit per frame), while tiles use ~85% opaque surfaces with a 1px specular rim and top sheen. No per-frame Gaussian blur or extra FBO pass, so XF45V stays at 60 FPS; if the GPU lacks framebuffer support, the identical soft backdrop is drawn directly as a fallback.
- **Full Gizlet input**: reads `gizlet-device-input` so player key mappings apply; supports D-pad, sticks and triggers.

## Controls

| Button | Action |
| --- | --- |
| D-pad / left stick | Move tile focus |
| A | Open focused tile |
| B | Back |
| X | Tile options / search |
| Y | Semantic Zoom |
| L1 / R1 | Previous / next group |
| L2 / R2 | Previous / next theme |
| Start | Launch focused app / confirm |
| Select | Return to the built-in launcher |

## Development

Toolchain: Rust stable (edition 2021), `aarch64-unknown-linux-gnu` target, Python 3.11+, and either `zig` 0.17.1 or `gcc-aarch64-linux-gnu`. The device build links Gizlet runtime 1's `libraylib.so` (raylib 6.0); set `GIZLET_RAYLIB_LIB` to the folder containing it.

| Command | Does |
| --- | --- |
| `./scripts/dev.sh run` | `cargo run --locked` (needs `GIZLET_HOST_SOCK`; start `gizlet host mock` on a device) |
| `./scripts/dev.sh build` | `cargo build --locked` |
| `./scripts/dev.sh test` | `cargo test --locked` |
| `./scripts/dev.sh package` | Cross-compiles with `--features gizlet-os` and writes `dist/*.gzl` |

Deterministic Store screenshots can be captured with `GIZLET_HOST_SOCK` set to a mock host, `GIZLET_FONT_DIR` pointing at a TTF font, `METRO_THEME=<theme-id>` and `--shot <scene> store/<file>.png` (scenes: `home`, `live`, `settings`, `zoom`, `themes`, `search`, `menu`).

### Why there is no web package

This app implements the native Gizlet OS launcher host protocol (`GIZLET_HOST_SOCK` JSON lines) and reads evdev controller input through `gizlet-device-input/evdev`; it has no browser runtime and cannot be played in the gizlet.io web player.

## Key files

- `src/main.rs` — host session, input handling, pages, screenshots
- `src/model.rs` — tile model and fusion of built-in menus
- `src/theme.rs` — 12 curated themes and contrast-aware colours
- `src/render.rs` — Metro canvas, Peek/Flip/Cycle animations, geometric glyphs, Semantic Zoom, Settings hub, theme picker
- `src/layout.rs` — adaptive 8-column grid and D-pad navigation
- `src/save.rs` — per-profile tile preferences and theme
- `src/host.rs`, `src/audio.rs`, `src/store.rs` — adapted from `gizlet/gizlet/skill`'s `launcher-sample` (MIT)
- `scripts/package.sh`, `scripts/pack.py`, `scripts/zig-cc` — adapted from the same launcher sample (MIT)

## License

MIT — see [LICENSE](LICENSE). Fonts used for Store screenshots are not shipped in the package.
