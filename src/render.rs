//! Windows 8 Metro rendering: themed Start canvas, variable-size live tiles,
//! Peek / Flip / Cycle animations, press tilt, Semantic Zoom, settings hub,
//! theme picker, search keyboard and tile flyout menu.

use crate::layout::{Metrics, Placed};
use crate::model::{GROUPS, SETTINGS_CATEGORIES, Tile};
use crate::save::LiveStyle;
use crate::theme::{self, ThemeColors};
use raylib_sys as rl;
use serde_json::Value;
use std::collections::BTreeSet;
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;

pub const BLACK: rl::Color = rl::Color { r: 0, g: 0, b: 0, a: 255 };
pub const WHITE: rl::Color = rl::Color { r: 255, g: 255, b: 255, a: 255 };

pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn with_alpha(c: rl::Color, a: u8) -> rl::Color {
    rl::Color { r: c.r, g: c.g, b: c.b, a }
}

pub use theme::shade;

pub fn rect(x: f32, y: f32, w: f32, h: f32, c: rl::Color) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    unsafe { rl::DrawRectangle(x as i32, y as i32, w as i32, h as i32, c) }
}

pub fn border(x: f32, y: f32, w: f32, h: f32, px: f32, c: rl::Color) {
    unsafe { rl::DrawRectangleLinesEx(rl::Rectangle { x, y, width: w, height: h }, px, c) }
}

pub fn triangle(a: (f32, f32), b: (f32, f32), c: (f32, f32), color: rl::Color) {
    unsafe {
        rl::DrawTriangle(
            rl::Vector2 { x: a.0, y: a.1 },
            rl::Vector2 { x: b.0, y: b.1 },
            rl::Vector2 { x: c.0, y: c.1 },
            color,
        )
    }
}

/// Gizlet Sans from `GIZLET_FONT_DIR`; its atlas is rebuilt as new characters appear.
pub struct Fonts {
    path: Option<CString>,
    chars: BTreeSet<char>,
    font: Option<rl::Font>,
}

impl Fonts {
    pub fn new() -> Fonts {
        let path = std::env::var_os("GIZLET_FONT_DIR")
            .map(|dir| std::path::PathBuf::from(dir).join("GizletSans-Regular.ttf"))
            .filter(|path| path.is_file())
            .and_then(|path| CString::new(path.as_os_str().as_bytes()).ok());
        Fonts { path, chars: BTreeSet::from(['?']), font: None }
    }

    pub fn learn<'a>(&mut self, texts: impl IntoIterator<Item = &'a str>) {
        let Some(path) = &self.path else { return };
        let known = self.chars.len();
        for text in texts {
            self.chars.extend(text.chars().filter(|c| !c.is_control()));
        }
        if self.font.is_some() && self.chars.len() == known {
            return;
        }
        let mut codepoints: Vec<i32> = self.chars.iter().map(|c| *c as i32).collect();
        unsafe {
            let font = rl::LoadFontEx(path.as_ptr(), 32, codepoints.as_mut_ptr(), codepoints.len() as i32);
            if font.texture.id == 0 {
                return;
            }
            rl::SetTextureFilter(font.texture, rl::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
            if let Some(old) = self.font.replace(font) {
                rl::UnloadFont(old);
            }
        }
    }

    pub fn measure(&self, s: &str, size: f32) -> f32 {
        let text = CString::new(s).unwrap_or_default();
        unsafe {
            match self.font {
                Some(font) => rl::MeasureTextEx(font, text.as_ptr(), size, 1.0).x,
                None => rl::MeasureText(text.as_ptr(), size as i32) as f32,
            }
        }
    }

    pub fn fit(&self, s: &str, width: f32, size: f32) -> String {
        let mut out = s.to_string();
        while !out.is_empty() && self.measure(&out, size) > width {
            out.pop();
        }
        out
    }

    pub fn text(&self, s: &str, x: f32, y: f32, size: f32, color: rl::Color) {
        let text = CString::new(s.replace('\0', "")).unwrap_or_default();
        unsafe {
            match self.font {
                Some(font) => rl::DrawTextEx(
                    font,
                    text.as_ptr(),
                    rl::Vector2 { x, y },
                    size,
                    1.0,
                    color,
                ),
                None => rl::DrawText(text.as_ptr(), x as i32, y as i32, size as i32, color),
            }
        }
    }

    pub fn unload(&mut self) {
        if let Some(font) = self.font.take() {
            unsafe { rl::UnloadFont(font) }
        }
    }
}

fn hash(s: &str) -> f32 {
    let mut h: u32 = 2166136261;
    for b in s.bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    (h % 1000) as f32 / 1000.0
}

/// Pre-baked frosted backdrop. The gradient, soft light blooms and diagonal
/// chevrons are rendered once per theme/size into an offscreen texture, so each
/// frame costs a single texture blit — no per-frame blur, no extra GPU passes.
pub struct FrostedBackdrop {
    target: Option<rl::RenderTexture2D>,
    w: i32,
    h: i32,
    theme_id: &'static str,
}

impl FrostedBackdrop {
    pub fn new() -> Self {
        FrostedBackdrop { target: None, w: 0, h: 0, theme_id: "" }
    }

    /// Called inside `BeginDrawing()` (raylib's BeginTextureMode switches the
    /// active framebuffer). Only re-bakes when the theme or size changes.
    pub fn ensure(&mut self, m: &Metrics, tc: &ThemeColors, theme_id: &'static str) {
        let w = m.w as i32;
        let h = m.h as i32;
        if w <= 0 || h <= 0 {
            return;
        }
        if self.target.is_some() && self.w == w && self.h == h && self.theme_id == theme_id {
            return;
        }
        self.unload();
        let target = unsafe { rl::LoadRenderTexture(w, h) };
        if target.id == 0 || target.texture.id == 0 || !unsafe { rl::rlFramebufferComplete(target.id) } {
            if target.id != 0 {
                unsafe { rl::UnloadRenderTexture(target) }
            }
            return;
        }
        unsafe {
            rl::BeginTextureMode(target);
            rl::ClearBackground(tc.bg_top);
            let bands = 36;
            for i in 0..bands {
                let f = i as f32 / bands as f32;
                let c = theme::mix(tc.bg_top, tc.bg_bottom, f);
                rect(0.0, m.h * f, m.w, m.h / bands as f32 + 1.0, c);
            }
            // Soft out-of-focus light blooms: what a frosted pane would blur.
            let blooms = [
                (m.w * 0.16, m.h * 0.22, m.w * 0.50, tc.accent, if tc.light { 18 } else { 34 }),
                (m.w * 0.84, m.h * 0.16, m.w * 0.44, tc.swatches[1], if tc.light { 14 } else { 26 }),
                (m.w * 0.72, m.h * 0.84, m.w * 0.56, tc.swatches[2], if tc.light { 14 } else { 28 }),
                (m.w * 0.28, m.h * 0.78, m.w * 0.42, tc.swatches[3], if tc.light { 12 } else { 24 }),
            ];
            for (bx, by, br, col, a) in blooms {
                rl::DrawCircleGradient(
                    rl::Vector2 { x: bx, y: by },
                    br,
                    with_alpha(col, a),
                    with_alpha(col, 0),
                );
            }
            let alpha = if tc.light { 18 } else { 9 };
            for i in -1..8 {
                let x = i as f32 * 180.0 * m.scale;
                let wd = 92.0 * m.scale;
                triangle((x, m.h), (x + wd, m.h), (x + wd * 1.6, 0.0), with_alpha(tc.chevron, alpha));
                triangle(
                    (x + wd * 0.55, m.h),
                    (x + wd * 1.55, m.h),
                    (x + wd * 2.15, 0.0),
                    with_alpha(tc.chevron, alpha / 2),
                );
            }
            rl::EndTextureMode();
        }
        self.target = Some(target);
        self.w = w;
        self.h = h;
        self.theme_id = theme_id;
    }

