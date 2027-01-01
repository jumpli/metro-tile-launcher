//! Prebuilt Metro colour themes. Each theme ships four hand-picked, clean
//! swatches instead of blending a muddy palette, so the Start canvas, system
//! tiles and theme picker look crisp and contemporary.

use raylib_sys as rl;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub id: &'static str,
    pub en: &'static str,
    pub zh: &'static str,
    pub bg_top: &'static str,
    pub bg_bottom: &'static str,
    pub bar: &'static str,
    pub panel: &'static str,
    pub accent: &'static str,
    pub text: &'static str,
    pub text_soft: &'static str,
    pub text_dim: &'static str,
    pub chevron: &'static str,
    pub swatches: [&'static str; 4],
    pub light: bool,
}

/// 12 curated themes: classic black / white / blue, neon green, and 8 modern palettes.
pub const THEMES: [Theme; 12] = [
    Theme {
        id: "classic_black", en: "Classic Black", zh: "经典黑",
        bg_top: "#09090b", bg_bottom: "#18181b", bar: "#101014", panel: "#1c1c22",
        accent: "#3b82f6", text: "#fafafa", text_soft: "#d4d4d8", text_dim: "#8e8e98",
        chevron: "#ffffff", swatches: ["#3b82f6", "#6366f1", "#27272a", "#e4e4e7"], light: false,
    },
    Theme {
        id: "classic_white", en: "Classic White", zh: "经典白",
        bg_top: "#fafbfc", bg_bottom: "#e6ecf5", bar: "#ffffff", panel: "#ffffff",
        accent: "#0067c0", text: "#0f172a", text_soft: "#334155", text_dim: "#64748b",
        chevron: "#0067c0", swatches: ["#0078d4", "#00b4d8", "#ff6b6b", "#1e293b"], light: true,
    },
    Theme {
        id: "metro_blue", en: "Metro Blue", zh: "经典蓝",
        bg_top: "#001a4d", bg_bottom: "#0078d7", bar: "#00153f", panel: "#0b2a5b",
        accent: "#00a2ff", text: "#ffffff", text_soft: "#dceeff", text_dim: "#a5cdf5",
        chevron: "#ffffff", swatches: ["#0078d4", "#00b4d8", "#4361ee", "#f72585"], light: false,
    },
    Theme {
        id: "neon_green", en: "Neon Green", zh: "荧光绿",
        bg_top: "#050b08", bg_bottom: "#0a2918", bar: "#07140d", panel: "#0d2217",
        accent: "#b8ff2c", text: "#f0ffe6", text_soft: "#c8f7a8", text_dim: "#7ec96a",
        chevron: "#b8ff2c", swatches: ["#b8ff2c", "#00ff9d", "#00d4ff", "#1b4332"], light: false,
    },
    Theme {
        id: "cyan_teal", en: "Aqua Cyan", zh: "青碧",
        bg_top: "#031924", bg_bottom: "#064e63", bar: "#042231", panel: "#083444",
        accent: "#22d3ee", text: "#ecfeff", text_soft: "#bdf2f8", text_dim: "#7ccad8",
        chevron: "#22d3ee", swatches: ["#22d3ee", "#2dd4bf", "#38bdf8", "#0e7490"], light: false,
    },
    Theme {
        id: "sunset_orange", en: "Coral Sunset", zh: "珊瑚日落",
        bg_top: "#1f0a0a", bg_bottom: "#6b1d1d", bar: "#2c0d0d", panel: "#451414",
        accent: "#ff6b35", text: "#fff4ec", text_soft: "#ffd5bf", text_dim: "#e6a58e",
        chevron: "#ff6b35", swatches: ["#ff6b35", "#ff9f1c", "#ff4d6d", "#8338ec"], light: false,
    },
    Theme {
        id: "crimson", en: "Cherry Crimson", zh: "绯红",
        bg_top: "#1a0510", bg_bottom: "#630a2c", bar: "#260718", panel: "#420b22",
        accent: "#ff2e63", text: "#fff0f5", text_soft: "#ffc2d4", text_dim: "#e394ae",
        chevron: "#ff2e63", swatches: ["#ff2e63", "#ff6b6b", "#f72585", "#7209b7"], light: false,
    },
    Theme {
        id: "violet", en: "Cyber Violet", zh: "暮紫",
        bg_top: "#100726", bg_bottom: "#3b117a", bar: "#170a35", panel: "#26114f",
        accent: "#a855f7", text: "#f5f0ff", text_soft: "#ddccff", text_dim: "#b89be8",
        chevron: "#a855f7", swatches: ["#a855f7", "#7c3aed", "#ec4899", "#38bdf8"], light: false,
    },
    Theme {
        id: "magenta", en: "Neon Pop", zh: "霓虹粉",
        bg_top: "#1b0520", bg_bottom: "#6b1060", bar: "#29082e", panel: "#440d43",
        accent: "#ff3cac", text: "#fff0fa", text_soft: "#ffc6ec", text_dim: "#e395cb",
        chevron: "#ff3cac", swatches: ["#ff3cac", "#f72585", "#ff9f1c", "#4cc9f0"], light: false,
    },
    Theme {
        id: "gold", en: "Champagne Gold", zh: "鎏金",
        bg_top: "#141005", bg_bottom: "#4a3508", bar: "#1d1607", panel: "#2e220a",
        accent: "#ffd166", text: "#fff9e8", text_soft: "#f6e6bd", text_dim: "#d8c48f",
        chevron: "#ffd166", swatches: ["#ffd166", "#f4a261", "#ff6b6b", "#264653"], light: false,
    },
    Theme {
        id: "slate", en: "Graphite", zh: "石板灰",
        bg_top: "#0f1419", bg_bottom: "#28323d", bar: "#161d24", panel: "#1f2933",
        accent: "#94a3b8", text: "#f1f5f9", text_soft: "#cbd5e1", text_dim: "#94a3b8",
        chevron: "#94a3b8", swatches: ["#94a3b8", "#38bdf8", "#a78bfa", "#334155"], light: false,
    },
    Theme {
        id: "sakura", en: "Sakura Light", zh: "樱粉亮色",
        bg_top: "#fff7fa", bg_bottom: "#ffe4ef", bar: "#ffffff", panel: "#ffffff",
        accent: "#f43f8e", text: "#3a1526", text_soft: "#6b3348", text_dim: "#9a677a",
        chevron: "#f43f8e", swatches: ["#f43f8e", "#fb7185", "#a78bfa", "#38bdf8"], light: true,
    },
];

