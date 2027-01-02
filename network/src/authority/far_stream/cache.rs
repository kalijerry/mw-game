//! 以维度、瓦片和步长为键。每块各自串行，一块慢瓦片不会占着全局锁。
use super::budget::Budget;
use super::{
    overlay, wire, Column, EditIndex, Key, StreamLimits, Tile, COUNT, MAX_NAMES, NAME_BYTES, SIDE,
};
use crate::authority::service::loader::Loader;
use crate::dimension::DimensionId;
use crate::sync::Scene;
use anyhow::{ensure, Context, Result};
use mw_world::{BlockId, BlockPos, ChunkPos, Coord, NameTable, AIR};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::sync::Mutex as AsyncMutex;

const CAPACITY: usize = 96;
const MAX_EDITS: usize = 4096;
type Slot = Arc<AsyncMutex<Entry>>;
type Slots = BTreeMap<(DimensionId, Key), (Instant, Slot)>;

pub(in crate::authority) struct ServerCache {
    pub(super) budget: Arc<Budget>,
    slots: Mutex<Slots>,
}

impl ServerCache {
    pub(in crate::authority) fn new(limits: StreamLimits) -> Self {
        Self {
            budget: Budget::new(limits),
            slots: Mutex::default(),
        }
    }

    pub(super) fn entry(&self, dim: DimensionId, key: Key) -> Slot {
        let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        let id = (dim, key);
        if let Some((seen, slot)) = slots.get_mut(&id) {
            *seen = now;
            return slot.clone();
        }
        if slots.len() >= CAPACITY {
            // 全局并发远低于容量，使用中的槽绝不淘汰。
            let old = slots
                .iter()
                .filter(|(_, (_, s))| Arc::strong_count(s) == 1)
                .min_by_key(|(_, (last, _))| last)
                .map(|(k, _)| k.clone())
                .unwrap();
            slots.remove(&old);
        }
        let slot = Slot::default();
        slots.insert(id, (now, slot.clone()));
        slot
    }
}

pub(super) struct Input {
    pub loader: Arc<Loader>,
    pub end: u64,
    pub reset: bool,
    pub changes: Vec<(BlockPos, BlockId)>,
    pub scenes: Vec<Arc<Scene>>,
    pub names: Arc<NameTable>,
}

#[derive(Default)]
pub(super) struct Entry {
    pub cursor: Option<u64>,
    data: Option<Data>,
}

struct Data {
    natural: Vec<Column>,
    saved: BTreeMap<BlockPos, BlockId>,
    sources: BTreeSet<ChunkPos>,
    current: Tile,
    previous: Option<(EditIndex, Vec<u8>)>,
    full: Vec<u8>,
    visibility: Vec<ChunkPos>,
}

impl Entry {
    pub(super) fn update(&mut self, key: Key, input: Input) -> Result<()> {
        if self.data.is_none() {
            self.data = Some(Data::new(key, &input.loader)?);
        }
        let data = self.data.as_mut().unwrap();
        let end = input.end;
        if self.cursor.is_none()
            || input.reset
            || !input.changes.is_empty()
            || !input.scenes.is_empty()
        {
            data.merge(input)?;
        }
        self.cursor = Some(end);
        Ok(())
    }

    pub(super) fn visible(&self) -> &[ChunkPos] {
        &self.data.as_ref().unwrap().visibility
    }

    pub(super) fn answer(&self, known: EditIndex) -> Vec<u8> {
        let data = self.data.as_ref().unwrap();
        if known == data.current.index {
            return vec![wire::CURRENT];
        }
        if let Some((base, delta)) = &data.previous {
            if *base == known && delta.len() < data.full.len() {
                return delta.clone();
            }
        }
        data.full.clone()
    }
}

fn paint(names: &mut Vec<String>, name: &str) -> Result<u16> {
    if let Some(i) = names.iter().position(|n| n == name) {
        return Ok(i as u16);
    }
    ensure!(
        names.len() < MAX_NAMES && !name.is_empty() && name.len() <= NAME_BYTES,
        "far palette full"
    );
    names.push(name.to_owned());
    Ok((names.len() - 1) as u16)
}

impl Data {
    fn new(key: Key, loader: &Loader) -> Result<Self> {
        let [x, z] = key.origin()?;
        let d = Coord::from(key.step);
        let mut palette = Vec::new();
        let mut natural = Vec::with_capacity(COUNT);
        for row in 0..SIDE as Coord {
            for col in 0..SIDE as Coord {
                let (y, name) = loader
                    .far_surface(x + col * d + d / 2, z + row * d + d / 2)
                    .context("no far surface")?;
                natural.push(Column {
                    y,
                    paint: paint(&mut palette, name)?,
                });
            }
        }
        let current = Tile {
            key,
            index: EditIndex::default(),
            palette,
            columns: Vec::new(),
        };
        Ok(Self {
            natural,
            saved: BTreeMap::new(),
            sources: BTreeSet::new(),
            current,
            previous: None,
            full: Vec::new(),
            visibility: Vec::new(),
        })
    }

    fn merge(&mut self, input: Input) -> Result<()> {
        let mut next = self.current.clone();
        let mut saved = if input.reset {
            BTreeMap::new()
        } else {
            self.saved.clone()
        };
        let loaded = overlay::tops(&input.scenes, next.key, &self.natural);
        for (at, id) in loaded.into_iter().chain(input.changes) {
            let i = next.key.slot(at.x, at.z).context("foreign far edit")?;
            if id != AIR && at.y >= self.natural[i].y {
                if saved.len() == MAX_EDITS && !saved.contains_key(&at) {
                    saved.pop_first();
                }
                saved.insert(at, id);
            } else {
                saved.remove(&at);
            }
        }
        next.columns.clone_from(&self.natural);
        let mut tops = vec![None; COUNT];
        for (&at, &id) in &saved {
            let i = next.key.slot(at.x, at.z).context("foreign far edit")?;
            if next.columns[i].y <= at.y {
                next.columns[i].y = at.y;
                tops[i] = Some((at.chunk(), id));
            }
        }
        let mut visible = self.sources.clone();
        for (i, top) in tops.into_iter().enumerate() {
            let Some((chunk, id)) = top else { continue };
            let name = input
                .names
                .names()
                .get(id.0 as usize)
                .context("unknown far block")?;
            let before = next.palette.len();
            // 调色板已满时仍更新高度，用原地表颜色替代未知外观。
            if let Ok(p) = paint(&mut next.palette, name) {
                next.columns[i].paint = p;
                if next.palette.len() != before {
                    self.sources.insert(chunk);
                }
            }
            visible.insert(chunk);
        }
        self.saved = saved;
        let [x, z] = next.key.origin()?;
        let d = Coord::from(next.key.step);
        for (i, c) in next.columns.iter().enumerate() {
            let (col, row) = ((i % SIDE) as Coord, (i / SIDE) as Coord);
            visible.insert(BlockPos::new(x + col * d + d / 2, c.y, z + row * d + d / 2).chunk());
        }
        self.visibility = visible.into_iter().collect();
        if next == self.current {
            return Ok(());
        }
        next.index.version += 1;
        next.index.digest = wire::digest(&next);
        self.full = wire::full(&next);
        self.previous = (self.current.index.version != 0)
            .then(|| (self.current.index, wire::delta(&next, &self.current)));
        self.current = next;
        Ok(())
    }
}
