# Metro Tile Launcher

A Windows 8 Metro-style home launcher for Gizlet OS / XF45V with live tiles, semantic zoom, 12 themes and theme-matched geometric icons. Setup, controls and key files are in [README.md](README.md).

## Commands

Run these from the repository root. `./scripts/dev.sh test` must pass before each commit. Also run `./scripts/dev.sh package` after changing the build, packaging, assets or `gizlet.toml`.

| Command | Does |
| --- | --- |
| `./scripts/dev.sh run` | Runs the desktop prototype with `GIZLET_HOST_SOCK` connected to a Gizlet host proxy (or `gizlet host mock`) |
| `./scripts/dev.sh build` | `cargo build --locked` for the local host |
| `./scripts/dev.sh test` | `cargo test --locked` |
| `./scripts/dev.sh package` | Cross-compiles `--features gizlet-os` and writes `dist/*.gzl` |

## Gizlet rules

- `gizlet.toml` describes the app for the Store and devices, as the [format specification](https://github.com/gizlet/gizlet/blob/main/docs/gizlet-toml.md) defines. Keep `id`, the package targets and the save layout compatible with released versions.
- Keep `version` plain, without a `-` or `+` suffix. Follow the project's [publishing route](https://github.com/gizlet/skill/blob/main/skills/gizlet-dev/references/release.md). Confirm the intended release and channel before publishing.
- Design for the handheld's D-pad, A, B, L1/R1 (groups) and L2/R2 (themes) on every screen. Lay out from the screen's actual size (`Metrics::new`), never a fixed resolution: the same package runs on every Gizlet OS handheld and desktop windows of any size. Check at least 640×480, 1024×768 and a non-4:3 screen such as 720×720. Confirm and back follow the Launcher's A/B setting in `GIZLET_SWAP_AB`.
- Read keyboard and controllers through `gizlet-device-input` (`gizlet/skill`'s `references/desktop-input.md`), which applies the player's mapping everywhere. Do not add a key table of the app's own.
- This is a native launcher with no web target; it requires `GIZLET_HOST_SOCK` and evdev input, so it cannot run in the gizlet.io browser player.
- Keep personal state under `GIZLET_SAVE_DIR` (`metro-tiles.json`). Choose localized text from `GIZLET_HOST_SOCK`'s hello profile language.
- Ship only code and assets the project may redistribute. Record each third-party asset in `ASSETS.md` and keep license notices of copied code (`src/host.rs`, `src/audio.rs`, `src/store.rs`, `scripts/*` come from `gizlet/skill`'s MIT launcher sample).
- Keep `README.md` and this file current when commands, controls, structure or rules change.

Started with [gizlet/skill](https://github.com/gizlet/skill) at v0.28.0. Use its migration guide to adopt newer conventions.