    pub fn draw(&self, m: &Metrics) -> bool {
        let Some(target) = self.target else { return false };
        // Render textures are Y-flipped in OpenGL, so use a negative-height source rect.
        unsafe {
            rl::DrawTextureRec(
                target.texture,
                rl::Rectangle { x: 0.0, y: 0.0, width: m.w, height: -m.h },
                rl::Vector2 { x: 0.0, y: 0.0 },
                WHITE,
            );
        }
        true
    }

    pub fn unload(&mut self) {
        if let Some(target) = self.target.take() {
            unsafe { rl::UnloadRenderTexture(target) }
        }
    }
}

/// Fallback Start canvas if render textures are unavailable: same soft blooms,
/// drawn directly instead of from a pre-baked texture.
pub fn draw_background(m: &Metrics, _t: f32, tc: &ThemeColors) {
    let bands = 24;
    for i in 0..bands {
        let f = i as f32 / bands as f32;
        let c = theme::mix(tc.bg_top, tc.bg_bottom, f);
        rect(0.0, m.h * f, m.w, m.h / bands as f32 + 1.0, c);
    }
    let blooms = [
        (m.w * 0.16, m.h * 0.22, m.w * 0.50, tc.accent, if tc.light { 18 } else { 34 }),
        (m.w * 0.84, m.h * 0.16, m.w * 0.44, tc.swatches[1], if tc.light { 14 } else { 26 }),
        (m.w * 0.72, m.h * 0.84, m.w * 0.56, tc.swatches[2], if tc.light { 14 } else { 28 }),
        (m.w * 0.28, m.h * 0.78, m.w * 0.42, tc.swatches[3], if tc.light { 12 } else { 24 }),
    ];
    for (bx, by, br, col, a) in blooms {
        unsafe {
            rl::DrawCircleGradient(
                rl::Vector2 { x: bx, y: by },
                br,
                with_alpha(col, a),
                with_alpha(col, 0),
            );
        }
    }
    let alpha = if tc.light { 18 } else { 9 };
    for i in -1..8 {
        let x = i as f32 * 180.0 * m.scale;
        let w = 92.0 * m.scale;
        triangle((x, m.h), (x + w, m.h), (x + w * 1.6, 0.0), with_alpha(tc.chevron, alpha));
        triangle(
            (x + w * 0.55, m.h),
            (x + w * 1.55, m.h),
            (x + w * 2.15, 0.0),
            with_alpha(tc.chevron, alpha / 2),
        );
    }
}

/// Frosted-glass surface: ~85% opaque so the baked soft backdrop bleeds through.
fn glass(bg: rl::Color, light: bool) -> rl::Color {
    with_alpha(bg, if light { 224 } else { 216 })
}

/// 1px specular rim + soft top sheen: the visual cue of frosted glass.
fn glass_rim(x: f32, y: f32, w: f32, h: f32, fg: rl::Color, s: f32, strong: bool) {
    let a = if strong { 110 } else { 68 };
    rect(x, y, w, 2.0 * s, with_alpha(fg, a));
    rect(x, y + 2.0 * s, w, 6.0 * s, with_alpha(fg, a / 5));
    rect(x, y + h - 1.0 * s, w, 1.0 * s, with_alpha(BLACK, 42));
    border(x + 0.5 * s, y + 0.5 * s, w - s, h - s, 1.0_f32.max(s), with_alpha(fg, if strong { 96 } else { 58 }));
}

pub fn clock_text() -> String {
    let out = std::process::Command::new("date").args(["+%H:%M"]).output().ok();
    out.and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "--:--".into())
}

pub fn draw_status_bar(m: &Metrics, status: &Value, fonts: &Fonts, zh: bool, other_audio: bool, section: &str, tc: &ThemeColors) {
    let s = m.scale;
    rect(0.0, 0.0, m.w, m.top, with_alpha(tc.bar, 238));
    rect(0.0, m.top - 1.0 * s, m.w, 1.0 * s, with_alpha(tc.text, 56));
    let title = if zh {
        format!("磁贴启动器 · {section}")
    } else {
        format!("METRO START · {section}")
    };
    fonts.text(&title, m.margin, 13.0 * s, 22.0 * s, tc.text);
    let battery = status["battery"]["percent"].as_u64().map(|v| format!("{v}%")).unwrap_or("--".into());
    let net = status["network"]["kind"].as_str().unwrap_or("offline");
    let volume = status["audio"]["volume"].as_u64().map(|v| format!("{v}")).unwrap_or("--".into());
    let bright = status["brightness"].as_u64().map(|v| format!("{v}")).unwrap_or("--".into());
    let mut parts = vec![
        clock_text(),
        battery,
        net.to_string(),
        format!("VOL {volume}"),
        format!("LUX {bright}"),
    ];
    if other_audio {
        parts.push(if zh { "后台播放中" } else { "BG AUDIO" }.into());
    }
    let line = parts.join("   ");
    let size = 15.0 * s;
    let w = fonts.measure(&line, size);
    fonts.text(
        &fonts.fit(&line, m.w - m.margin * 2.0 - 220.0 * s, size),
        m.w - m.margin - w.min(m.w - 240.0 * s),
        18.0 * s,
        size,
        tc.text_soft,
    );
}

