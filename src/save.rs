//! Per-profile tile customizations (size, live style, pin order), kept private
//! in GIZLET_SAVE_DIR. Gizlet OS gives each profile its own save directory.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TileSize {
    Small,
    Medium,
    Wide,
    Large,
}

impl TileSize {
    pub fn cells(self) -> (u8, u8) {
        match self {
            TileSize::Small => (1, 1),
            TileSize::Medium => (2, 2),
            TileSize::Wide => (4, 2),
            TileSize::Large => (4, 4),
        }
    }

    pub fn next(self) -> TileSize {
        match self {
            TileSize::Small => TileSize::Medium,
            TileSize::Medium => TileSize::Wide,
            TileSize::Wide => TileSize::Large,
            TileSize::Large => TileSize::Small,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveStyle {
    Peek,
    Flip,
    Cycle,
    Static,
}

impl LiveStyle {
    pub fn next(self) -> LiveStyle {
        match self {
            LiveStyle::Peek => LiveStyle::Flip,
            LiveStyle::Flip => LiveStyle::Cycle,
            LiveStyle::Cycle => LiveStyle::Static,
            LiveStyle::Static => LiveStyle::Peek,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            LiveStyle::Peek => "Peek",
            LiveStyle::Flip => "Flip",
            LiveStyle::Cycle => "Cycle",
            LiveStyle::Static => "Static",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TilePref {
    pub size: TileSize,
    pub live: LiveStyle,
    pub pinned: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(default)]
    pub tiles: BTreeMap<String, TilePref>,
    #[serde(default)]
    pub order: Vec<String>,
    #[serde(default)]
    pub accent: Option<String>,
    #[serde(default)]
    pub theme: Option<String>,
}

fn path() -> Option<PathBuf> {
    std::env::var_os("GIZLET_SAVE_DIR")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .map(|dir| dir.join("metro-tiles.json"))
}

impl Prefs {
    pub fn load() -> Prefs {
        path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(p) = path() {
            if let Ok(json) = serde_json::to_string_pretty(self) {
                let _ = std::fs::write(p, json);
            }
        }
    }

    pub fn get(&self, id: &str) -> Option<&TilePref> {
        self.tiles.get(id)
    }
}
