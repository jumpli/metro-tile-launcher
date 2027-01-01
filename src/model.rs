//! Tile model and the fusion of Gizlet OS's existing menus into a Metro grid.

use crate::save::{LiveStyle, Prefs, TilePref, TileSize};
use crate::theme::ThemeColors;
use raylib_sys as rl;
use serde_json::{Value, json};

/// WindoWs 8 Start screen palette (Metro accent colours).
pub const ACCENT: rl::Color = rl::Color { r: 0, g: 120, b: 215, a: 255 };
pub const ACCENT_DARK: rl::Color = rl::Color { r: 0, g: 32, b: 70, a: 255 };
pub const WHITE: rl::Color = rl::Color { r: 255, g: 255, b: 255, a: 255 };
pub const SOFT_WHITE: rl::Color = rl::Color { r: 226, g: 238, b: 250, a: 255 };
pub const DIM_WHITE: rl::Color = rl::Color { r: 175, g: 200, b: 228, a: 255 };

pub const PALETTE: [rl::Color; 10] = [
    rl::Color { r: 0, g: 120, b: 215, a: 255 },   // blue
    rl::Color { r: 0, g: 153, b: 188, a: 255 },   // cyan
    rl::Color { r: 0, g: 178, b: 148, a: 255 },   // teal
    rl::Color { r: 16, g: 124, b: 16, a: 255 },   // green
    rl::Color { r: 255, g: 185, b: 0, a: 255 },   // amber
    rl::Color { r: 216, g: 59, b: 1, a: 255 },    // orange
    rl::Color { r: 232, g: 17, b: 35, a: 255 },   // red
    rl::Color { r: 136, g: 23, b: 152, a: 255 },  // purple
    rl::Color { r: 92, g: 45, b: 145, a: 255 },   // violet
    rl::Color { r: 116, g: 77, b: 169, a: 255 },  // lavender
];

/// All 22 built-in Settings categories (`gizlet_launcher::app::Category`).
pub const SETTINGS_CATEGORIES: [(&str, &str, &str); 22] = [
    ("account", "Account", "账户"),
    ("profiles", "Profiles", "配置文件"),
    ("wifi", "Wi-Fi", "Wi-Fi"),
    ("bluetooth", "Bluetooth", "蓝牙"),
    ("network", "Network", "网络"),
    ("ssh", "Remote / SSH", "远程连接"),
    ("nets", "Nets", "网络服务"),
    ("display", "Display", "显示"),
    ("sound", "Sound", "声音"),
    ("battery", "Battery", "电池"),
    ("performance", "Performance", "性能"),
    ("controls", "Controls", "按键"),
    ("usb", "USB", "USB"),
    ("language", "Language", "语言"),
    ("time", "Date & Time", "日期与时间"),
    ("storage", "Storage", "存储"),
    ("downloads", "Downloads", "下载"),
    ("runtimes", "Runtimes", "运行时"),
    ("services", "Services", "服务"),
    ("assets", "Asset Scan", "资源扫描"),
    ("system", "System", "系统"),
    ("printers", "Printers", "打印机"),
];