pub fn draw_hint_bar(m: &Metrics, fonts: &Fonts, _zh: bool, hint: &str, tc: &ThemeColors) {
    let s = m.scale;
    rect(0.0, m.h - m.bottom, m.w, m.bottom, with_alpha(tc.bar, 238));
    rect(0.0, m.h - m.bottom, m.w, 1.0 * s, with_alpha(tc.text, 48));
    fonts.text(hint, m.margin, m.h - 24.0 * s, 14.0 * s, tc.text_dim);
}

fn draw_icon(icon: Option<rl::Texture2D>, x: f32, y: f32, size: f32) {
    if let Some(icon) = icon {
        unsafe {
            let src = rl::Rectangle { x: 0.0, y: 0.0, width: icon.width as f32, height: icon.height as f32 };
            let dst = rl::Rectangle { x, y, width: size, height: size };
            rl::DrawTexturePro(icon, src, dst, rl::Vector2 { x: 0.0, y: 0.0 }, 0.0, WHITE);
        }
    }
}

/// Maps a system feature or Settings category to a dedicated Metro glyph.
fn glyph_kind(key: &str) -> usize {
    match key {
        "sys.pocket" | "sys.all_home" | "home" | "profiles_apps" => 0,
        "sys.volume" | "sound" => 1,
        "sys.brightness" | "display" => 2,
        "sys.battery" | "battery" => 3,
        "sys.settings" | "sys.services" | "system" | "services" | "controls" => 4,
        "sys.theme" => 5,
        "sys.now_playing" => 6,
        "sys.store" | "store" | "assets" => 7,
        "sys.updates" | "downloads" => 8,
        "sys.search" | "sys.store_search" => 9,
        "sys.profiles" | "profiles" | "account" => 10,
        "sys.system_home" => 11,
        "sys.asset_scan" => 12,
        "wifi" | "network" | "nets" | "bluetooth" | "ssh" | "usb" => 13,
        "performance" | "runtimes" | "printers" => 15,
        _ => 14,
    }
}

/// Theme-aware accent tint that stays legible on the tile's own colour.
fn glyph_tint(tile_color: rl::Color, fg: rl::Color, tc: &ThemeColors) -> rl::Color {
    let dark_text = fg.r < 100;
    let mut tint = if dark_text {
        shade(tc.accent, 0.70)
    } else {
        theme::mix(tc.accent, WHITE, 0.28)
    };
    let distance = (tint.r as i32 - tile_color.r as i32).abs()
        + (tint.g as i32 - tile_color.g as i32).abs()
        + (tint.b as i32 - tile_color.b as i32).abs();
    if distance < 120 {
        tint = theme::mix(tint, fg, 0.55);
    }
    tint
}

