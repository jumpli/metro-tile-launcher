//! Metro Tile Launcher — a Windows 8 Start-screen home launcher for Gizlet OS.
//! It fuses My Pocket, Store, Now Playing, quick device controls, app search,
//! tile customization and all 22 Settings categories into one live-tile workspace.
//! It never runs a game itself: it asks the host proxy and quits immediately.

use gizlet_device_input::{Button, Input};
use metro_tile_launcher::audio::OtherAudio;
use metro_tile_launcher::host::{self, Host, HostError};
use metro_tile_launcher::layout::{self, Metrics};
use metro_tile_launcher::model::{self, Action, GROUPS, SETTINGS_CATEGORIES, Tile};
use metro_tile_launcher::render::{self, Fonts, KEYS};
use metro_tile_launcher::save::Prefs;
use metro_tile_launcher::store::{self, Pick};
use metro_tile_launcher::theme::{ThemeColors, THEMES};
use raylib_sys as rl;
use serde_json::{Value, json};
use std::sync::mpsc;
use std::time::Duration;

const HINTS_START: &str = "A Open   Y Zoom   X Options   L1/R1 Group   L2/R2 Theme   Start Run   Select Home";
const HINTS_START_ZH: &str = "A 打开   Y 缩放   X 选项   L1/R1 分组   L2/R2 主题   Start 启动   Select 主页";
const HINTS_ZOOM: &str = "A Zoom into group   Y Back   B Back";
const HINTS_ZOOM_ZH: &str = "A 进入分组   Y 返回   B 返回";
const HINTS_SETTINGS: &str = "A Open category   B Back to Start";
const HINTS_SETTINGS_ZH: &str = "A 打开分类   B 返回磁贴桌面";
const HINTS_SEARCH: &str = "A Type   B Backspace / Back   X Clear   Start Open first match";
const HINTS_SEARCH_ZH: &str = "A 输入   B 退格 / 返回   X 清空   Start 打开首个结果";
const HINTS_THEMES: &str = "A Apply theme   B Back   L2/R2 Quick switch";
const HINTS_THEMES_ZH: &str = "A 应用主题   B 返回   L2/R2 快速切换";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Start,
    SettingsHub,
    Search,
    Themes,
    TileMenu,
}

struct App {
    host: Host,
    apps: Vec<Value>,
    fonts: Fonts,
    zh: bool,
    status: Value,
    prefs: Prefs,
    tiles: Vec<Tile>,
    picks: Vec<Pick>,
    page: Page,
    group: usize,
    focus: usize,
    zoom: f32,
    zoom_target: f32,
    zoom_group: usize,
    scroll: f32,
    target_scroll: f32,
    press: f32,
    settings_focus: usize,
    search_focus: usize,
    query: String,
    menu_focus: usize,
    message: String,
    message_until: f32,
    theme_index: usize,
    theme_focus: usize,
    tc: ThemeColors,
    backdrop: render::FrostedBackdrop,
    other_audio: OtherAudio,
    shots: Option<(String, String)>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut host = match Host::from_env() {
        Some(connected) => connected?,
        None => return Err("no GIZLET_HOST_SOCK: set this app as a home launcher on Gizlet OS, or run beside `gizlet host mock`".into()),
    };
    let zh = host.hello["profile"]["language"].as_str().unwrap_or("").starts_with("zh");
    let (apps, message) = match host.call("apps.list", json!({})) {
        Ok(answer) => (answer["apps"].as_array().cloned().unwrap_or_default(), String::new()),
        Err(HostError { code, .. }) if code == "permission_denied" => (
            Vec::new(),
            if zh { "请在应用详情中允许「读取已安装应用」" } else { "Allow \"Read installed apps\" in this launcher's details" }.into(),
        ),
        Err(error) => return Err(error.into()),
    };
    if std::env::args().nth(1).as_deref() == Some("--list") {
        return list(&mut host, &apps);
    }

