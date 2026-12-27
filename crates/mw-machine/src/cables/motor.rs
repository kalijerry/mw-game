//! 单机电机：贴着机器、自己接着电缆的一格。它带的那台机器新开的批次快一些，功率不变，
//! 所以每批少耗电。一台电机只带一台机器，一台机器只认最好的那台电机；绝缘级别低于
//! 机器要求的电机带不动它。靠传动轴转的机器没接电缆，电机帮不上忙。
//!
//! 结果只由方块摆法决定，不入档：每次重新接线后按当时的世界重算。

use super::skeleton::{chunk_span, CableIndex};
use super::CableMap;
use crate::Factory;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, Face};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Motor {
        pct: u32,
        class: u8,
    },
    /// 热机器：装它旁边的电机至少要这个绝缘级别。
    Hot(u8),
}

#[derive(Default)]
pub(super) struct Motors {
    kinds: BTreeMap<BlockId, Kind>,
    at: BTreeMap<BlockPos, Kind>,
}

impl Motors {
    pub(super) fn is_part(&self, block: BlockId) -> bool {
        self.kinds.contains_key(&block)
    }

    pub(super) fn is_motor_at(&self, pos: BlockPos) -> bool {
        matches!(self.at.get(&pos), Some(Kind::Motor { .. }))
    }

    pub(super) fn set(&mut self, pos: BlockPos, block: BlockId) -> bool {
        match self.kinds.get(&block) {
            Some(&kind) => self.at.insert(pos, kind) != Some(kind),
            None => self.at.remove(&pos).is_some(),
        }
    }

    pub(super) fn reconcile(&mut self, c: ChunkPos, chunk: &Chunk) -> bool {
        if self.kinds.is_empty() {
            return false;
        }
        let stale: Vec<BlockPos> = self
            .at
            .range(chunk_span(c))
            .map(|(&p, _)| p)
            .filter(|p| p.chunk() == c)
            .collect();
        let has = chunk.palette().iter().any(|b| self.kinds.contains_key(b));
        if !has && stale.is_empty() {
            return false;
        }
        let origin = c.origin();
        let found: BTreeMap<BlockPos, Kind> = chunk
            .iter()
            .filter(|_| has)
            .filter_map(|(l, b)| {
                let pos = origin.offset([l.x.into(), l.y.into(), l.z.into()]);
                self.kinds.get(&b).map(|&kind| (pos, kind))
            })
            .collect();
        let mut changed = false;
        for p in stale.into_iter().filter(|p| !found.contains_key(p)) {
            changed |= self.at.remove(&p).is_some();
        }
        for (p, kind) in found {
            changed |= self.at.insert(p, kind) != Some(kind);
        }
        changed
    }
}

impl CableMap {
    /// 登记一种单机电机：带的机器快 `pct`%，绝缘级别 `class`。
    pub fn register_motor_unit(&mut self, block: BlockId, pct: u32, class: u8) {
        self.layout = None;
        self.motors.kinds.insert(block, Kind::Motor { pct, class });
    }

    /// 登记一种热机器：装它旁边的电机绝缘级别不能低于 `class`。
    pub fn register_hot_machine(&mut self, block: BlockId, class: u8) {
        self.layout = None;
        self.motors.kinds.insert(block, Kind::Hot(class));
    }

    pub(crate) fn alias_motor(&mut self, base: BlockId, variant: BlockId) {
        if let Some(&kind) = self.motors.kinds.get(&base) {
            self.layout = None;
            self.motors.kinds.insert(variant, kind);
        }
    }
}

impl Factory {
    /// 按这次接线结果给机器配电机。
    pub(super) fn bind_motors(&mut self, cables: &CableIndex) {
        if self.cables.motors.kinds.is_empty() {
            return;
        }
        let touches = |p: BlockPos| {
            Face::ALL
                .iter()
                .any(|&f| cables.get(p.neighbor(f)).is_some())
        };
        let parts = &self.cables.motors.at;
        let mut motors: Vec<(u32, BlockPos, u8)> = parts
            .iter()
            .filter_map(|(&p, &k)| match k {
                Kind::Motor { pct, class } if touches(p) => Some((pct, p, class)),
                _ => None,
            })
            .collect();
        motors.sort_by_key(|&(pct, pos, _)| (std::cmp::Reverse(pct), pos));
        let mut boost = BTreeMap::new();
        let mut taken = BTreeSet::new();
        for (pct, pos, class) in motors {
            let found = Face::ALL.iter().find_map(|&f| {
                let next = pos.neighbor(f);
                let id = self.machines.machine_at(next)?;
                let home = self.machines.bodies.home(next).unwrap_or(next);
                let cabled = touches(home) || self.machines.bodies.cells(home).any(touches);
                let need = match parts.get(&home) {
                    Some(Kind::Hot(need)) => *need,
                    _ => 1,
                };
                (cabled && class >= need && !taken.contains(&id)).then_some(id)
            });
            if let Some(id) = found {
                taken.insert(id);
                boost.insert(id, pct);
            }
        }
        for (id, _) in self.machines.attachments() {
            let pct = boost.get(&id).copied().unwrap_or(0);
            self.plant.machine_mut(id).set_motor_boost(pct);
        }
    }
}