/// Windows 8 Metro geometric glyph for every system feature. Each glyph is
/// two-tone (contrast-safe foreground + live theme accent) with a soft glow,
/// never an outlined window frame with horizontal lines.
fn draw_glyph(key: &str, x: f32, y: f32, size: f32, bg: rl::Color, tc: &ThemeColors) {
    let fg = theme::readable_text(bg);
    let tint = glyph_tint(bg, fg, tc);
    let cx = x + size * 0.5;
    let cy = y + size * 0.5;
    let r = size * 0.5;
    let s = (size / 96.0).clamp(0.45, 1.6);
    let solid = with_alpha(fg, 240);
    let accent = with_alpha(tint, 245);
    let soft = with_alpha(fg, 130);
    let line = (size * 0.075).max(2.0 * s);
    let center = rl::Vector2 { x: cx, y: cy };
    let v = |px: f32, py: f32| rl::Vector2 { x: px, y: py };

    unsafe {
        rl::DrawCircleGradient(center, r * 1.18, with_alpha(fg, 36), with_alpha(fg, 0));
        match glyph_kind(key) {
            // Four floating panes (Metro window mark, no enclosing frame)
            0 => {
                let ps = r * 0.62;
                let g = r * 0.18;
                for (i, (ox, oy)) in [(-1, -1), (1, -1), (-1, 1), (1, 1)].iter().enumerate() {
                    let px = cx + *ox as f32 * (ps + g) * 0.5 - ps * 0.5;
                    let py = cy + *oy as f32 * (ps + g) * 0.5 - ps * 0.5;
                    rect(px, py, ps, ps, if i == 3 { accent } else { solid });
                }
            }
            // Speaker with two acoustic arcs
            1 => {
                rect(cx - r * 0.76, cy - r * 0.22, r * 0.28, r * 0.44, solid);
                triangle((cx - r * 0.50, cy - r * 0.22), (cx - r * 0.12, cy - r * 0.54), (cx - r * 0.12, cy + r * 0.54), solid);
                rl::DrawRing(v(cx - r * 0.10, cy), r * 0.36, r * 0.36 + line, 305.0, 360.0, 0, accent);
                rl::DrawRing(v(cx - r * 0.10, cy), r * 0.36, r * 0.36 + line, 0.0, 55.0, 0, accent);
                rl::DrawRing(v(cx - r * 0.10, cy), r * 0.62, r * 0.62 + line * 0.8, 315.0, 360.0, 0, soft);
                rl::DrawRing(v(cx - r * 0.10, cy), r * 0.62, r * 0.62 + line * 0.8, 0.0, 45.0, 0, soft);
            }
            // Sun: solid core + accent corona + eight rays
            2 => {
                rl::DrawCircleV(center, r * 0.38, solid);
                rl::DrawRing(center, r * 0.52, r * 0.52 + line * 0.7, 0.0, 360.0, 0, accent);
                for k in 0..8 {
                    let a = k as f32 * std::f32::consts::TAU / 8.0;
                    let (dx, dy) = (a.cos(), a.sin());
                    rl::DrawLineEx(v(cx + dx * r * 0.68, cy + dy * r * 0.68), v(cx + dx * r * 0.92, cy + dy * r * 0.92), line * 0.8, soft);
                }
            }
            // Battery: solid body, terminal nub, themed charge bar
            3 => {
                rect(cx - r * 0.74, cy - r * 0.36, r * 1.20, r * 0.72, solid);
                rect(cx + r * 0.48, cy - r * 0.16, r * 0.16, r * 0.32, solid);
                rect(cx - r * 0.60, cy - r * 0.22, r * 0.56, r * 0.44, accent);
            }
            // Gear: ring, eight teeth, themed hub
            4 => {
                for k in 0..8 {
                    let a = k as f32 * std::f32::consts::TAU / 8.0;
                    let (dx, dy) = (a.cos(), a.sin());
                    rl::DrawLineEx(v(cx + dx * r * 0.56, cy + dy * r * 0.56), v(cx + dx * r * 0.88, cy + dy * r * 0.88), line * 1.5, solid);
                }
                rl::DrawRing(center, r * 0.30, r * 0.58, 0.0, 360.0, 0, solid);
                rl::DrawCircleV(center, r * 0.22, accent);
            }
            // Four theme dots
            5 => {
                let d = r * 0.22;
                for (i, (ox, oy)) in [(-1, -1), (1, -1), (-1, 1), (1, 1)].iter().enumerate() {
                    rl::DrawCircleV(
                        v(cx + *ox as f32 * r * 0.38, cy + *oy as f32 * r * 0.38),
                        d,
                        if i % 2 == 0 { accent } else { solid },
                    );
                }
            }
            // Interlocking dual rings
            6 => {
                let outer = r * 0.50;
                let inner = (outer - line * 1.4).max(1.0);
                rl::DrawRing(v(cx - r * 0.20, cy), inner, outer, 0.0, 360.0, 0, solid);
                rl::DrawRing(v(cx + r * 0.20, cy), inner, outer, 0.0, 360.0, 0, accent);
            }
            // Store bag: solid body + accent handle arc
            7 => {
                rect(cx - r * 0.58, cy - r * 0.24, r * 1.16, r * 0.82, solid);
                rl::DrawRing(v(cx, cy - r * 0.24), r * 0.28, r * 0.28 + line, 180.0, 360.0, 0, accent);
            }
            // Update: down arrow + accent cap
            8 => {
                triangle((cx - r * 0.42, cy - r * 0.08), (cx + r * 0.42, cy - r * 0.08), (cx, cy + r * 0.60), accent);
                rect(cx - r * 0.44, cy - r * 0.54, r * 0.88, line * 1.5, solid);
            }
            // Magnifier
            9 => {
                let lens = v(cx - r * 0.12, cy - r * 0.12);
                rl::DrawCircleV(lens, r * 0.50, with_alpha(fg, 45));
                rl::DrawRing(lens, r * 0.34, r * 0.34 + line * 1.5, 0.0, 360.0, 0, solid);
                rl::DrawLineEx(v(cx + r * 0.28, cy + r * 0.28), v(cx + r * 0.72, cy + r * 0.72), line * 1.6, accent);
            }
            // Profile: head + accent shoulders
            10 => {
                rl::DrawCircleV(v(cx, cy - r * 0.34), r * 0.28, solid);
                rl::DrawCircleSector(v(cx, cy + r * 0.74), r * 0.56, 180.0, 360.0, 0, accent);
            }
            // Home: accent roof + solid body
            11 => {
                triangle((cx, cy - r * 0.78), (cx - r * 0.70, cy - r * 0.06), (cx + r * 0.70, cy - r * 0.06), accent);
                rect(cx - r * 0.46, cy - r * 0.06, r * 0.92, r * 0.68, solid);
            }
            // Asset scan: four corner tiles + accent diamond
            12 => {
                let c = r * 0.18;
                for (ox, oy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                    rect(cx + ox as f32 * r * 0.74 - c * 0.5, cy + oy as f32 * r * 0.74 - c * 0.5, c, c, solid);
                }
                triangle((cx, cy - r * 0.36), (cx + r * 0.36, cy), (cx, cy + r * 0.36), accent);
                triangle((cx, cy - r * 0.36), (cx - r * 0.36, cy), (cx, cy + r * 0.36), accent);
            }
            // Connectivity: three concentric signal arcs + accent dot
            13 => {
                rl::DrawCircleV(v(cx - r * 0.44, cy + r * 0.48), r * 0.14, accent);
                for k in 0..3 {
                    let rad = r * (0.32 + k as f32 * 0.24);
                    rl::DrawRing(v(cx - r * 0.44, cy + r * 0.48), rad, rad + line, 270.0, 360.0, 0, solid);
                }
            }
            // Four-point star for performance / runtimes
            15 => {
                triangle((cx, cy - r * 0.88), (cx - r * 0.24, cy), (cx + r * 0.24, cy), solid);
                triangle((cx, cy + r * 0.88), (cx - r * 0.24, cy), (cx + r * 0.24, cy), solid);
                triangle((cx - r * 0.88, cy), (cx, cy - r * 0.24), (cx, cy + r * 0.24), accent);
                triangle((cx + r * 0.88, cy), (cx, cy - r * 0.24), (cx, cy + r * 0.24), accent);
            }
            // Default / app tiles without artwork: layered energy diamond
            _ => {
                triangle((cx, cy - r * 0.78), (cx + r * 0.66, cy), (cx, cy + r * 0.78), soft);
                triangle((cx, cy - r * 0.78), (cx - r * 0.66, cy), (cx, cy + r * 0.78), solid);
                rl::DrawCircleV(center, r * 0.20, accent);
            }
        }
    }
}

fn draw_face(
    tile: &Tile,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    face: usize,
    fonts: &Fonts,
    zh: bool,
    tc: &ThemeColors,
) {
    let s = (w / 200.0).clamp(0.42, 2.0);
    let wide = w > h * 1.4;
    let info = face == 1;
    let second = face == 2;
    let bg = if info {
        shade(tile.color, 0.80)
    } else if second {
        shade(tile.color, 1.14)
    } else {
        tile.color
    };
    let fg = theme::readable_text(bg);
    let fg_soft = theme::mix(fg, bg, 0.25);
    rect(x, y, w, h, glass(bg, tc.light));

    let pad = 10.0 * s;
    let icon_size = if wide {
        (h * 0.58).min(w * 0.28)
    } else {
        (w * 0.44).min(h * 0.44)
    };
    let icon_x = if wide { x + pad + 4.0 * s } else { x + (w - icon_size) / 2.0 };
    let icon_y = if wide {
        y + (h - icon_size) / 2.0
    } else {
        y + (h - icon_size) / 2.0 - 8.0 * s
    };

    if info {
        let label = if zh {
            match tile.live {
                LiveStyle::Cycle => "状态 · 点击打开",
                _ => "最近动态",
            }
        } else {
            match tile.live {
                LiveStyle::Cycle => "STATUS · OPEN",
                _ => "LIVE UPDATE",
            }
        };
        fonts.text(&fonts.fit(label, w - pad * 2.0, 12.0 * s), x + pad, y + pad, 12.0 * s, fg_soft);
        let info_text = if tile.info_face.is_empty() { &tile.name } else { &tile.info_face };
        fonts.text(&fonts.fit(info_text, w - pad * 2.0, 18.0 * s), x + pad, y + pad + 22.0 * s, 18.0 * s, fg);
        if !tile.subtitle.is_empty() && h > 110.0 * s {
            fonts.text(&fonts.fit(&tile.subtitle, w - pad * 2.0, 13.0 * s), x + pad, y + pad + 50.0 * s, 13.0 * s, fg_soft);
        }
    } else if second {
        fonts.text(&fonts.fit(&tile.name, w - pad * 2.0, 20.0 * s), x + pad, y + pad + 4.0 * s, 20.0 * s, fg);
        let info = if tile.info_face.is_empty() { &tile.name } else { &tile.info_face };
        fonts.text(&fonts.fit(info, w - pad * 2.0, 14.0 * s), x + pad, y + pad + 32.0 * s, 14.0 * s, fg_soft);
    } else {
        draw_icon(tile.icon, icon_x, icon_y, icon_size);
        if tile.icon.is_none() {
            draw_glyph(&tile.id, icon_x, icon_y, icon_size, tile.color, tc);
        }
        let label_x = if wide { x + pad * 2.0 + icon_size } else { x + pad };
        let label_w = if wide { w - (pad * 3.0 + icon_size) } else { w - pad * 2.0 };
        let label_y = if wide {
            y + (h - 20.0 * s) / 2.0
        } else {
            y + h - 32.0 * s
        };
        let name_size = if wide { 20.0 * s } else { (15.0 * s).max(13.0).min(w / 5.0) };
        fonts.text(&fonts.fit(&tile.name, label_w, name_size), label_x, label_y, name_size, fg);
        if wide && !tile.subtitle.is_empty() {
            fonts.text(
                &fonts.fit(&tile.subtitle, label_w, 13.0 * s),
                label_x,
                label_y + 23.0 * s,
                13.0 * s,
                fg_soft,
            );
        }
    }
    let _ = tc;
}

