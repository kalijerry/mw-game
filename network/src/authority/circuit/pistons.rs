//! 活塞权威执行与存档状态：将 `mw-circuit` 的上升/下降沿接到 `mw-signal::plan_sticky_piston_push`，
//! 并通过 `land_bulk_with` 在同一交接日志事务内原子提交地形与容器（含锁/弃置/战利品）搬移。

mod rules;
mod store;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_containers;

use self::rules::{
    block_at, is_extended_at, is_movable_block, is_movable_id_only, name_of, piston_head_name,
    player_displacement, query_id, sticky_kind_of,
};
pub(in crate::authority) use self::store::{PistonHost, PistonMotion};
use crate::authority::block_table::reference;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::Result;
use mw_circuit::{
    offset_cell_checked, piston_face_from_block_name, plan_sticky_piston_push, Cell, Change,
    PistonAction,
};
use mw_mod_containers::ContainersStage;
use mw_sandbox::signal_names::{is_piston_body, is_sticky_piston_body};
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, AIR};
use std::collections::{BTreeMap, BTreeSet};

struct PlannedStroke {
    origin: Cell,
    face: usize,
    extending: bool,
    head: Cell,
    moves: Vec<(Cell, Cell, u32)>,
}

fn block_id_by_name(names: &[String], target: &str) -> Option<BlockId> {
    names
        .iter()
        .position(|n| n == target)
        .map(|i| BlockId(i as u32))
}

fn loaded_all(chunks: &BTreeMap<ChunkPos, Chunk>, cells: impl IntoIterator<Item = Cell>) -> bool {
    cells
        .into_iter()
        .all(|[x, y, z]| chunks.contains_key(&BlockPos::new(x, y, z).chunk()))
}

impl AuthorityState {
    /// 处理本刻信号变化中的活塞动作，合并为单次原子地形+容器事务提交。
    pub(in crate::authority) fn step_pistons(&mut self, signals: &[Change]) -> Result<()> {
        if signals.is_empty() {
            return Ok(());
        }
        let Some((_, terrain)) = self.dim.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
            return Ok(());
        };
        let chunks = terrain.chunks.clone();
        let names = self.catalog.block_names.clone();
        let reg = reference()?;

        let mut extended = self.dim.circuit.pistons.extended.clone();
        let mut overlay: BTreeMap<Cell, BlockId> = BTreeMap::new();
        let mut container_moves: Vec<(Cell, Cell)> = Vec::new();
        let mut strokes: Vec<PlannedStroke> = Vec::new();