    let mut status = host.call("status.get", json!({})).unwrap_or(Value::Null);
    refresh_downloads(&mut host, &mut status);
    let mut prefs = Prefs::load();
    let forced_theme = std::env::var("METRO_THEME").ok();
    if let Some(id) = forced_theme.as_deref() {
        prefs.theme = Some(id.to_string());
    }
    let theme_index = THEMES.iter().position(|t| t.id == prefs.theme.as_deref().unwrap_or("")).unwrap_or(2);
    let tc = THEMES[theme_index].colors();
    let theme_label = if zh { THEMES[theme_index].zh } else { THEMES[theme_index].en };
    let last = host.hello["return_context"]["app_id"].as_str().map(str::to_owned);
    let picks = store::picks(4).unwrap_or_default();
    let tiles = model::build_tiles(&apps, &status, &picks, &prefs, &tc, theme_label, zh);
    let focus = last
        .and_then(|id| tiles.iter().position(|t| t.app_id.as_deref() == Some(id.as_str())))
        .unwrap_or_else(|| tiles.iter().position(|t| t.group == 0).unwrap_or(0));
    let group = tiles.get(focus).map(|t| t.group).unwrap_or(0);
    let other_audio = OtherAudio::start();
    let (picks_tx, picks_rx) = mpsc::channel();
    if picks.is_empty() {
        std::thread::spawn(move || {
            let mut wait = Duration::from_secs(3);
            loop {
                if let Ok(found) = store::picks(4) {
                    let _ = picks_tx.send(found);
                    return;
                }
                std::thread::sleep(wait);
                wait = (wait * 2).min(Duration::from_secs(60));
            }
        });
    }

    // Optional deterministic capture mode for Store screenshots.
    let shots = match (std::env::args().nth(1).as_deref(), std::env::args().nth(2)) {
        (Some("--shot"), Some(scene)) => Some((scene.clone(), std::env::args().nth(3).unwrap_or_else(|| "shot.png".into()))),
        _ => None,
    };

    unsafe {
        rl::InitWindow(1024, 768, c"Metro Tile Launcher".as_ptr());
        if !rl::IsWindowReady() {
            return Err("could not open the display".into());
        }
        rl::SetExitKey(0);
        rl::SetTargetFPS(60);
    }

    let mut app = App {
        host, apps, fonts: Fonts::new(), zh, status, prefs, tiles, picks,
        page: Page::Start,
        group, focus, zoom: 0.0, zoom_target: 0.0, zoom_group: group,
        scroll: 0.0, target_scroll: 0.0, press: 0.0,
        settings_focus: 0, search_focus: 0, query: String::new(), menu_focus: 0,
        message, message_until: 0.0,
        theme_index, theme_focus: theme_index, tc,
        backdrop: render::FrostedBackdrop::new(),
        other_audio, shots,
    };

    if let Some((scene, path)) = app.shots.clone() {
        app.prepare_shot(&scene);
        app.draw_frame(2.4, &path);
        return Ok(());
    }

    let mut input = Input::default();
    'run: loop {
        if unsafe { rl::WindowShouldClose() } {
            break;
        }
        for (event, data) in app.host.events() {
            match event.as_str() {
                "status.changed" => app.status = data,
                "downloads.changed" | "now_playing.changed" => {
                    app.status = app.host.call("status.get", json!({})).unwrap_or(Value::Null);
                    refresh_downloads(&mut app.host, &mut app.status);
                }
                "session.handoff" | "closed" => break 'run,
                _ => {}
            }
        }
        if let Ok(found) = picks_rx.try_recv() {
            app.picks = found;
            app.rebuild();
        }
        let now = unsafe { rl::GetTime() as f32 };
        let frame = input.read(now as f64);
        if app.handle_input(&frame) {
            break;
        }
        app.animate(unsafe { rl::GetFrameTime() });
        app.draw_frame(now, "");
    }
    app.unload();
    unsafe { rl::CloseWindow() };
    Ok(())
}

/// `status.get` does not include downloads; ask `downloads.list` when permitted.
fn refresh_downloads(host: &mut Host, status: &mut Value) {
    if !host.can("status.read") {
        return;
    }
    if let Ok(answer) = host.call("downloads.list", json!({})) {
        let active = answer["downloads"].as_array().map(|all| all.len()).unwrap_or(0);
        status["downloads"] = json!({ "active": active });
    }
}

