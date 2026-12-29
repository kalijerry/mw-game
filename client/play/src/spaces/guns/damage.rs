//! 记录稀疏损伤的变化，不重建全船拓扑。舰炮和载具快照可以先后到达。

use crate::spaces::fleet::Yard;
use glam::DVec3;
use mw_fleet::SeamId;
use mw_space_store::SpaceKey;
use mw_world::Coord;
use std::collections::{BTreeMap, BTreeSet};

/// 只匹配命中前后一小段时间的增量，读入存档中的旧损伤不发声。
const GRACE: f64 = 0.65;

#[derive(Default)]
pub(super) struct History {
    initialized: bool,
    revision: Option<u64>,
    cells: BTreeMap<[Coord; 3], (u16, u16)>,
    severed: BTreeSet<SeamId>,
    fresh: Vec<(DVec3, f64)>,
    seam: Option<f64>,
    flood: f32,
    water: Option<f64>,
    next_water: f64,
}

impl History {
    pub(super) fn sample(&mut self, yard: &Yard, key: SpaceKey, now: f64) {
        let flood = yard.fleet.status(key).map_or(0., |s| s.flood);
        if self.initialized && flood > self.flood + 0.0001 {
            self.water = Some(now);
        }
        self.flood = flood;
        let known = std::mem::replace(&mut self.initialized, true);
        let armor = yard.fleet.armor_state(key);
        let rev = armor.map(|s| s.rev());
        if self.revision == rev {
            return;
        }
        self.revision = rev;
        let Some(state) = armor else {
            self.cells.clear();
            self.severed.clear();
            self.fresh.clear();
            self.seam = None;
            return;
        };
        let [dx, dz] = yard
            .fleet
            .heading(key)
            .unwrap_or_default()
            .way()
            .map(f64::from);
        self.fresh.retain(|(_, at)| now - *at <= GRACE);
        let mut cells = BTreeMap::new();
        for (&cell, dmg) in state.cells() {
            let k = cell.map(Coord::from);
            let pair = (dmg.dent_q.unsigned_abs(), dmg.strain_q);
            let prev = self.cells.get(&k).copied().unwrap_or_default();
            if known && (pair.0 > prev.0 || pair.1 > prev.1) {
                // 以格心为原点绕竖轴转回附着空间，避开负方向格子的边界歧义。
                let [x, y, z] = cell.map(|n| f64::from(n) + 0.5);
                let local = DVec3::new(-dz * x - dx * z, y, dx * x - dz * z);
                if self.fresh.len() < 64 {
                    self.fresh.push((local, now));
                }
            }
            cells.insert(k, pair);
        }
        self.cells = cells;
        if known && !state.severed_seams().is_subset(&self.severed) {
            self.seam = Some(now);
        }
        self.severed.clone_from(state.severed_seams());
    }

    /// 一处凹陷只配给一个邻近的命中点，同一格再次加深也能重新触发。
    pub(super) fn take_dent(&mut self, local: DVec3, now: f64) -> bool {
        self.fresh.retain(|(_, at)| now - *at <= GRACE);
        let mut found = false;
        self.fresh.retain(|(cell, _)| {
            let near = cell.distance_squared(local) <= 2.25;
            found |= near;
            !near
        });
        found
    }

    pub(super) fn take_seam(&mut self, now: f64) -> bool {
        self.seam.take().is_some_and(|t| now - t <= GRACE)
    }

    pub(super) fn take_water(&mut self, now: f64) -> bool {
        if now >= self.next_water && self.water.take().is_some_and(|t| now - t <= GRACE) {
            self.next_water = now + 0.55;
            return true;
        }
        false
    }
}