/// Draws a live tile with Windows 8 Peek/Flip/Cycle transitions and focus tilt.
pub fn draw_tile(
    tile: &Tile,
    p: &Placed,
    t: f32,
    focused: bool,
    press: f32,
    scroll: f32,
    m: &Metrics,
    fonts: &Fonts,
    zh: bool,
    tc: &ThemeColors,
) {
    let y = p.y - scroll;
    if y + p.h < m.top - 20.0 || y > m.h {
        return;
    }
    let s = m.scale;
    let lift = if focused { 1.0 + 0.035 * ease(press.max(0.25)) } else { 1.0 };
    let tilt = if focused { 1.0 - 0.06 * press } else { 1.0 };
    let w = p.w * lift * tilt;
    let h = p.h * lift;
    let x = p.x - (w - p.w) / 2.0;
    let yy = y - (h - p.h) / 2.0;

    if focused {
        rect(x + 4.0 * s, yy + 7.0 * s, w, h, tc.tile_shadow());
    } else {
        rect(x + 2.0 * s, yy + 3.0 * s, w, h, with_alpha(BLACK, 55));
    }

    // Live-tile phase. Each tile has its own offset so they do not animate in lockstep.
    let cycle = 9.0;
    let phase = ((t + hash(&tile.id) * cycle) % cycle) / cycle;
    let flip_anim = 0.14; // ~1.25 s transition
    let (face_a, face_b, blend) = match tile.live {
        LiveStyle::Static => (0usize, 0usize, 0.0f32),
        LiveStyle::Peek => {
            // Vertical peek: front slides out up, info slides in from bottom.
            let active = phase > 0.52;
            let local = if active { (phase - 0.52) / flip_anim } else { (phase + 0.48) / flip_anim };
            if active {
                (0, 1, ease(local))
            } else {
                (1, 0, ease(local))
            }
        }
        LiveStyle::Flip => {
            let active = phase > 0.52;
            let local = if active { (phase - 0.52) / flip_anim } else { (phase + 0.48) / flip_anim };
            (0, 1, ease(local))
        }
        LiveStyle::Cycle => {
            let seg = (phase * 3.0).floor() as usize % 3;
            let next = (seg + 1) % 3;
            let local = (phase * 3.0).fract();
            if local > 0.82 {
                (seg, next, ease((local - 0.82) / 0.18))
            } else {
                (seg, seg, 0.0)
            }
        }
    };

    match tile.live {
        LiveStyle::Peek => {
            let shift = h * blend;
            if face_a == 0 {
                draw_face_clipped(tile, x, yy - shift, w, h, 0, fonts, zh, y, y + h, tc);
                draw_face_clipped(tile, x, yy + h - shift, w, h, 1, fonts, zh, y, y + h, tc);
            } else {
                draw_face_clipped(tile, x, yy - shift, w, h, 1, fonts, zh, y, y + h, tc);
                draw_face_clipped(tile, x, yy + h - shift, w, h, 0, fonts, zh, y, y + h, tc);
            }
        }
        LiveStyle::Flip | LiveStyle::Cycle => {
            // 3D flip around the Y axis: width = |cos(pi * blend)|, swap at 90 degrees.
            let angle = std::f32::consts::PI * blend;
            let c = angle.cos().abs();
            let turning = blend > 0.0 && blend < 1.0;
            let front = if blend < 0.5 { face_a } else { face_b };
            if turning {
                let band_w = w * c;
                let band_x = x + (w - band_w) / 2.0;
                let brightness = 0.55 + 0.45 * c;
                rect(band_x, yy, band_w, h, glass(shade(shade(tile.color, if front == 0 { 1.0 } else { 0.8 }), brightness), tc.light));
                rect(band_x, yy, band_w, h, with_alpha(BLACK, ((1.0 - c) * 60.0) as u8));
                if c > 0.35 {
                    // Render the face content scaled into the compressed band.
                    let mut tmp = tile.clone();
                    tmp.color = shade(shade(tile.color, if front == 0 { 1.0 } else { 0.8 }), brightness);
                    draw_face_content(&tmp, band_x, yy, band_w, h, front, fonts, zh, tc);
                }
            } else {
                draw_face(tile, x, yy, w, h, front, fonts, zh, tc);
            }
        }
        LiveStyle::Static => draw_face(tile, x, yy, w, h, 0, fonts, zh, tc),
    }

    // Frosted-glass rim and soft top sheen, shared across Peek / Flip / Cycle.
    let rim_fg = theme::readable_text(tile.color);
    glass_rim(x, yy, w, h, rim_fg, s, focused);

    // Badge (Windows 8 notification count / update marker).
    if !tile.badge.is_empty() {
        let b = 26.0 * s;
        let bx = x + w - b - 7.0 * s;
        let by = yy + h - b - 7.0 * s;
        rect(bx, by, b, b, rl::Color { r: 232, g: 17, b: 35, a: 255 });
        fonts.text(&fonts.fit(&tile.badge, b - 4.0 * s, 15.0 * s), bx + (b - fonts.measure(&tile.badge, 15.0 * s)) / 2.0, by + 3.0 * s, 15.0 * s, WHITE);
    }

    if focused {
        let outline = if tc.light { shade(tc.accent, 0.7) } else { WHITE };
        border(x - 2.0 * s, yy - 2.0 * s, w + 4.0 * s, h + 4.0 * s, 2.5 * s, outline);
        border(x - 4.0 * s, yy - 4.0 * s, w + 8.0 * s, h + 8.0 * s, 1.0 * s, with_alpha(outline, 85));
    }
}