fn list(host: &mut Host, apps: &[Value]) -> Result<(), Box<dyn std::error::Error>> {
    println!("mode {} · may {}", host.mode(), host.hello["capabilities"]);
    for app in apps {
        println!(
            "{:<40} {}",
            app["id"].as_str().unwrap_or_default(),
            app["localized_name"].as_str().or_else(|| app["name"].as_str()).unwrap_or_default()
        );
    }
    match host.call("status.get", json!({})) {
        Ok(status) => println!("status {status}"),
        Err(error) => println!("status: {error}"),
    }
    Ok(())
}

impl App {
    fn rebuild(&mut self) {
        self.unload_textures();
        let old_focus = self.tiles.get(self.focus).map(|t| t.id.clone());
        let label = if self.zh { THEMES[self.theme_index].zh } else { THEMES[self.theme_index].en };
        self.tiles = model::build_tiles(&self.apps, &self.status, &self.picks, &self.prefs, &self.tc, label, self.zh);
        if let Some(id) = old_focus {
            if let Some(pos) = self.tiles.iter().position(|t| t.id == id) {
                self.focus = pos;
                self.group = self.tiles[pos].group;
            }
        }
        if self.tiles.get(self.focus).map(|t| t.group) != Some(self.group) {
            self.focus = self.tiles.iter().position(|t| t.group == self.group).unwrap_or(0);
        }
    }

    fn unload_textures(&mut self) {
        for tile in &self.tiles {
            if let Some(tex) = tile.icon {
                unsafe { rl::UnloadTexture(tex) }
            }
        }
    }

    fn notify(&mut self, text: impl Into<String>, now: f32) {
        self.message = text.into();
        self.message_until = now + 3.0;
    }

    fn set_theme(&mut self, index: usize, now: f32) {
        let index = index % THEMES.len();
        let chosen = THEMES[index];
        self.theme_index = index;
        self.theme_focus = index;
        self.tc = chosen.colors();
        self.prefs.theme = Some(chosen.id.to_string());
        self.prefs.save();
        self.rebuild();
        let label = if self.zh { chosen.zh } else { chosen.en };
        self.notify(format!("{} · {label}", if self.zh { "主题" } else { "Theme" }), now);
    }

    fn ensure_focus_visible(&mut self, m: &Metrics) {
        let placed = layout::place(&self.tiles, self.group, m);
        if let Some(p) = placed.iter().find(|p| p.index == self.focus) {
            let view_top = m.top;
            let view_bot = m.h - m.bottom;
            let y = p.y - self.target_scroll;
            if y < view_top {
                self.target_scroll = (p.y - view_top).max(0.0);
            } else if y + p.h > view_bot {
                self.target_scroll = (p.y + p.h - view_bot).max(0.0);
            }
            let max_scroll = layout::content_height(&placed, m);
            self.target_scroll = self.target_scroll.clamp(0.0, max_scroll);
        }
    }

    fn set_group(&mut self, group: usize, m: &Metrics) {
        self.group = group.min(GROUPS.len() - 1);
        self.scroll = 0.0;
        self.target_scroll = 0.0;
        self.focus = self.tiles.iter().position(|t| t.group == self.group).unwrap_or(0);
        self.ensure_focus_visible(m);
    }