pub fn by_id(id: Option<&str>) -> &'static Theme {
    id.and_then(|id| THEMES.iter().find(|t| t.id == id))
        .unwrap_or(&THEMES[2]) // Metro Blue by default
}

pub fn hex(s: &str) -> rl::Color {
    let n = u32::from_str_radix(s.strip_prefix('#').unwrap_or(s), 16).unwrap_or(0x0078d7);
    rl::Color { r: (n >> 16) as u8, g: (n >> 8) as u8, b: n as u8, a: 255 }
}

pub fn mix(a: rl::Color, b: rl::Color, f: f32) -> rl::Color {
    let f = f.clamp(0.0, 1.0);
    rl::Color {
        r: (a.r as f32 * (1.0 - f) + b.r as f32 * f) as u8,
        g: (a.g as f32 * (1.0 - f) + b.g as f32 * f) as u8,
        b: (a.b as f32 * (1.0 - f) + b.b as f32 * f) as u8,
        a: 255,
    }
}

pub fn shade(c: rl::Color, f: f32) -> rl::Color {
    rl::Color {
        r: (c.r as f32 * f).clamp(0.0, 255.0) as u8,
        g: (c.g as f32 * f).clamp(0.0, 255.0) as u8,
        b: (c.b as f32 * f).clamp(0.0, 255.0) as u8,
        a: c.a,
    }
}

/// Picks dark or light text so labels stay readable on any tile colour.
pub fn readable_text(c: rl::Color) -> rl::Color {
    let lum = (0.299 * c.r as f32 + 0.587 * c.g as f32 + 0.114 * c.b as f32) / 255.0;
    if lum > 0.62 {
        rl::Color { r: 14, g: 20, b: 26, a: 255 }
    } else {
        rl::Color { r: 255, g: 255, b: 255, a: 255 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ThemeColors {
    pub bg_top: rl::Color,
    pub bg_bottom: rl::Color,
    pub bar: rl::Color,
    pub panel: rl::Color,
    pub accent: rl::Color,
    pub text: rl::Color,
    pub text_soft: rl::Color,
    pub text_dim: rl::Color,
    pub chevron: rl::Color,
    pub swatches: [rl::Color; 4],
    pub tiles: [rl::Color; 10],
    pub light: bool,
}

impl Theme {
    pub fn colors(self) -> ThemeColors {
        let accent = hex(self.accent);
        let mut swatches = [accent; 4];
        for (i, s) in swatches.iter_mut().enumerate() {
            *s = hex(self.swatches[i]);
        }
        // Expand the four clean swatches into ten distinct tile colours using
        // subtle lightness shifts only — no muddy cross-blending.
        let mut tiles = [accent; 10];
        for (i, tile) in tiles.iter_mut().enumerate() {
            let base = swatches[i % 4];
            *tile = match i / 4 {
                0 => base,
                1 => shade(base, 0.78),
                _ => mix(base, WHITE_SOFT, 0.36),
            };
        }
        ThemeColors {
            bg_top: hex(self.bg_top),
            bg_bottom: hex(self.bg_bottom),
            bar: hex(self.bar),
            panel: hex(self.panel),
            accent,
            text: hex(self.text),
            text_soft: hex(self.text_soft),
            text_dim: hex(self.text_dim),
            chevron: hex(self.chevron),
            swatches,
            tiles,
            light: self.light,
        }
    }
}

const WHITE_SOFT: rl::Color = rl::Color { r: 235, g: 240, b: 250, a: 255 };

impl ThemeColors {
    pub fn tile(self, i: usize) -> rl::Color {
        self.tiles[i % self.tiles.len()]
    }

    pub fn shadow(self) -> rl::Color {
        if self.light {
            rl::Color { r: 90, g: 105, b: 125, a: 70 }
        } else {
            rl::Color { r: 0, g: 0, b: 0, a: 110 }
        }
    }

    pub fn tile_shadow(self) -> rl::Color {
        if self.light {
            rl::Color { r: 110, g: 125, b: 145, a: 55 }
        } else {
            rl::Color { r: 0, g: 12, b: 32, a: 110 }
        }
    }
}