/// Clips a Peek face to the tile's visible rectangle by drawing only the
/// overlapping horizontal strip of the face's content.
fn draw_face_clipped(
    tile: &Tile,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    face: usize,
    fonts: &Fonts,
    zh: bool,
    clip_top: f32,
    clip_bottom: f32,
    tc: &ThemeColors,
) {
    let top = y.max(clip_top);
    let bottom = (y + h).min(clip_bottom);
    if bottom <= top {
        return;
    }
    let stripe = bottom - top;
    rect(x, top, w, stripe, glass(if face == 0 { tile.color } else { shade(tile.color, 0.80) }, tc.light));
    // Avoid showing half-clipped text lines while the Peek face is sliding in.
    if stripe < h * 0.60 {
        return;
    }
    let mut tmp = tile.clone();
    tmp.color = if face == 0 { tile.color } else { shade(tile.color, 0.80) };
    unsafe {
        rl::BeginScissorMode(x as i32, top as i32, w as i32, stripe as i32);
    }
    draw_face_content(&tmp, x, y, w, h, face, fonts, zh, tc);
    unsafe {
        rl::EndScissorMode();
    }
}

/// Draws the inner content of a face (icon + text); used by both Flip and Peek.
fn draw_face_content(tile: &Tile, x: f32, y: f32, w: f32, h: f32, face: usize, fonts: &Fonts, zh: bool, tc: &ThemeColors) {
    if w < 40.0 || h < 40.0 {
        return;
    }
    let s = (w / 200.0).clamp(0.42, 2.0);
    let wide = w > h * 1.4;
    let pad = 10.0 * s;
    let icon_size = if wide { (h * 0.58).min(w * 0.28) } else { (w * 0.44).min(h * 0.44) };
    let icon_x = if wide { x + pad + 4.0 * s } else { x + (w - icon_size) / 2.0 };
    let icon_y = if wide { y + (h - icon_size) / 2.0 } else { y + (h - icon_size) / 2.0 - 8.0 * s };
    let fg = theme::readable_text(tile.color);
    let fg_soft = theme::mix(fg, tile.color, 0.25);
    if face == 1 {
        let label = if zh { "状态 · 点击打开" } else { "STATUS · OPEN" };
        fonts.text(&fonts.fit(label, w - pad * 2.0, 11.0 * s), x + pad, y + pad, 11.0 * s, fg_soft);
        let info = if tile.info_face.is_empty() { &tile.name } else { &tile.info_face };
        fonts.text(&fonts.fit(info, w - pad * 2.0, 16.0 * s), x + pad, y + pad + 18.0 * s, 16.0 * s, fg);
        if !tile.subtitle.is_empty() && h > 100.0 * s {
            fonts.text(&fonts.fit(&tile.subtitle, w - pad * 2.0, 12.0 * s), x + pad, y + pad + 42.0 * s, 12.0 * s, fg_soft);
        }
    } else if face == 2 {
        fonts.text(&fonts.fit(&tile.name, w - pad * 2.0, 18.0 * s), x + pad, y + pad + 4.0 * s, 18.0 * s, fg);
        let info = if tile.info_face.is_empty() { &tile.name } else { &tile.info_face };
        fonts.text(&fonts.fit(info, w - pad * 2.0, 13.0 * s), x + pad, y + pad + 30.0 * s, 13.0 * s, fg_soft);
    } else {
        draw_icon(tile.icon, icon_x, icon_y, icon_size);
        if tile.icon.is_none() {
            draw_glyph(&tile.id, icon_x, icon_y, icon_size, tile.color, tc);
        }
        let label_x = if wide { x + pad * 2.0 + icon_size } else { x + pad };
        let label_w = if wide { w - (pad * 3.0 + icon_size) } else { w - pad * 2.0 };
        let label_y = if wide { y + (h - 20.0 * s) / 2.0 } else { y + h - 32.0 * s };
        let size = if wide { 19.0 * s } else { (15.0 * s).max(13.0).min(w / 5.0) };
        fonts.text(&fonts.fit(&tile.name, label_w, size), label_x, label_y, size, fg);
        if wide && !tile.subtitle.is_empty() {
            fonts.text(&fonts.fit(&tile.subtitle, label_w, 12.0 * s), label_x, label_y + 22.0 * s, 12.0 * s, fg_soft);
        }
    }
    let _ = tc;
}

/// Windows 8 Semantic Zoom: zoomed-out group overview with cross-fade + scale.
pub fn draw_semantic_zoom(
    m: &Metrics,
    zoom: f32,
    selected_group: usize,
    counts: &[usize],
    fonts: &Fonts,
    zh: bool,
    tc: &ThemeColors,
) {
    let z = ease(zoom);
    rect(0.0, m.top - 4.0 * m.scale, m.w, m.h - m.top - m.bottom + 4.0 * m.scale, with_alpha(tc.bar, (180.0 * z) as u8));
    let s = m.scale;
    let card_w = (m.w - m.margin * 2.0 - 3.0 * 14.0 * s) / 4.0;
    let card_h = (m.h - m.top - m.bottom - 70.0 * s) / 2.0;
    let title = if zh { "语义缩放 · 选择分组 (Y 返回)" } else { "SEMANTIC ZOOM · CHOOSE A GROUP (Y back)" };
    fonts.text(title, m.margin, m.top + 10.0 * s, 20.0 * s * (0.8 + 0.2 * z), tc.text);
    for i in 0..GROUPS.len() {
        let col = i % 4;
        let row = i / 4;
        let x = m.margin + col as f32 * (card_w + 14.0 * s);
        let y = m.top + 48.0 * s + row as f32 * (card_h + 14.0 * s);
        let scale_card = 0.86 + 0.14 * z;
        let cw = card_w * scale_card;
        let ch = card_h * scale_card;
        let cx = x + (card_w - cw) / 2.0;
        let cy = y + (card_h - ch) / 2.0;
        let color = tc.tile(i + 1);
        rect(cx, cy, cw, ch, with_alpha(color, (215.0 * z) as u8));
        glass_rim(cx, cy, cw, ch, theme::readable_text(color), s, i == selected_group);
        // Miniature tile mosaic preview inside the group card.
        for k in 0..6 {
            let mc = k % 3;
            let mr = k / 3;
            let mw = (cw - 26.0 * s) / 3.0 - 6.0 * s;
            let mh = (ch - 60.0 * s) / 2.0 - 6.0 * s;
            rect(cx + 13.0 * s + mc as f32 * (mw + 6.0 * s),
                 cy + 34.0 * s + mr as f32 * (mh + 6.0 * s),
                 mw, mh, with_alpha(theme::readable_text(color), (45 + (k as u8 * 14)) as u8));
        }
        let label = if zh { GROUPS[i].1 } else { GROUPS[i].0 };
        let label = format!("{label}  ({})", counts.get(i).copied().unwrap_or(0));
        let lcol = theme::readable_text(color);
        fonts.text(&fonts.fit(&label, cw - 16.0 * s, 16.0 * s), cx + 10.0 * s, cy + ch - 24.0 * s, 16.0 * s, lcol);
        if i == selected_group {
            border(cx - 2.0 * s, cy - 2.0 * s, cw + 4.0 * s, ch + 4.0 * s, 3.0 * s, tc.text);
        }
    }
}