pub const GROUPS: [(&str, &str); 4] = [
    ("PINNED", "固定磁贴"),
    ("RECENT", "最近游玩"),
    ("ALL APPS", "全部应用"),
    ("DISCOVER", "商店与发现"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Launch(String),
    Open(String),
    Device(String, Value),
    Search,
    SettingsHub,
    ThemePicker,
}

#[derive(Clone)]
pub struct Tile {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub color: rl::Color,
    pub icon: Option<rl::Texture2D>,
    pub size: TileSize,
    pub live: LiveStyle,
    pub badge: String,
    pub group: usize,
    pub action: Action,
    pub app_id: Option<String>,
    pub last_played: i64,
    pub has_update: bool,
    /// True for live tiles that show a second "info" face (Peek / Flip / Cycle).
    pub info_face: String,
}

impl Tile {
    pub fn is_app(&self) -> bool {
        self.app_id.is_some()
    }
}

pub fn hex_color(hex: &str) -> Option<rl::Color> {
    let n = u32::from_str_radix(hex.strip_prefix('#')?, 16).ok().filter(|_| hex.len() == 7)?;
    Some(rl::Color { r: (n >> 16) as u8, g: (n >> 8) as u8, b: n as u8, a: 255 })
}

fn color_for(id: &str, preferred: &str) -> rl::Color {
    hex_color(preferred).unwrap_or_else(|| {
        let mut h: u32 = 2166136261;
        for b in id.bytes() {
            h = (h ^ b as u32).wrapping_mul(16777619);
        }
        PALETTE[(h as usize) % PALETTE.len()]
    })
}

fn system_tile(
    id: &str,
    name: &str,
    subtitle: &str,
    color: rl::Color,
    size: TileSize,
    live: LiveStyle,
    action: Action,
    prefs: &Prefs,
    group: usize,
) -> Tile {
    let pref = prefs.get(id);
    Tile {
        id: id.into(),
        name: name.into(),
        subtitle: subtitle.into(),
        color,
        icon: None,
        size: pref.map(|p| p.size).unwrap_or(size),
        live: pref.map(|p| p.live).unwrap_or(live),
        badge: String::new(),
        group,
        action,
        app_id: None,
        last_played: 0,
        has_update: false,
        info_face: String::new(),
    }
}

fn tr(zh: bool, cn: &'static str, en: &'static str) -> &'static str {
    if zh { cn } else { en }
}

