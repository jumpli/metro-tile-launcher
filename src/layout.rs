//! Windows 8 Start-screen grid geometry: 8 columns, variable tile spans,
//! row-major packing, nearest-tile focus navigation and group panning.

use crate::model::Tile;
use crate::save::TileSize;

#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub w: f32,
    pub h: f32,
    pub scale: f32,
    pub margin: f32,
    pub top: f32,
    pub bottom: f32,
    pub unit: f32,
    pub gap: f32,
    pub cols: u8,
}

impl Metrics {
    pub fn new(w: i32, h: i32) -> Metrics {
        let w = w.max(320) as f32;
        let h = h.max(240) as f32;
        let scale = (w / 1024.0).min(h / 768.0);
        let margin = 30.0 * scale;
        let top = 58.0 * scale;
        let bottom = 34.0 * scale;
        let gap = 8.0 * scale;
        let cols = 8;
        let unit = (w - 2.0 * margin - (cols - 1) as f32 * gap) / cols as f32;
        Metrics { w, h, scale, margin, top, bottom, unit, gap, cols }
    }

    pub fn cell(&self, col: u8, row: u8, cw: u8, ch: u8) -> (f32, f32, f32, f32) {
        let x = self.margin + col as f32 * (self.unit + self.gap);
        let y = self.top + row as f32 * (self.unit + self.gap);
        let w = cw as f32 * self.unit + (cw - 1) as f32 * self.gap;
        let h = ch as f32 * self.unit + (ch - 1) as f32 * self.gap;
        (x, y, w, h)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub index: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub col: u8,
    pub row: u8,
}

impl Placed {
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

/// Packs one group's tiles into the 8-column Start grid.
pub fn place(tiles: &[Tile], group: usize, m: &Metrics) -> Vec<Placed> {
    let mut out = Vec::new();
    let mut occupied = vec![false; m.cols as usize * 64];
    let mut col = 0u8;
    let mut row = 0u8;
    for (index, tile) in tiles.iter().enumerate().filter(|(_, t)| t.group == group) {
        let (cw, ch) = tile.size.cells();
        // Find the first row-major slot where the tile fits.
        let mut found = false;
        for _attempt in 0..512 {
            if col + cw <= m.cols && fits(&occupied, m.cols as usize, col, row, cw, ch) {
                found = true;
                break;
            }
            col += 1;
            if col + cw > m.cols {
                col = 0;
                row += 1;
            }
        }
        if !found {
            break;
        }
        mark(&mut occupied, m.cols as usize, col, row, cw, ch);
        let (x, y, w, h) = m.cell(col, row, cw, ch);
        out.push(Placed { index, x, y, w, h, col, row });
        col += cw;
        if col >= m.cols {
            col = 0;
            row += 1;
        }
    }
    out
}

fn fits(occupied: &[bool], cols: usize, col: u8, row: u8, cw: u8, ch: u8) -> bool {
    for dr in 0..ch {
        for dc in 0..cw {
            let idx = (row + dr) as usize * cols + (col + dc) as usize;
            if idx >= occupied.len() || occupied[idx] {
                return false;
            }
        }
    }
    true
}

fn mark(occupied: &mut [bool], cols: usize, col: u8, row: u8, cw: u8, ch: u8) {
    for dr in 0..ch {
        for dc in 0..cw {
            let idx = (row + dr) as usize * cols + (col + dc) as usize;
            if idx < occupied.len() {
                occupied[idx] = true;
            }
        }
    }
}

pub fn content_height(placed: &[Placed], m: &Metrics) -> f32 {
    let bottom = placed.iter().map(|p| p.y + p.h).fold(m.top, f32::max);
    (bottom - (m.h - m.bottom) + 16.0 * m.scale).max(0.0)
}

/// Nearest tile in the pressed direction; wraps to the opposite edge when needed.
pub fn navigate(placed: &[Placed], current: usize, dir: (f32, f32)) -> Option<usize> {
    if placed.is_empty() {
        return None;
    }
    let pos = placed.iter().position(|p| p.index == current).unwrap_or(0);
    let (cx, cy) = placed[pos].center();
    let mut best: Option<(usize, f32)> = None;
    for (i, p) in placed.iter().enumerate() {
        if i == pos {
            continue;
        }
        let (x, y) = p.center();
        let dx = x - cx;
        let dy = y - cy;
        let along = dx * dir.0 + dy * dir.1;
        if along <= 4.0 {
            continue;
        }
        let across = (-dx * dir.1 + dy * dir.0).abs();
        let score = along + across * 2.4;
        if best.is_none_or(|(_, b)| score < b) {
            best = Some((i, score));
        }
    }
    best.map(|(i, _)| placed[i].index)
}

pub fn span(size: TileSize) -> (u8, u8) {
    size.cells()
}