/// Settings hub: all 22 built-in categories as Metro tiles, fused into one page.
pub fn settings_hub(
    m: &Metrics,
    focus: usize,
    status: &Value,
    fonts: &Fonts,
    zh: bool,
    tc: &ThemeColors,
) -> Vec<(f32, f32, f32, f32)> {
    let s = m.scale;
    let title = if zh { "系统设置 · 全部 22 项" } else { "SETTINGS · ALL 22 CATEGORIES" };
    fonts.text(title, m.margin, m.top + 6.0 * s, 22.0 * s, tc.text);
    let cols = 4usize;
    let gap = 8.0 * s;
    let top = m.top + 42.0 * s;
    let cw = (m.w - 2.0 * m.margin - (cols - 1) as f32 * gap) / cols as f32;
    let ch = (m.h - top - m.bottom - 8.0 * s - 3.0 * gap) / 4.0;
    let mut rects = Vec::new();
    for (i, (key, en, cn)) in SETTINGS_CATEGORIES.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let x = m.margin + col as f32 * (cw + gap);
        let y = top + row as f32 * (ch + gap);
        let color = tc.tile(i * 3 + 1);
        let fg = theme::readable_text(color);
        let fg_soft = theme::mix(fg, color, 0.25);
        rect(x, y, cw, ch, glass(color, tc.light));
        glass_rim(x, y, cw, ch, fg, s, i == focus);
        let gsize = (30.0 * s).min(ch * 0.36);
        draw_glyph(key, x + 10.0 * s, y + 8.0 * s, gsize, color, tc);
        let label = if zh { *cn } else { *en };
        fonts.text(&fonts.fit(label, cw - 54.0 * s, 16.0 * s), x + 46.0 * s, y + 12.0 * s, 16.0 * s, fg);
        let value = setting_value(key, status, zh);
        fonts.text(&fonts.fit(&value, cw - 14.0 * s, 12.0 * s), x + 10.0 * s, y + ch - 26.0 * s, 12.0 * s, fg_soft);
        if i == focus {
            border(x - 2.0 * s, y - 2.0 * s, cw + 4.0 * s, ch + 4.0 * s, 3.0 * s, tc.text);
        }
        rects.push((x, y, cw, ch));
    }
    rects
}

fn setting_value(key: &str, status: &Value, zh: bool) -> String {
    match key {
        "battery" => format!("{}%", status["battery"]["percent"].as_u64().unwrap_or(0)),
        "sound" => format!("{}%", status["audio"]["volume"].as_u64().unwrap_or(0)),
        "display" => format!("{}%", status["brightness"].as_u64().unwrap_or(0)),
        "wifi" | "network" => status["network"]["ssid"]
            .as_str()
            .or_else(|| status["network"]["kind"].as_str())
            .unwrap_or("offline")
            .to_string(),
        "profiles" => status["profile"]["name"].as_str().unwrap_or("default").to_string(),
        "bluetooth" => status["bluetooth"]["name"].as_str().unwrap_or(if zh { "未连接" } else { "not connected" }).to_string(),
        _ => if zh { "打开" } else { "Open" }.to_string(),
    }
}

/// Windows 8 colour-theme picker: each card previews its gradient, accent and label.
pub fn draw_theme_picker(m: &Metrics, focus: usize, fonts: &Fonts, zh: bool, tc: &ThemeColors) {
    let s = m.scale;
    let title = if zh { "配色主题 · A 应用 · B 返回 · L2/R2 快速切换" } else { "COLOR THEMES · A apply · B back · L2/R2 quick switch" };
    fonts.text(title, m.margin, m.top + 6.0 * s, 18.0 * s, tc.text);
    let cols = 4usize;
    let rows = 3usize;
    let gap = 10.0 * s;
    let top = m.top + 40.0 * s;
    let cw = (m.w - 2.0 * m.margin - (cols - 1) as f32 * gap) / cols as f32;
    let ch = (m.h - top - m.bottom - 12.0 * s - (rows - 1) as f32 * gap) / rows as f32;
    for (i, theme) in theme::THEMES.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let x = m.margin + col as f32 * (cw + gap);
        let y = top + row as f32 * (ch + gap);
        let c = theme.colors();
        let bands = 8;
        for b in 0..bands {
            rect(x, y + b as f32 * (ch - 36.0 * s) / bands as f32, cw, (ch - 36.0 * s) / bands as f32 + 1.0,
                 theme::mix(c.bg_top, c.bg_bottom, b as f32 / bands as f32));
        }
        let gap_sw = 6.0 * s;
        let sw = (cw - 20.0 * s - 3.0 * gap_sw) / 4.0;
        for (k, col) in c.swatches.iter().enumerate() {
            rect(x + 10.0 * s + k as f32 * (sw + gap_sw), y + 12.0 * s, sw, 54.0 * s, *col);
        }
        rect(x, y + ch - 36.0 * s, cw, 36.0 * s, with_alpha(c.bar, 235));
        border(x, y, cw, ch, 1.0 * s, with_alpha(c.text, 60));
        rect(x, y, cw, 2.0 * s, with_alpha(c.text, 68));
        let label = if zh { theme.zh } else { theme.en };
        fonts.text(&fonts.fit(label, cw - 14.0 * s, 15.0 * s), x + 8.0 * s, y + ch - 27.0 * s, 15.0 * s, c.text);
        if i == focus {
            border(x - 3.0 * s, y - 3.0 * s, cw + 6.0 * s, ch + 6.0 * s, 3.0 * s, tc.text);
            rect(x, y, cw, 3.0 * s, tc.text);
        }
    }
}