        for change in signals {
            let origin = change.cell;
            let Some(origin_id) = block_at(&chunks, &overlay, origin) else {
                continue;
            };
            let origin_name = name_of(&names, origin_id).to_owned();
            if !is_piston_body(&origin_name) {
                continue;
            }
            let Some(face) = piston_face_from_block_name(&origin_name) else {
                continue;
            };
            let Some(head) = offset_cell_checked(origin, face) else {
                continue;
            };
            if !loaded_all(&chunks, [origin, head]) {
                continue;
            }
            let sticky = is_sticky_piston_body(&origin_name);
            let powered = change.new > 0;
            let now_ext = is_extended_at(origin, face, &chunks, &overlay, &names, &extended);
            let Some(head_block_name) = piston_head_name(face) else {
                continue;
            };
            let Some(head_id) = block_id_by_name(&names, &head_block_name) else {
                continue;
            };

            let head_ignore = (!powered && now_ext).then_some(head);
            let plan_res = plan_sticky_piston_push(
                origin,
                face,
                sticky,
                powered,
                now_ext,
                |c| {
                    if Some(c) == head_ignore {
                        None
                    } else {
                        query_id(&chunks, &overlay, &names, reg, c)
                    }
                },
                |id| is_movable_id_only(id, &names, reg),
                |id| sticky_kind_of(name_of(&names, BlockId(id))),
            );
            let Ok(Some(plan)) = plan_res else {
                continue;
            };
            // 二次校验：被推动的活塞若正处于伸出状态则不可推动，整次动作放弃。
            let blocked_ext = plan.moves.iter().any(|m| {
                !is_movable_block(
                    m.from, m.block_id, &chunks, &overlay, &names, reg, &extended,
                )
            });
            if blocked_ext {
                continue;
            }
            let touched = plan
                .moves
                .iter()
                .flat_map(|m| [m.from, m.to])
                .chain([origin, head]);
            if !loaded_all(&chunks, touched) {
                continue;
            }

            let extending = plan.action == PistonAction::Extend;
            let raw_moves: Vec<(Cell, Cell, u32)> = plan
                .moves
                .iter()
                .map(|m| (m.from, m.to, m.block_id))
                .collect();

            let mut moved_from = BTreeSet::new();
            let mut moved_to: BTreeMap<Cell, BlockId> = BTreeMap::new();
            for &(from, to, id) in &raw_moves {
                moved_from.insert(from);
                moved_to.insert(to, BlockId(id));
            }
            if extending {
                moved_to.insert(head, head_id);
                extended.insert(origin);
            } else {
                moved_to.entry(head).or_insert(AIR);
                extended.remove(&origin);
            }
            for from in moved_from {
                moved_to.entry(from).or_insert(AIR);
            }
            for (cell, id) in moved_to {
                overlay.insert(cell, id);
            }
            for &(from, to, _) in &raw_moves {
                let has_state = self.dim.chests.containers.get(from).is_some()
                    || self.dim.chests.containers.locks.get(from).is_some()
                    || self.dim.chests.containers.disposals.get(from).is_some();
                if has_state {
                    container_moves.push((from, to));
                }
            }
            strokes.push(PlannedStroke {
                origin,
                face,
                extending,
                head,
                moves: raw_moves,
            });
        }

        if overlay.is_empty() {
            return Ok(());
        }
        let sets: Vec<(Cell, BlockId)> = overlay.into_iter().collect();
        let edits = group(&sets);
        let mut boxes = ContainersStage::default();
        if !container_moves.is_empty() {
            boxes.relocate(container_moves.clone());
        }
        if !self.land_bulk_with(&edits, boxes)? {
            return Ok(());
        }

        self.shift_loot_chests(&container_moves);
        let now_ms = self.dim.world.now_ms();
        self.dim.circuit.pistons.extended = extended;
        for s in &strokes {
            self.dim.circuit.pistons.record(PistonMotion {
                at_ms: now_ms,
                origin: s.origin,
                face: s.face,
                extending: s.extending,
                moved: s.moves.len(),
            });
        }
        self.displace_players_by_pistons(&strokes, &names);
        Ok(())
    }

    fn shift_loot_chests(&mut self, moves: &[(Cell, Cell)]) {
        if moves.is_empty() || self.dim.chests.loot_chests.is_empty() {
            return;
        }
        let lifted: Vec<_> = moves
            .iter()
            .filter_map(|&(from, to)| Some((to, self.dim.chests.loot_chests.remove(&from)?)))
            .collect();
        self.dim.chests.loot_chests.extend(lifted);
    }

    fn displace_players_by_pistons(&mut self, strokes: &[PlannedStroke], names: &[String]) {
        let cur_dim = self.route.cur_dim.clone();
        let players: Vec<_> = self
            .online_feet()
            .into_iter()
            .filter(|(id, _)| self.route.dims.current(*id).dim == cur_dim)
            .collect();
        for (id, mut feet) in players {
            let mut moved = false;
            let mut launch = false;
            for s in strokes {
                if let Some((delta, slime)) =
                    player_displacement(feet, s.face, s.extending, s.head, &s.moves, names)
                {
                    feet = [feet[0] + delta[0], feet[1] + delta[1], feet[2] + delta[2]];
                    moved = true;
                    launch |= slime;
                }
            }
            if moved && self.place_player(id, feet) && launch {
                self.presence.add_rel_vel(id, [0.0, 10.0, 0.0]);
            }
        }
    }
}
