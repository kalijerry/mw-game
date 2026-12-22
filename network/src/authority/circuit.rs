//! 信号电路的权威接线：记下变化过的电路部件，每刻重算一次并写回地形。规则在 `mw-circuit`。
//!
//! 写回与设备外观走同一条路（先写交接日志）。待算格子与按着的按钮、压力板不存档，
//! 状态本身都在方块名里。

use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use mw_circuit::Holds;
use mw_world::BlockPos;
use mw_worldgen::dimension::DimensionId;
use std::collections::BTreeMap;

#[derive(Default)]
struct Pending {
    seeds: Vec<BlockPos>,
    holds: Holds,
}

/// 各维度待重算的格子与正按着的部件。
#[derive(Default)]
pub(super) struct CircuitHost(BTreeMap<DimensionId, Pending>);

fn name_in<'a>(terrain: &TerrainSnapshot, names: &'a [String], at: BlockPos) -> Option<&'a str> {
    let id = terrain.chunks.get(&at.chunk())?.get(at.local());
    names.get(id.0 as usize).map(String::as_str)
}

impl AuthorityState {
    /// 地形命令提交**之前**调用：按其中的 `place` 行记下会改到电路部件的格子。
    pub(super) fn note_circuit(&mut self, payload: &[u8]) {
        let Some((_, terrain)) = self.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
            return;
        };
        let mut seeds = Vec::new();
        for line in String::from_utf8_lossy(payload).lines() {
            let mut words = line.split_ascii_whitespace().skip(1);
            let mut coord = || words.next()?.parse::<i32>().ok();
            let (Some(x), Some(y), Some(z)) = (coord(), coord(), coord()) else {
                continue;
            };
            let at = BlockPos::new(x, y, z);
            let old = name_in(terrain, &self.block_names, at).unwrap_or("");
            if words
                .next()
                .is_some_and(|new| mw_circuit::relevant(old, new))
            {
                seeds.push(at);
            }
        }
        if !seeds.is_empty() {
            let pending = self.circuit.0.entry(self.cur_dim.clone()).or_default();
            pending.seeds.extend(seeds);
        }
    }

    /// `at` 处的按钮刚被按下。
    pub(super) fn press_button(&mut self, at: BlockPos) {
        let now = self.world.now_ms();
        let pending = self.circuit.0.entry(self.cur_dim.clone()).or_default();
        pending.holds.press(at, now);
    }

    /// 当前维度推进一步：按钮与压力板回弹，再重算变化过的电路。
    pub(super) fn step_circuit(&mut self) -> anyhow::Result<()> {
        let feet: Vec<BlockPos> = self
            .online_positions()
            .iter()
            .map(|(_, f)| {
                let [x, y, z] = f.map(|v| v.floor() as i32);
                BlockPos::new(x, y, z)
            })
            .collect();
        let now = self.world.now_ms();
        let Some((_, terrain)) = self.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
            return Ok(());
        };
        let pending = self.circuit.0.entry(self.cur_dim.clone()).or_default();
        let names = &self.block_names;
        let read = |p: BlockPos| name_in(terrain, names, p).map(str::to_owned);
        let mut writes: BTreeMap<BlockPos, &str> = BTreeMap::new();
        let mut seeds = std::mem::take(&mut pending.seeds);
        for (at, name) in pending.holds.step(&read, &feet, now) {
            seeds.push(at);
            writes.insert(at, name);
        }
        if !seeds.is_empty() {
            let after = |p: BlockPos| writes.get(&p).map(|n| (*n).to_owned()).or_else(|| read(p));
            let settled = mw_circuit::settle(&after, &seeds);
            writes.extend(settled);
        }
        let edits: Vec<_> = writes
            .into_iter()
            .filter_map(|(p, n)| Some((p, self.block_table.id(n)?)))
            .collect();
        if !edits.is_empty() {
            self.land_block_edits(edits);
        }
        Ok(())
    }
}