pub const KEYS: [&str; 5] = ["ABCDEFGHIJ", "KLMNOPQRST", "UVWXYZ  -_", "0123456789", ".@:/?#&=%"];

/// In-launcher app search with a controller-driven keyboard.
pub fn draw_search(m: &Metrics, query: &str, key_focus: usize, results: &[String], fonts: &Fonts, zh: bool, tc: &ThemeColors) {
    let s = m.scale;
    let title = if zh { "搜索应用 · A 输入 · B 退格 · Start 打开" } else { "SEARCH APPS · A type · B backspace · Start open" };
    fonts.text(title, m.margin, m.top + 4.0 * s, 17.0 * s, tc.text);
    let bar_y = m.top + 34.0 * s;
    rect(m.margin, bar_y, m.w - m.margin * 2.0, 38.0 * s, with_alpha(tc.bar, 240));
    border(m.margin, bar_y, m.w - m.margin * 2.0, 38.0 * s, 1.5 * s, tc.accent);
    fonts.text(query, m.margin + 10.0 * s, bar_y + 6.0 * s, 22.0 * s, tc.text);
    let list_y = bar_y + 48.0 * s;
    let list_h = 120.0 * s;
    rect(m.margin, list_y, m.w - m.margin * 2.0, list_h, with_alpha(tc.bar, 180));
    for (i, name) in results.iter().take(3).enumerate() {
        fonts.text(&fonts.fit(name, m.w - m.margin * 2.0 - 20.0 * s, 18.0 * s), m.margin + 10.0 * s, list_y + 10.0 * s + i as f32 * 34.0 * s, 18.0 * s, tc.text);
    }
    let kb_y = list_y + list_h + 10.0 * s;
    let rows = KEYS.len();
    let key_h = (m.h - m.bottom - kb_y - 10.0 * s) / rows as f32 - 6.0 * s;
    for (r, row) in KEYS.iter().enumerate() {
        let chars: Vec<char> = row.chars().collect();
        let kw = (m.w - m.margin * 2.0 - (chars.len() - 1) as f32 * 6.0 * s) / chars.len() as f32;
        for (c, ch) in chars.iter().enumerate() {
            let x = m.margin + c as f32 * (kw + 6.0 * s);
            let y = kb_y + r as f32 * (key_h + 6.0 * s);
            let idx = r * 10 + c;
            let bg = if idx == key_focus { tc.accent } else { with_alpha(tc.panel, 220) };
            let fg = if idx == key_focus { theme::readable_text(tc.accent) } else { tc.text };
            rect(x, y, kw, key_h, bg);
            border(x + 0.5 * s, y + 0.5 * s, kw - s, key_h - s, 1.0 * s, with_alpha(tc.text, 34));
            rect(x, y, kw, 1.5 * s, with_alpha(tc.text, 48));
            let glyph = match *ch {
                '-' => "DEL".to_string(),
                '_' => "CLR".to_string(),
                ' ' => "SPACE".to_string(),
                other => other.to_string(),
            };
            fonts.text(&fonts.fit(&glyph, kw - 4.0 * s, 15.0 * s), x + (kw - fonts.measure(&glyph, 15.0 * s)) / 2.0, y + (key_h - 16.0 * s) / 2.0, 15.0 * s, fg);
        }
    }
}

pub const MENU_ITEMS: [&str; 7] = ["Launch", "Resize tile", "Live style", "Pin / Unpin", "Color theme", "Details", "Store page"];
pub const MENU_ITEMS_ZH: [&str; 7] = ["启动应用", "调整磁贴尺寸", "切换动态效果", "固定 / 取消固定", "配色主题", "应用详情", "商店页面"];

/// Windows 8 right-edge tile flyout menu.
pub fn draw_tile_menu(m: &Metrics, tile: &Tile, focus: usize, fonts: &Fonts, zh: bool, tc: &ThemeColors) {
    let s = m.scale;
    let w = 270.0 * s;
    let x = m.w - w - 8.0 * s;
    let y = m.top + 10.0 * s;
    let h = 360.0 * s;
    rect(x + 4.0 * s, y + 6.0 * s, w, h, tc.shadow());
    rect(x, y, w, h, with_alpha(tc.panel, 236));
    border(x, y, w, h, 1.0 * s, with_alpha(tc.text, 62));
    rect(x, y, w, 2.0 * s, with_alpha(tc.text, 82));
    rect(x, y, 4.0 * s, h, tc.accent);
    let name = if zh { "磁贴选项" } else { "TILE OPTIONS" };
    fonts.text(&fonts.fit(&name, w - 20.0 * s, 19.0 * s), x + 14.0 * s, y + 12.0 * s, 19.0 * s, tc.text);
    fonts.text(&fonts.fit(&tile.name, w - 20.0 * s, 14.0 * s), x + 14.0 * s, y + 38.0 * s, 14.0 * s, tc.text_dim);
    let items = if zh { &MENU_ITEMS_ZH[..] } else { &MENU_ITEMS[..] };
    let accent_fg = theme::readable_text(tc.accent);
    for (i, item) in items.iter().enumerate() {
        let iy = y + 68.0 * s + i as f32 * 36.0 * s;
        if i == focus {
            rect(x + 6.0 * s, iy - 4.0 * s, w - 12.0 * s, 32.0 * s, tc.accent);
        }
        fonts.text(item, x + 16.0 * s, iy + 2.0 * s, 16.0 * s, if i == focus { accent_fg } else { tc.text });
    }
    let hint = if zh { "↑↓ 选择  A 确认  B 返回" } else { "Up/Down select  A confirm  B back" };
    fonts.text(hint, x + 14.0 * s, y + h - 26.0 * s, 12.0 * s, tc.text_dim);
}

pub fn toast(m: &Metrics, text: &str, fonts: &Fonts, tc: &ThemeColors) {
    let s = m.scale;
    let w = (fonts.measure(text, 15.0 * s) + 26.0 * s).min(m.w - 20.0 * s);
    let x = m.margin;
    let y = m.h - m.bottom - 40.0 * s;
    rect(x, y, w, 32.0 * s, with_alpha(tc.panel, 232));
    border(x, y, w, 32.0 * s, 1.0 * s, with_alpha(tc.text, 58));
    rect(x, y, 4.0 * s, 32.0 * s, tc.accent);
    fonts.text(&fonts.fit(text, w - 20.0 * s, 15.0 * s), x + 12.0 * s, y + 7.0 * s, 15.0 * s, tc.text);
}
