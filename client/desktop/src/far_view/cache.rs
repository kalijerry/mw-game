//! 超远景窗口内的原始取样。仅在现有取样器请求缺格时查缓存或计算。

use super::cache_disk::{Disk, Key};
use mw_horizon::{Cell, CELL, SIZE};
use mw_world::Coord;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::OnceLock;

pub(super) mod buildings;

pub(super) const SIDE: usize = 128;
const STEP: Coord = CELL as Coord;
const SPAN: Coord = SIDE as Coord * STEP;

pub(super) struct Tile {
    pub(super) at: [Coord; 2],
    pub(super) cells: Box<[OnceLock<Cell>]>,
    dirty: AtomicBool,
}

impl Tile {
    pub(super) fn empty(at: [Coord; 2]) -> Self {
        Self {
            at,
            cells: (0..SIDE * SIDE).map(|_| OnceLock::new()).collect(),
            dirty: AtomicBool::new(false),
        }
    }
}

pub(super) struct Cache {
    disk: Disk,
    min: [Coord; 2],
    width: usize,
    tiles: Vec<Tile>,
}

impl Cache {
    pub(super) fn open(key: Key) -> Option<Self> {
        let root = crate::storage::directory()
            .ok()?
            .join("cache/horizon-samples");
        Some(Self::new(root, key))
    }

    pub(super) fn new(root: PathBuf, key: Key) -> Self {
        Self {
            disk: Disk::new(root, key),
            min: [0; 2],
            width: 0,
            tiles: Vec::new(),
        }
    }

    pub(super) fn recenter(&mut self, origin: [Coord; 2], expired: impl Fn() -> bool) -> bool {
        self.min = origin.map(|v| v.div_euclid(SPAN));
        let max = origin.map(|v| (v + (SIZE as Coord - 1) * STEP).div_euclid(SPAN));
        self.width = (max[0] - self.min[0] + 1) as usize;
        let mut old: HashMap<_, _> = self
            .tiles
            .drain(..)
            .filter(|t| (0..2).all(|axis| (self.min[axis]..=max[axis]).contains(&t.at[axis])))
            .map(|tile| (tile.at, tile))
            .collect();

        // 仍在窗口里的块留在内存，不再访问磁盘。
        let complete = old.len() == self.width * (max[1] - self.min[1] + 1) as usize;
        let guard = if complete { None } else { self.disk.lock() };
        for z in self.min[1]..=max[1] {
            for x in self.min[0]..=max[0] {
                if expired() {
                    return false;
                }
                let at = [x, z];
                let tile = old.remove(&at).or_else(|| {
                    let _guard = guard.as_ref()?;
                    self.disk.load(at)
                });
                self.tiles.push(tile.unwrap_or_else(|| Tile::empty(at)));
            }
        }
        true
    }

    pub(super) fn sample(&self, x: Coord, z: Coord, build: impl FnOnce() -> Cell) -> Cell {
        let tx = (x.div_euclid(SPAN) - self.min[0]) as usize;
        let tz = (z.div_euclid(SPAN) - self.min[1]) as usize;
        let tile = &self.tiles[tx + tz * self.width];
        let col = (x.rem_euclid(SPAN) / STEP) as usize;
        let row = (z.rem_euclid(SPAN) / STEP) as usize;
        *tile.cells[col + row * SIDE].get_or_init(|| {
            if !tile.dirty.load(Relaxed) {
                tile.dirty.store(true, Relaxed);
            }
            build()
        })
    }

    pub(super) fn save(&mut self) {
        if !self.tiles.iter().any(|tile| tile.dirty.load(Relaxed)) {
            return;
        }
        let Some(_guard) = self.disk.lock() else {
            return;
        };
        self.disk
            .save(self.tiles.iter().filter(|tile| tile.dirty.load(Relaxed)));
        // 坏盘或权限问题时，当前窗口仍可用。放弃持续重试同一批数据。
        for tile in &mut self.tiles {
            *tile.dirty.get_mut() = false;
        }
    }
}
