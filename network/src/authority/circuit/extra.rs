//! 扩展信号电路的权威接线：比较器读取容器/状态方块、石/轻/重压力板与绊线更新、
//! 铁活板门/栅栏门/铜钟信号联动，以及脚步/方块变动触发的振动无线感应。
//!
//! 与 `hopper.rs` / `crafter.rs` 完全解耦：仅通过公开只读容器查询读取槽位占满度。

use crate::authority::bell;
use crate::authority::block_table::reference;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::Result;
use mw_circuit::{container_level, crafter_level, Cell, Change, VibrationKind};
use mw_coord::Coord;
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, LocalPos, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

/// 每刻最多转发的脚步振动事件数，避免拥挤场景拖慢 50ms 预算。
const MAX_STEP_VIBRATIONS: usize = 16;

/// 判断方块名是否为布块或地毯（隔音层）。
pub(in crate::authority) fn is_wool_block(name: &str) -> bool {
    name.starts_with("base:cloth_") || name.starts_with("base:carpet_")
}

fn name_at(chunks: &BTreeMap<ChunkPos, Chunk>, names: &[String], cell: Cell) -> Option<String> {
    let pos = BlockPos::new(cell[0], cell[1], cell[2]);
    let chunk = chunks.get(&pos.chunk())?;
    let local = LocalPos::new(
        cell[0].rem_euclid(Coord::from(CHUNK_SIZE)) as u8,
        cell[1].rem_euclid(Coord::from(CHUNK_SIZE)) as u8,
        cell[2].rem_euclid(Coord::from(CHUNK_SIZE)) as u8,
    );
    let id = chunk.get(local);
    names.get(id.0 as usize).cloned()
}

fn block_id_of(names: &[String], target: &str) -> Option<BlockId> {
    names
        .iter()
        .position(|n| n == target)
        .map(|i| BlockId(i as u32))
}

impl AuthorityState {
    /// 推进比较器背面模拟读数、石/测重压力板、绊线与玩家脚步振动。
    pub(in crate::authority) fn step_extra_circuit_inputs(
        &mut self,
        feet: &[Cell],
        prev_feet: &mut BTreeSet<Cell>,
    ) -> Result<()> {
        let Some((_, terrain)) = self.dim.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
            return Ok(());
        };
        // 只借用：这里每拍都跑，整份复制驻留地形和方块表会占掉模拟线程大半时间。
        let chunks = &terrain.chunks;
        let names = &self.catalog.block_names;
        let reg = reference()?;

        let is_solid_opaque = |cell: Cell| {
            let Some(name) = name_at(chunks, names, cell) else {
                return false;
            };
            reg.lookup(&name)
                .is_some_and(|id| reg.is_solid(id) && reg.is_opaque(id))
        };

        let items = self.dim.chests.items();
        let read_analog = |cell: Cell| -> Option<u8> {
            let name = name_at(chunks, names, cell)?;
            // 唱片机读唱片信号，不按容器装填量算。
            if name == "base:jukebox" {
                let record = self.dim.chests.jukebox.records.get(&cell);
                return Some(record.and_then(|r| r.signal()).unwrap_or(0));
            }
            if let Some(chest) = self.dim.chests.containers.get(cell) {
                if name == "base:crafter" {
                    let filled = chest.slots().iter().flatten().count();
                    return Some(crafter_level(filled, 0));
                }
                let pairs: Vec<(u32, u32)> = chest
                    .slots()
                    .iter()
                    .flatten()
                    .map(|s| (s.count, items.get(s.item).max_stack.max(1)))
                    .collect();
                return Some(container_level(&pairs, chest.slots().len()));
            }
            if name.starts_with("base:copper_bulb") {
                return Some(if name.ends_with("_on") { 15 } else { 0 });
            }
            match name.as_str() {
                "base:signal_block" => Some(15),
                _ => None,
            }
        };

        let cur_feet: BTreeSet<Cell> = feet.iter().copied().collect();
        let stepped: Vec<Cell> = cur_feet.difference(prev_feet).copied().collect();
        *prev_feet = cur_feet.clone();

        let is_wool = |cell: Cell| name_at(chunks, names, cell).is_some_and(|n| is_wool_block(&n));
        let site = self.dim.circuit.site_mut();
        site.update_comparators(is_solid_opaque, read_analog);
        site.update_extra_plates(feet, &[]);
        site.update_tripwires(&cur_feet);
        for cell in stepped.into_iter().take(MAX_STEP_VIBRATIONS) {
            site.emit_vibration(cell, VibrationKind::Step.frequency(), is_wool);
        }
        Ok(())
    }

    /// 处理铁活板门、栅栏门与铜钟/门铃的信号联动，并向振动传感器广播动作频率。
    pub(in crate::authority) fn handle_extra_signals(&mut self, signals: &[Change]) -> Result<()> {
        if signals.is_empty() {
            return Ok(());
        }
        let Some((_, terrain)) = self.dim.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
            return Ok(());
        };
        // 响铃要独占借用整个状态，先把收到信号的格子叫什么抄出来，不复制整份地形。
        let names = self.catalog.block_names.clone();
        let named: Vec<(Change, String)> = signals
            .iter()
            .filter_map(|c| Some((*c, name_at(&terrain.chunks, &names, c.cell)?)))
            .collect();
        let mut edits: Vec<(BlockPos, BlockId)> = Vec::new();
        let mut closed_trapdoors: Vec<BlockPos> = Vec::new();
        let mut vibrations: Vec<(Cell, u8)> = Vec::new();

        for (change, name) in named {
            let cell = change.cell;
            let pos = BlockPos::new(cell[0], cell[1], cell[2]);
            let want_open = change.new > 0;
            match name.as_str() {
                "base:iron_trapdoor" | "base:iron_trapdoor_open" => {
                    let target = if want_open {
                        "base:iron_trapdoor_open"
                    } else {
                        "base:iron_trapdoor"
                    };
                    if name != target {
                        if let Some(id) = block_id_of(&names, target) {
                            edits.push((pos, id));
                            vibrations.push((cell, VibrationKind::DoorToggle.frequency()));
                            if !want_open {
                                closed_trapdoors.push(pos);
                            }
                        }
                    }
                }
                "base:fence_gate_wood" | "base:fence_gate_wood_open" => {
                    let target = if want_open {
                        "base:fence_gate_wood_open"
                    } else {
                        "base:fence_gate_wood"
                    };
                    if name != target {
                        if let Some(id) = block_id_of(&names, target) {
                            edits.push((pos, id));
                            vibrations.push((cell, VibrationKind::DoorToggle.frequency()));
                        }
                    }
                }
                "base:bronze_bell" | "base:desk_bell" if change.old == 0 && change.new > 0 => {
                    if bell::ring_from_signal(self, cell)? {
                        vibrations.push((cell, VibrationKind::BellOrBlast.frequency()));
                    }
                }
                _ => {}
            }
        }
        if !edits.is_empty() && self.land_block_edits(edits) {
            for pos in closed_trapdoors {
                let _ = self.recall_stasis_pearls_at(pos);
            }
        }
        if !vibrations.is_empty() {
            let Some((_, terrain)) = self.dim.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            else {
                return Ok(());
            };
            let is_wool = |cell: Cell| {
                name_at(&terrain.chunks, &names, cell).is_some_and(|n| is_wool_block(&n))
            };
            let site = self.dim.circuit.site_mut();
            for (cell, freq) in vibrations {
                site.emit_vibration(cell, freq, is_wool);
            }
        }
        Ok(())
    }
}
