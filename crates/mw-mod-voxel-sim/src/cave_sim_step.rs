//! 洞穴动态机制的确定性推进：垂滴叶倾斜复位、脆冰碎落、冰锥融落/生长、尖刺坠落与晶簇催熟。

use crate::cave_sim::{
    block_name, is_spike_name, CaveHazard, CaveSimOut, CaveSimState, DripleafTilt,
    BRITTLE_CRACK_STEP_MS, BRITTLE_ICE_BLOCK, BRITTLE_MAX_STAGE, BUDDING_CRYSTAL_BLOCK,
    CRYSTAL_BUD_BLOCKS, CRYSTAL_GROW_STEP_MS, DRIPLEAF_BLOCK, DRIPLEAF_FULL_MS, DRIPLEAF_RESET_MS,
    ICICLE_BLOCK, ICICLE_GROW_STEP_MS, ICICLE_LIGHT_MELT, ICICLE_MAX_LEN, SPIKE_MAX_SCAN,
};
use crate::cells::{PhysicsRead, Pos};
use mw_world::{BlockId, BlockRegistry, AIR};
use std::collections::BTreeMap;

fn scan_chain_down(view: &dyn PhysicsRead, top: Pos, target: BlockId, cap: usize) -> Vec<Pos> {
    let mut cells = Vec::new();
    for step in 0..cap {
        let Some(y) = top[1].checked_sub(step as i64) else {
            break;
        };
        let p = [top[0], y, top[2]];
        if view.block(p) == Some(target) {
            cells.push(p);
        } else {
            break;
        }
    }
    cells
}

fn scan_floor_below(view: &dyn PhysicsRead, bottom: Pos) -> (Pos, u32) {
    let reg = view.registry();
    for d in 1..=64_i64 {
        let Some(y) = bottom[1].checked_sub(d) else {
            return (bottom, (d - 1) as u32);
        };
        let p = [bottom[0], y, bottom[2]];
        match view.block(p) {
            Some(b) if b != AIR && reg.def(b).is_some_and(|def| def.solid) => {
                return (p, (d - 1) as u32);
            }
            None => return (p, (d - 1) as u32),
            _ => {}
        }
    }
    ([bottom[0], bottom[1].saturating_sub(64), bottom[2]], 64)
}

impl CaveSimState {
    /// 推进洞穴动态规则至 `now_ms`，返回拟议写入与事件（不直接修改只读视图）。
    pub fn advance(
        &mut self,
        view: &dyn PhysicsRead,
        now_ms: u64,
        light_at: impl Fn(Pos) -> u8,
        in_cinder_rift: impl Fn(Pos) -> bool,
    ) -> CaveSimOut {
        let reg = view.registry();
        let mut out = CaveSimOut::default();
        let mut sets = BTreeMap::new();
        self.step_dripleafs(view, now_ms, &mut out);
        self.step_brittle(view, now_ms, &mut sets, &mut out);
        self.step_icicles(view, now_ms, &light_at, &in_cinder_rift, &mut sets);
        self.step_collapses(view, reg, &mut sets, &mut out);
        self.step_budding(view, now_ms, &mut sets, &mut out);
        out.sets = sets.into_iter().collect();
        out
    }

    fn step_dripleafs(&mut self, view: &dyn PhysicsRead, now_ms: u64, out: &mut CaveSimOut) {
        let reg = view.registry();
        let mut remove = Vec::new();
        for (&pos, e) in &mut self.dripleafs {
            if view.block(pos).and_then(|b| block_name(reg, b)) != Some(DRIPLEAF_BLOCK) {
                remove.push(pos);
                continue;
            }
            if now_ms < e.due_ms {
                continue;
            }
            if e.resetting {
                out.dripleaf_updates.push((pos, DripleafTilt::Stable));
                remove.push(pos);
            } else if e.tilt == DripleafTilt::Stable {
                e.tilt = DripleafTilt::Partial;
                e.due_ms = now_ms.saturating_add(DRIPLEAF_FULL_MS);
                out.dripleaf_updates.push((pos, e.tilt));
            } else if e.tilt == DripleafTilt::Partial {
                e.tilt = DripleafTilt::Full;
                e.resetting = true;
                e.due_ms = now_ms.saturating_add(DRIPLEAF_RESET_MS);
                out.dripleaf_updates.push((pos, e.tilt));
            } else {
                e.resetting = true;
                e.due_ms = now_ms.saturating_add(DRIPLEAF_RESET_MS);
            }
        }
        for p in remove {
            self.dripleafs.remove(&p);
        }
    }

    fn step_brittle(
        &mut self,
        view: &dyn PhysicsRead,
        now_ms: u64,
        sets: &mut BTreeMap<Pos, BlockId>,
        out: &mut CaveSimOut,
    ) {
        let reg = view.registry();
        let mut remove = Vec::new();
        for (&pos, e) in &mut self.brittle_ice {
            if view.block(pos).and_then(|b| block_name(reg, b)) != Some(BRITTLE_ICE_BLOCK) {
                remove.push(pos);
                continue;
            }
            if now_ms < e.due_ms {
                continue;
            }
            if e.stage < BRITTLE_MAX_STAGE {
                e.stage += 1;
                e.due_ms = now_ms.saturating_add(BRITTLE_CRACK_STEP_MS);
                out.brittle_updates.push((pos, e.stage));
            } else {
                sets.insert(pos, AIR);
                out.brittle_updates.push((pos, 0));
                out.hazards.push(CaveHazard::BrittleIceBroke { pos });
                remove.push(pos);
            }
        }
        for p in remove {
            self.brittle_ice.remove(&p);
        }
    }

