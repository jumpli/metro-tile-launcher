# Metro Tile Launcher

A Windows 8 Metro-inspired home launcher for Gizlet OS / XF45V. It turns the built-in menus into one live-tile workspace: no more switching between separate views.

## Live tiles

Tiles come in four sizes (Small, Medium, Wide, Large) and four animation styles:

- **Peek** — the front face slides up and a live status face slides in from below
- **Flip** — a 3D Y-axis flip between the app face and its live update
- **Cycle** — rotates through three faces
- **Static** — a calm, non-animated tile

Press **X** on a tile to open the Windows 8 style flyout menu and resize it, change its live animation, pin or unpin it, or open its details and Store page. Your layout is saved per profile in `GIZLET_SAVE_DIR/metro-tiles.json`.

## Everything fused into one screen

- **My Pocket** — Recent, All Apps and platform views
- **Store** — catalog, updates, downloads and featured picks
- **Now Playing** — background audio status
- **Quick device tiles** — volume, brightness, battery
- **Settings hub** — all 22 built-in system categories on one tile page
- **Controller search** — on-screen keyboard with live app results
- **Semantic Zoom** — zoom out to see all four groups (Pinned, Recent, All Apps, Discover) at once

## 12 colour themes

Switch at any time with **L2 / R2**, tap the **Theme** tile, or choose **Color theme** from the tile menu. Themes include Classic Black, Classic White, Metro Blue, Neon Green, Aqua Cyan, Coral Sunset, Cherry Crimson, Cyber Violet, Neon Pop, Champagne Gold, Graphite and Sakura Light. Each theme changes the Start canvas, status and hint bars, system tile accents, search keyboard, flyout menu and focus outline. Your choice is saved automatically.

## Lightweight frosted glass

Tiles use ~85% opaque frosted surfaces with a 1px specular rim and soft top sheen. The blurred light blooms and chevrons are pre-baked once per theme into a single backdrop texture (one blit per frame) — no real-time Gaussian blur or extra FBO pass — so XF45V stays at 60 FPS with negligible extra load. If render textures are unavailable, the same soft backdrop is drawn directly as a fallback.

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

## Notes

This is a custom home launcher and does not run games itself: it asks the Gizlet OS host proxy to launch apps or open system pages, then exits immediately. It uses `gizlet-device-input`, so your personal controller mapping from `gizlet.io/controllers` applies here too.