fn app_tile(app: &Value, prefs: &Prefs, group: usize, zh: bool) -> Tile {
    let id = app["id"].as_str().unwrap_or_default().to_string();
    let name = app["localized_name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| app["name"].as_str())
        .unwrap_or(&id)
        .to_string();
    let color = color_for(&id, app["color"].as_str().unwrap_or(""));
    let icon = app["icon_path"].as_str().and_then(|path| {
        let c = std::ffi::CString::new(path).ok()?;
        let tex = unsafe { rl::LoadTexture(c.as_ptr()) };
        (tex.id != 0).then_some(tex)
    });
    let last_played = app["last_played_at"].as_i64().unwrap_or(0);
    let has_update = app["has_update"].as_bool().unwrap_or(false);
    let pref = prefs.get(&id);
    let live = pref.map(|p| p.live).unwrap_or(LiveStyle::Peek);
    let info_face = if has_update {
        tr(zh, "有可用更新", "Update available")
    } else if last_played > 0 {
        tr(zh, "最近游玩", "Recently played")
    } else {
        tr(zh, "就绪", "Ready to play")
    };
    Tile {
        id: id.clone(),
        name,
        subtitle: String::new(),
        color,
        icon,
        size: pref.map(|p| p.size).unwrap_or(TileSize::Medium),
        live,
        badge: if has_update { "!".into() } else { String::new() },
        group,
        action: Action::Launch(id.clone()),
        app_id: Some(id),
        last_played,
        has_update,
        info_face: info_face.into(),
    }
}

/// Builds the four tile groups, fusing the built-in Launcher's dock, view menu,
/// Settings categories, Now Playing, device controls and Store picks.
pub fn build_tiles(
    apps: &[Value],
    status: &Value,
    picks: &[crate::store::Pick],
    prefs: &Prefs,
    tc: &ThemeColors,
    theme_label: &str,
    zh: bool,
) -> Vec<Tile> {
    let mut tiles = Vec::new();
    let battery = status["battery"]["percent"].as_u64().unwrap_or(0);
    let vol = status["audio"]["volume"].as_u64().unwrap_or(0);
    let bright = status["brightness"].as_u64().unwrap_or(0);
    let online = status["network"]["online"].as_bool().unwrap_or(false);
    let downloads = status["downloads"]["active"].as_u64().unwrap_or(0);
    let now_playing = status["now_playing"]["title"].as_str().unwrap_or("");
    let updates = apps.iter().filter(|a| a["has_update"].as_bool().unwrap_or(false)).count();

    // Group 0 — Pinned: system functions + pinned apps.
    tiles.push(system_tile(
        "sys.pocket",
        tr(zh, "我的口袋", "My Pocket"),
        tr(zh, "打开内置游戏库视图", "Open the built-in library views"),
        tc.tile(0), TileSize::Wide, LiveStyle::Peek, Action::Open("home".into()), prefs, 0,
    ));
    tiles.push(system_tile(
        "sys.volume",
        tr(zh, "音量", "Volume"),
        &if zh { format!("{vol}%   + / - 调节") } else { format!("{vol}%   + / - to adjust") },
        tc.tile(1), TileSize::Medium, LiveStyle::Flip,
        Action::Device("device.set_volume".into(), json!({ "percent": ((vol + 10).min(100)) })),
        prefs, 0,
    ));
    tiles.push(system_tile(
        "sys.brightness",
        tr(zh, "亮度", "Brightness"),
        &if zh { format!("{bright}%   L / R 调节") } else { format!("{bright}%   L / R to adjust") },
        tc.tile(2), TileSize::Medium, LiveStyle::Flip,
        Action::Device("device.set_brightness".into(), json!({ "percent": ((bright + 10).min(100)) })),
        prefs, 0,
    ));
    tiles.push(system_tile(
        "sys.battery",
        tr(zh, "电池", "Battery"),
        &if zh { format!("{battery}%   电源与睡眠") } else { format!("{battery}%   Power & sleep") },
        tc.tile(3), TileSize::Medium, LiveStyle::Peek, Action::Open("power".into()), prefs, 0,
    ));
    tiles.push(system_tile(
        "sys.settings",
        tr(zh, "系统设置", "Settings"),
        tr(zh, "全部 22 项系统设置", "All 22 system categories"),
        tc.tile(8), TileSize::Wide, LiveStyle::Peek, Action::SettingsHub, prefs, 0,
    ));
    tiles.push(system_tile(
        "sys.theme",
        tr(zh, "配色主题", "Theme"),
        theme_label,
        tc.tile(5), TileSize::Medium, LiveStyle::Peek, Action::ThemePicker, prefs, 0,
    ));
    tiles.push(system_tile(
        "sys.now_playing",
        tr(zh, "正在播放", "Now Playing"),
        if now_playing.is_empty() { tr(zh, "后台音乐播放中", "Music in background") } else { now_playing },
        tc.tile(7), TileSize::Medium, LiveStyle::Cycle, Action::Open("now_playing".into()), prefs, 0,
    ));
    tiles.push(system_tile(
        "sys.store",
        tr(zh, "商店", "Store"),
        tr(zh, "浏览、搜索与更新", "Explore, search and updates"),
        tc.tile(4), TileSize::Wide, LiveStyle::Cycle, Action::Open("store".into()), prefs, 0,
    ));
    if updates > 0 || downloads > 0 {
        if let Some(t) = tiles.iter_mut().find(|t| t.id == "sys.store") {
            t.badge = if updates > 0 { format!("{updates}") } else { format!("{downloads}") };
        }
    }
    tiles.push(system_tile(
        "sys.search",
        tr(zh, "搜索", "Search"),
        tr(zh, "查找已安装应用", "Find an installed app"),
        tc.tile(5), TileSize::Small, LiveStyle::Static, Action::Search, prefs, 0,
    ));
    tiles.push(system_tile(
        "sys.services",
        tr(zh, "服务", "Services"),
        tr(zh, "后台服务", "Background services"),
        tc.tile(6), TileSize::Small, LiveStyle::Static, Action::Open("services".into()), prefs, 0,
    ));
    tiles.push(system_tile(
        "sys.profiles",
        tr(zh, "配置文件", "Profiles"),
        tr(zh, "切换配置文件", "Switch profile"),
        tc.tile(9), TileSize::Small, LiveStyle::Static, Action::Open("profiles".into()), prefs, 0,
    ));
    tiles.push(system_tile(
        "sys.system_home",
        tr(zh, "系统主页", "System Home"),
        tr(zh, "内置启动器", "Built-in Launcher"),
        crate::theme::shade(tc.accent, 0.62), TileSize::Small, LiveStyle::Static, Action::Open("home".into()), prefs, 0,
    ));

    // Pinned apps: honour the user's pinned preference.
    let mut by_recent: Vec<&Value> = apps.iter().collect();
    by_recent.sort_by_key(|a| std::cmp::Reverse(a["last_played_at"].as_i64().unwrap_or(0)));
    let pinned_ids: Vec<String> = prefs.order.iter().filter(|id| prefs.get(id).is_some_and(|p| p.pinned)).cloned().collect();
    for id in pinned_ids {
        if let Some(app) = apps.iter().find(|a| a["id"].as_str() == Some(id.as_str())) {
            tiles.push(app_tile(app, prefs, 0, zh));
        }
    }

    // Group 1 — Recent (My Pocket's Recent view).
    for app in by_recent.iter().take(8) {
        let mut tile = app_tile(app, prefs, 1, zh);
        if tile.size == TileSize::Small {
            tile.size = TileSize::Medium;
        }
        tiles.push(tile);
    }

    // Group 2 — All apps (My Pocket's All / By Platform / List views).
    let mut sorted: Vec<&Value> = apps.iter().collect();
    sorted.sort_by(|a, b| {
        let na = a["localized_name"].as_str().or_else(|| a["name"].as_str()).unwrap_or("");
        let nb = b["localized_name"].as_str().or_else(|| b["name"].as_str()).unwrap_or("");
        na.cmp(nb)
    });
    for app in sorted {
        tiles.push(app_tile(app, prefs, 2, zh));
    }
    tiles.push(system_tile(
        "sys.all_home",
        tr(zh, "我的口袋", "My Pocket"),
        tr(zh, "平台 / 列表 / 搜索视图", "Platform / List / Search views"),
        tc.tile(0), TileSize::Wide, LiveStyle::Peek, Action::Open("home".into()), prefs, 2,
    ));

    // Group 3 — Discover: Store, updates, background services, Store picks.
    tiles.push(system_tile(
        "sys.updates",
        tr(zh, "应用更新", "Updates"),
        &if zh { format!("{updates} 个应用可更新") } else { format!("{updates} app update(s) available") },
        tc.tile(5), TileSize::Wide, LiveStyle::Peek, Action::Open("store/updates".into()), prefs, 3,
    ));
    tiles.push(system_tile(
        "sys.store_search",
        tr(zh, "商店搜索", "Store Search"),
        tr(zh, "浏览商店目录", "Browse the Store catalog"),
        tc.tile(4), TileSize::Medium, LiveStyle::Static, Action::Open("store/search".into()), prefs, 3,
    ));
    tiles.push(system_tile(
        "sys.asset_scan",
        tr(zh, "资源扫描", "Asset Scan"),
        tr(zh, "索引外部游戏卡", "Index external game cards"),
        tc.tile(2), TileSize::Medium, LiveStyle::Static, Action::Open("settings/assets".into()), prefs, 3,
    ));
    for (i, pick) in picks.iter().enumerate() {
        tiles.push(system_tile(
            &format!("store.{}", pick.repo),
            &pick.name,
            tr(zh, "商店精选 · A 查看", "Store pick · A to view"),
            tc.tile(i + 2),
            TileSize::Medium,
            LiveStyle::Peek,
            Action::Open(format!("store/detail/{}", pick.repo)),
            prefs,
            3,
        ));
    }
    if !online {
        if let Some(t) = tiles.iter_mut().find(|t| t.id == "sys.store") {
            t.subtitle = tr(zh, "离线 · 请检查 Wi-Fi", "Offline · check Wi-Fi").into();
        }
    }
    tiles
}

pub fn apply_pref(tile: &Tile, prefs: &mut Prefs) {
    let entry = prefs.tiles.entry(tile.id.clone()).or_insert(TilePref {
        size: tile.size,
        live: tile.live,
        pinned: false,
    });
    entry.size = tile.size;
    entry.live = tile.live;
    if !prefs.order.contains(&tile.id) {
        prefs.order.push(tile.id.clone());
    }
}