    fn handle_input(&mut self, frame: &gizlet_device_input::Frame) -> bool {
        let pressed = |b: Button| frame.presses[b as usize];
        let m = Metrics::new(unsafe { rl::GetScreenWidth() }, unsafe { rl::GetScreenHeight() });
        let now = unsafe { rl::GetTime() as f32 };
        let (sx, sy) = frame.mapped.sticks[0];
        let dir_from_stick = |v: f32| -> (f32, f32) {
            if v > 0.55 { (1.0, 0.0) } else if v < -0.55 { (-1.0, 0.0) } else { (0.0, 0.0) }
        };

        match self.page {
            Page::Start => {
                if pressed(Button::Y) || (self.zoom_target > 0.5 && pressed(Button::B)) {
                    if self.zoom_target > 0.5 {
                        self.zoom_target = 0.0;
                        self.set_group(self.zoom_group, &m);
                    } else {
                        self.zoom_target = 1.0;
                        self.zoom_group = self.group;
                    }
                    return false;
                }
                if self.zoom_target > 0.5 {
                    let dir = if pressed(Button::Right) { (1.0, 0.0) }
                        else if pressed(Button::Left) { (-1.0, 0.0) }
                        else if pressed(Button::Down) { (0.0, 1.0) }
                        else if pressed(Button::Up) { (0.0, -1.0) } else { (0.0, 0.0) };
                    if dir.0 != 0.0 || dir.1 != 0.0 {
                        let next = ((self.zoom_group as i32 + if dir.0 > 0.0 || dir.1 > 0.0 { 1 } else { -1 })
                            .rem_euclid(GROUPS.len() as i32)) as usize;
                        self.zoom_group = next;
                    }
                    if pressed(Button::A) {
                        self.zoom_target = 0.0;
                        self.set_group(self.zoom_group, &m);
                    }
                    return false;
                }
                if pressed(Button::L1) {
                    let g = (self.group + GROUPS.len() - 1) % GROUPS.len();
                    self.set_group(g, &m);
                }
                if pressed(Button::R1) {
                    self.set_group((self.group + 1) % GROUPS.len(), &m);
                }
                if pressed(Button::L2) {
                    let next = (self.theme_index + THEMES.len() - 1) % THEMES.len();
                    self.set_theme(next, now);
                }
                if pressed(Button::R2) {
                    self.set_theme((self.theme_index + 1) % THEMES.len(), now);
                }
                let placed = layout::place(&self.tiles, self.group, &m);
                let dir = if pressed(Button::Right) { (1.0, 0.0) }
                    else if pressed(Button::Left) { (-1.0, 0.0) }
                    else if pressed(Button::Down) { (0.0, 1.0) }
                    else if pressed(Button::Up) { (0.0, -1.0) }
                    else if sx.abs() >= sy.abs() { dir_from_stick(sx) }
                    else { (0.0, sy) };
                if dir.0 != 0.0 || dir.1 != 0.0 {
                    if let Some(next) = layout::navigate(&placed, self.focus, dir) {
                        self.focus = next;
                        self.ensure_focus_visible(&m);
                    }
                }
                if pressed(Button::X) {
                    if self.tiles.get(self.focus).is_some() {
                        self.page = Page::TileMenu;
                        self.menu_focus = 0;
                    } else {
                        self.page = Page::Search;
                    }
                    return false;
                }
                if pressed(Button::Select) {
                    return self.request("system.open", json!({ "target": "home" }));
                }
                if pressed(Button::A) || pressed(Button::Start) {
                    self.press = 1.0;
                    if let Some(tile) = self.tiles.get(self.focus).cloned() {
                        return self.activate(&tile);
                    }
                }
            }
            Page::SettingsHub => {
                let n = SETTINGS_CATEGORIES.len();
                if pressed(Button::Right) { self.settings_focus = (self.settings_focus + 1) % n; }
                if pressed(Button::Left) { self.settings_focus = (self.settings_focus + n - 1) % n; }
                if pressed(Button::Down) { self.settings_focus = (self.settings_focus + 4) % n; }
                if pressed(Button::Up) { self.settings_focus = (self.settings_focus + n - 4) % n; }
                let (sx, sy) = frame.mapped.sticks[0];
                if sx > 0.6 { self.settings_focus = (self.settings_focus + 1) % n; }
                if sx < -0.6 { self.settings_focus = (self.settings_focus + n - 1) % n; }
                if sy > 0.6 { self.settings_focus = (self.settings_focus + 4) % n; }
                if sy < -0.6 { self.settings_focus = (self.settings_focus + n - 4) % n; }
                if pressed(Button::B) {
                    self.page = Page::Start;
                } else if pressed(Button::A) || pressed(Button::Start) {
                    let key = SETTINGS_CATEGORIES[self.settings_focus].0;
                    return self.request("system.open", json!({ "target": format!("settings/{key}") }));
                }
            }
            Page::Search => {
                let n = KEYS.len() * 10;
                if pressed(Button::Right) { self.search_focus = (self.search_focus + 1) % n; }
                if pressed(Button::Left) { self.search_focus = (self.search_focus + n - 1) % n; }
                if pressed(Button::Down) { self.search_focus = (self.search_focus + 10) % n; }
                if pressed(Button::Up) { self.search_focus = (self.search_focus + n - 10) % n; }
                if pressed(Button::X) { self.query.clear(); }
                if pressed(Button::B) {
                    if self.query.is_empty() {
                        self.page = Page::Start;
                    } else {
                        self.query.pop();
                    }
                }
                if pressed(Button::A) {
                    let ch = KEYS[self.search_focus / 10].chars().nth(self.search_focus % 10).unwrap_or(' ');
                    match ch {
                        '-' => { self.query.pop(); }
                        '_' => { self.query.clear(); }
                        _ => {
                            if self.query.chars().count() < 24 {
                                self.query.push(ch);
                            }
                        }
                    }
                }
                if pressed(Button::Start) {
                    if let Some(id) = self.search_results().first().cloned() {
                        return self.request("apps.launch", json!({ "id": id }));
                    }
                }
            }
            Page::Themes => {
                let n = THEMES.len();
                if pressed(Button::Right) { self.theme_focus = (self.theme_focus + 1) % n; }
                if pressed(Button::Left) { self.theme_focus = (self.theme_focus + n - 1) % n; }
                if pressed(Button::Down) { self.theme_focus = (self.theme_focus + 4) % n; }
                if pressed(Button::Up) { self.theme_focus = (self.theme_focus + n - 4) % n; }
                if sx > 0.6 { self.theme_focus = (self.theme_focus + 1) % n; }
                if sx < -0.6 { self.theme_focus = (self.theme_focus + n - 1) % n; }
                if sy > 0.6 { self.theme_focus = (self.theme_focus + 4) % n; }
                if sy < -0.6 { self.theme_focus = (self.theme_focus + n - 4) % n; }
                if pressed(Button::L2) {
                    self.set_theme((self.theme_index + n - 1) % n, now);
                }
                if pressed(Button::R2) {
                    self.set_theme((self.theme_index + 1) % n, now);
                }
                if pressed(Button::B) {
                    self.page = Page::Start;
                } else if pressed(Button::A) || pressed(Button::Start) {
                    self.set_theme(self.theme_focus, now);
                    self.page = Page::Start;
                }
            }
            Page::TileMenu => {
                let items = render::MENU_ITEMS.len();
                if pressed(Button::Down) { self.menu_focus = (self.menu_focus + 1) % items; }
                if pressed(Button::Up) { self.menu_focus = (self.menu_focus + items - 1) % items; }
                if pressed(Button::B) {
                    self.page = Page::Start;
                } else if pressed(Button::A) {
                    let action = self.menu_focus;
                    let focus = self.focus;
                    self.page = Page::Start;
                    if self.tile_menu_action(focus, action, now) {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn search_results(&self) -> Vec<String> {
        let q = self.query.trim().to_lowercase();
        self.tiles
            .iter()
            .filter_map(|t| t.app_id.as_ref().map(|id| (id, &t.name)))
            .filter(|(_, name)| q.is_empty() || name.to_lowercase().contains(&q))
            .take(8)
            .map(|(id, _)| id.clone())
            .collect()
    }

    fn tile_menu_action(&mut self, index: usize, action: usize, now: f32) -> bool {
        let Some(tile) = self.tiles.get(index).cloned() else {
            return false;
        };
        match action {
            0 => return self.activate(&tile),
            1 => {
                let mut tile = tile;
                tile.size = tile.size.next();
                model::apply_pref(&tile, &mut self.prefs);
                self.prefs.save();
                self.tiles[index] = tile;
                let m = Metrics::new(unsafe { rl::GetScreenWidth() }, unsafe { rl::GetScreenHeight() });
                self.ensure_focus_visible(&m);
                let size_label = match self.tiles[index].size {
                    metro_tile_launcher::save::TileSize::Small => if self.zh { "小" } else { "Small" },
                    metro_tile_launcher::save::TileSize::Medium => if self.zh { "中" } else { "Medium" },
                    metro_tile_launcher::save::TileSize::Wide => if self.zh { "宽" } else { "Wide" },
                    metro_tile_launcher::save::TileSize::Large => if self.zh { "大" } else { "Large" },
                };
                self.notify(format!("{} → {size_label}", self.tiles[index].name), now);
            }
            2 => {
                let mut tile = tile;
                tile.live = tile.live.next();
                model::apply_pref(&tile, &mut self.prefs);
                self.prefs.save();
                self.tiles[index] = tile;
                self.notify(format!("{} -> {}", self.tiles[index].name, self.tiles[index].live.label()), now);
            }
            3 => {
                let pinned = self.prefs.get(&tile.id).is_some_and(|p| p.pinned);
                let entry = self.prefs.tiles.entry(tile.id.clone()).or_insert_with(|| {
                    metro_tile_launcher::save::TilePref { size: tile.size, live: tile.live, pinned: false }
                });
                entry.pinned = !pinned;
                if !self.prefs.order.contains(&tile.id) {
                    self.prefs.order.push(tile.id.clone());
                }
                self.prefs.save();
                self.rebuild();
                self.notify(if self.zh {
                    if pinned { "已取消固定" } else { "已固定到开始屏幕" }
                } else if pinned {
                    "Unpinned"
                } else {
                    "Pinned to Start"
                }, now);
            }
            4 => {
                self.page = Page::Themes;
                self.theme_focus = self.theme_index;
            }
            5 => {
                if let Some(id) = &tile.app_id {
                    return self.request("system.open", json!({ "target": format!("app_detail/{id}") }));
                }
                return self.activate(&tile);
            }
            6 => {
                if let Some(id) = &tile.app_id {
                    return self.request("system.open", json!({ "target": format!("store/detail/{id}") }));
                }
                return self.request("system.open", json!({ "target": "store" }));
            }
            _ => {}
        }
        false
    }

    fn activate(&mut self, tile: &Tile) -> bool {
        match &tile.action {
            Action::Launch(id) => self.request("apps.launch", json!({ "id": id })),
            Action::Open(target) => self.request("system.open", json!({ "target": target })),
            Action::Device(method, params) => {
                if self.host.can("device.control") {
                    match self.host.call(method, params.clone()) {
                        Ok(_) => {
                            self.status = self.host.call("status.get", json!({})).unwrap_or(Value::Null);
                            self.rebuild();
                        }
                        Err(error) => self.notify(error.to_string(), unsafe { rl::GetTime() as f32 }),
                    }
                } else {
                    self.notify("Allow Device control in launcher details", unsafe { rl::GetTime() as f32 });
                }
                false
            }
            Action::Search => {
                self.page = Page::Search;
                self.query.clear();
                self.search_focus = 0;
                false
            }
            Action::SettingsHub => {
                self.page = Page::SettingsHub;
                self.settings_focus = 0;
                false
            }
            Action::ThemePicker => {
                self.page = Page::Themes;
                self.theme_focus = self.theme_index;
                false
            }
        }
    }

    fn request(&mut self, method: &str, params: Value) -> bool {
        match self.host.call(method, params) {
            Ok(answer) => host::must_exit(&answer),
            Err(HostError { code, .. }) if code == "permission_denied" && self.host.mode() == "preview" => {
                self.notify(if self.zh { "预览模式：仅查看" } else { "Preview mode: viewing only" }, unsafe { rl::GetTime() as f32 });
                false
            }
            Err(error) => {
                self.notify(error.to_string(), unsafe { rl::GetTime() as f32 });
                false
            }
        }
    }

    fn animate(&mut self, dt: f32) {
        self.zoom += (self.zoom_target - self.zoom) * (dt * 9.0).min(1.0);
        self.scroll += (self.target_scroll - self.scroll) * (dt * 12.0).min(1.0);
        self.press = (self.press - dt * 5.0).max(0.0);
    }

    fn prepare_shot(&mut self, scene: &str) {
        self.page = Page::Start;
        self.zoom = 0.0;
        self.zoom_target = 0.0;
        self.group = 0;
        self.focus = self.tiles.iter().position(|t| t.group == 0).unwrap_or(0);
        match scene {
            "settings" => self.page = Page::SettingsHub,
            "zoom" => { self.zoom = 1.0; self.zoom_target = 1.0; self.zoom_group = 0; }
            "search" => { self.page = Page::Search; self.query = "a".into(); }
            "live" => {
                // Focus a wide Peek tile at mid-transition to show the live animation.
                self.focus = self.tiles.iter().position(|t| t.id == "sys.settings").unwrap_or(self.focus);
            }
            "menu" => { self.page = Page::TileMenu; self.menu_focus = 1; }
            "themes" | "theme" => { self.page = Page::Themes; self.theme_focus = self.theme_index; }
            _ => {}
        }
    }

    fn draw_frame(&mut self, t: f32, shot_path: &str) {
        let m = Metrics::new(unsafe { rl::GetScreenWidth() }, unsafe { rl::GetScreenHeight() });
        let hint = match self.page {
            Page::Start => if self.zoom_target > 0.5 {
                if self.zh { HINTS_ZOOM_ZH } else { HINTS_ZOOM }
            } else if self.zh { HINTS_START_ZH } else { HINTS_START },
            Page::SettingsHub => if self.zh { HINTS_SETTINGS_ZH } else { HINTS_SETTINGS },
            Page::Search => if self.zh { HINTS_SEARCH_ZH } else { HINTS_SEARCH },
            Page::Themes => if self.zh { HINTS_THEMES_ZH } else { HINTS_THEMES },
            Page::TileMenu => if self.zh { "↑↓ 选择  A 确认  B 返回" } else { "Up/Down select  A confirm  B back" },
        };
        let mut learn: Vec<&str> = vec![hint, &self.message];
        learn.extend(self.tiles.iter().flat_map(|t| [t.name.as_str(), t.subtitle.as_str(), t.info_face.as_str()]));
        for g in GROUPS { learn.push(g.0); learn.push(g.1); }
        for (_, en, cn) in SETTINGS_CATEGORIES { learn.push(en); learn.push(cn); }
        for th in THEMES { learn.push(th.en); learn.push(th.zh); }
        for row in KEYS { learn.push(row); }
        for item in render::MENU_ITEMS { learn.push(item); }
        for item in render::MENU_ITEMS_ZH { learn.push(item); }
        for label in [
            "最近动态", "LIVE UPDATE", "状态 · 点击打开", "STATUS · OPEN",
            "Ready to play", "Recently played", "Update available",
            "磁贴启动器", "METRO START", "系统设置", "SETTINGS",
            "系统设置 · 全部 22 项", "SETTINGS · ALL 22 CATEGORIES",
            "语义缩放 · 选择分组 (Y 返回)", "SEMANTIC ZOOM · CHOOSE A GROUP (Y back)",
            "配色主题 · A 应用 · B 返回 · L2/R2 快速切换", "COLOR THEMES · A apply · B back · L2/R2 quick switch",
            "搜索应用 · A 输入 · B 退格 · Start 打开", "SEARCH APPS · A type · B backspace · Start open",
            "磁贴选项", "TILE OPTIONS", "应用搜索", "SEARCH", "配色主题", "THEMES",
            "打开", "Open", "未连接", "not connected", "后台播放中", "BG AUDIO",
            "主题", "Theme", "DEL", "CLR", "SPACE",
            "我的口袋", "打开内置游戏库视图", "音量", "调节", "亮度", "电池",
            "电源与睡眠", "全部 22 项系统设置", "正在播放", "后台音乐播放中",
            "商店", "浏览、搜索与更新", "搜索", "查找已安装应用", "服务", "后台服务",
            "配置文件", "切换配置文件", "系统主页", "内置启动器",
            "平台 / 列表 / 搜索视图", "应用更新", "个应用可更新",
            "商店搜索", "浏览商店目录", "资源扫描", "索引外部游戏卡",
            "商店精选 · A 查看", "离线 · 请检查 Wi-Fi",
            "有可用更新", "最近游玩", "就绪",
            "已固定到开始屏幕", "已取消固定", "预览模式：仅查看",
            "小", "中", "宽", "大", "→",
        ] {
            learn.push(label);
        }
        let results = self.search_results();
        for result in &results { learn.push(result.as_str()); }
        self.fonts.learn(learn);
        let section = match self.page {
            Page::Start => if self.zh { GROUPS[self.group].1 } else { GROUPS[self.group].0 },
            Page::SettingsHub => if self.zh { "系统设置" } else { "SETTINGS" },
            Page::Search => if self.zh { "应用搜索" } else { "SEARCH" },
            Page::Themes => if self.zh { "配色主题" } else { "THEMES" },
            Page::TileMenu => if self.zh { "磁贴选项" } else { "TILE OPTIONS" },
        };

        unsafe {
            rl::BeginDrawing();
        }
        // Bake on first frame or theme change inside raylib's drawing session,
        // before borrowing self.fonts / self.tc for the rest of the frame.
        self.backdrop.ensure(&m, &self.tc, THEMES[self.theme_index].id);
        let fonts = &self.fonts;
        let tc = &self.tc;
        if !self.backdrop.draw(&m) {
            render::draw_background(&m, t, tc);
        }
        render::draw_status_bar(&m, &self.status, &fonts, self.zh, self.other_audio.playing(), section, tc);

        match if self.page == Page::TileMenu { Page::Start } else { self.page } {
            Page::Start => {
                let placed = layout::place(&self.tiles, self.group, &m);
                let max_scroll = layout::content_height(&placed, &m);
                let scroll = self.scroll.min(max_scroll);
                if self.zoom > 0.01 {
                    let counts: Vec<usize> = (0..GROUPS.len()).map(|g| self.tiles.iter().filter(|t| t.group == g).count()).collect();
                    render::draw_semantic_zoom(&m, self.zoom, self.zoom_group, &counts, &fonts, self.zh, tc);
                }
                if self.zoom < 0.99 {
                    for p in &placed {
                        let tile = &self.tiles[p.index];
                        render::draw_tile(tile, p, t, p.index == self.focus, self.press, scroll, &m, &fonts, self.zh, tc);
                    }
                }
            }
            Page::SettingsHub => {
                render::settings_hub(&m, self.settings_focus, &self.status, &fonts, self.zh, tc);
            }
            Page::Search => {
                let results: Vec<String> = self.search_results().iter().take(3).map(|id| {
                    self.tiles.iter().find(|t| t.app_id.as_deref() == Some(id.as_str())).map(|t| t.name.clone()).unwrap_or_default()
                }).collect();
                render::draw_search(&m, &self.query, self.search_focus, &results, &fonts, self.zh, tc);
            }
            Page::Themes => {
                render::draw_theme_picker(&m, self.theme_focus, &fonts, self.zh, tc);
            }
            Page::TileMenu => {}
        }
        if self.page == Page::TileMenu {
            if let Some(tile) = self.tiles.get(self.focus) {
                render::draw_tile_menu(&m, tile, self.menu_focus, &fonts, self.zh, tc);
            }
        }

        let now = t;
        if !self.message.is_empty() && now < self.message_until {
            render::toast(&m, &self.message, &fonts, tc);
        }
        render::draw_hint_bar(&m, &fonts, self.zh, hint, tc);
        unsafe {
            rl::EndDrawing();
            if !shot_path.is_empty() {
                // raylib 6 resolves screenshots against its basePath (the startup cwd),
                // so callers pass a path relative to the project root such as store/shot.png.
                let name = std::ffi::CString::new(shot_path).unwrap_or_default();
                rl::TakeScreenshot(name.as_ptr());
            }
        }
    }

    fn unload(&mut self) {
        self.unload_textures();
        self.backdrop.unload();
        self.fonts.unload();
    }
}