    fn step_icicles(
        &mut self,
        view: &dyn PhysicsRead,
        now_ms: u64,
        light_at: &impl Fn(Pos) -> u8,
        in_cinder_rift: &impl Fn(Pos) -> bool,
        sets: &mut BTreeMap<Pos, BlockId>,
    ) {
        let reg = view.registry();
        let mut remove = Vec::new();
        for (&top, due) in &mut self.icicles {
            let Some(id) = view
                .block(top)
                .filter(|&b| block_name(reg, b) == Some(ICICLE_BLOCK))
            else {
                remove.push(top);
                continue;
            };
            let chain = scan_chain_down(view, top, id, ICICLE_MAX_LEN);
            let melt = chain
                .iter()
                .any(|&c| light_at(c) >= ICICLE_LIGHT_MELT || in_cinder_rift(c));
            if melt {
                self.pending_collapse.insert(top);
                remove.push(top);
                continue;
            }
            if now_ms >= *due {
                if chain.len() < ICICLE_MAX_LEN {
                    if let Some(y) = top[1].checked_sub(chain.len() as i64) {
                        let next = [top[0], y, top[2]];
                        if view.block(next) == Some(AIR) {
                            sets.insert(next, id);
                        }
                    }
                }
                *due = now_ms.saturating_add(ICICLE_GROW_STEP_MS);
            }
        }
        for p in remove {
            self.icicles.remove(&p);
        }
    }

    fn step_collapses(
        &mut self,
        view: &dyn PhysicsRead,
        reg: &dyn BlockRegistry,
        sets: &mut BTreeMap<Pos, BlockId>,
        out: &mut CaveSimOut,
    ) {
        let pending = std::mem::take(&mut self.pending_collapse);
        for top in pending {
            let Some(id) = view.block(top) else {
                continue;
            };
            let Some(name) = block_name(reg, id).filter(|n| is_spike_name(n)) else {
                continue;
            };
            let cap = if name == ICICLE_BLOCK {
                ICICLE_MAX_LEN
            } else {
                SPIKE_MAX_SCAN
            };
            let cells = scan_chain_down(view, top, id, cap);
            if cells.is_empty() {
                continue;
            }
            let bottom = *cells.last().unwrap_or(&top);
            let (floor_pos, fall_dist) = scan_floor_below(view, bottom);
            for &c in &cells {
                sets.insert(c, AIR);
                self.icicles.remove(&c);
            }
            out.hazards.push(CaveHazard::FallingSpike {
                block: id,
                cells,
                top_pos: top,
                floor_pos,
                fall_dist,
            });
        }
    }

    fn step_budding(
        &mut self,
        view: &dyn PhysicsRead,
        now_ms: u64,
        sets: &mut BTreeMap<Pos, BlockId>,
        out: &mut CaveSimOut,
    ) {
        let reg = view.registry();
        let mut remove = Vec::new();
        let dirs = [
            [0, 1, 0],
            [0, -1, 0],
            [1, 0, 0],
            [-1, 0, 0],
            [0, 0, 1],
            [0, 0, -1],
        ];
        for (&pos, due) in &mut self.budding {
            if view.block(pos).and_then(|b| block_name(reg, b)) != Some(BUDDING_CRYSTAL_BLOCK) {
                remove.push(pos);
                continue;
            }
            if now_ms < *due {
                continue;
            }
            *due = now_ms.saturating_add(CRYSTAL_GROW_STEP_MS);
            for d in dirs {
                let adj = [pos[0] + d[0], pos[1] + d[1], pos[2] + d[2]];
                match view.block(adj) {
                    Some(AIR) => {
                        if let Some(id) = reg.lookup(CRYSTAL_BUD_BLOCKS[0]) {
                            sets.insert(adj, id);
                            out.hazards
                                .push(CaveHazard::CrystalChime { pos: adj, stage: 1 });
                            break;
                        }
                    }
                    Some(bid) => {
                        let name = block_name(reg, bid);
                        if let Some(idx) = CRYSTAL_BUD_BLOCKS.iter().position(|&b| Some(b) == name)
                        {
                            if idx < 3 {
                                if let Some(next_id) = reg.lookup(CRYSTAL_BUD_BLOCKS[idx + 1]) {
                                    sets.insert(adj, next_id);
                                    out.hazards.push(CaveHazard::CrystalChime {
                                        pos: adj,
                                        stage: (idx + 2) as u8,
                                    });
                                    break;
                                }
                            }
                        }
                    }
                    None => {}
                }
            }
        }
        for p in remove {
            self.budding.remove(&p);
        }
    }
}
