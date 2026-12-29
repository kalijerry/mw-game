//! 地下特色洞穴机制模拟状态管理与地形变动监测。
//!
//! 全部状态基于确定性整数游戏毫秒与 64 位 [`Pos`] 存储，不依赖图形、线程或墙钟时间；
//! 仅通过方块稳定名称与 [`PhysicsRead`] 交互，保持零新外部依赖与纯底座可用。

pub use crate::cave_sim_types::{
    BrittleIceEntry, CaveHazard, CaveSimOut, DripFluid, DripleafEntry, DripleafTilt,
    BRITTLE_CRACK_STEP_MS, BRITTLE_ICE_BLOCK, BRITTLE_MAX_STAGE, BUDDING_CRYSTAL_BLOCK,
    CRYSTAL_BUD_BLOCKS, CRYSTAL_GROW_STEP_MS, DRIPLEAF_BLOCK, DRIPLEAF_FULL_MS,
    DRIPLEAF_PARTIAL_MS, DRIPLEAF_RESET_MS, DRIPSTONE_SPIKE_BLOCK, ICICLE_BLOCK,
    ICICLE_GROW_STEP_MS, ICICLE_LIGHT_MELT, ICICLE_MAX_LEN, SPIKE_MAX_SCAN, SULFUR_SPIKE_BLOCK,
};
use crate::cells::{bp, Cells, PhysicsRead, Pos};
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::{BTreeMap, BTreeSet};

/// 随 `base:voxel_sim` 一并持久化的地下洞穴动态状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CaveSimState {
    pub(crate) dripleafs: BTreeMap<Pos, DripleafEntry>,
    pub(crate) brittle_ice: BTreeMap<Pos, BrittleIceEntry>,
    pub(crate) icicles: BTreeMap<Pos, u64>,
    pub(crate) budding: BTreeMap<Pos, u64>,
    pub(crate) pending_collapse: BTreeSet<Pos>,
}

pub(crate) fn block_name(reg: &dyn BlockRegistry, id: BlockId) -> Option<&str> {
    reg.def(id).map(|d| d.name.as_str())
}

pub(crate) fn is_spike_name(name: &str) -> bool {
    matches!(
        name,
        ICICLE_BLOCK | DRIPSTONE_SPIKE_BLOCK | SULFUR_SPIKE_BLOCK
    )
}

fn is_solid_support(reg: &dyn BlockRegistry, id: Option<BlockId>) -> bool {
    id.and_then(|b| reg.def(b)).is_some_and(|d| d.solid)
}

impl CaveSimState {
    /// 状态是否全为空（为空时不写出存档可选段，保持旧版 36 字节兼容）。
    pub fn is_empty(&self) -> bool {
        self.dripleafs.is_empty()
            && self.brittle_ice.is_empty()
            && self.icicles.is_empty()
            && self.budding.is_empty()
            && self.pending_collapse.is_empty()
    }

    /// 统计全部待处理的洞穴机制条目数。
    pub fn pending_count(&self) -> usize {
        self.dripleafs.len()
            + self.brittle_ice.len()
            + self.icicles.len()
            + self.budding.len()
            + self.pending_collapse.len()
    }

    /// 实体踩上垂滴叶时登记或刷新倾斜状态，返回最新倾斜枚举。
    pub fn step_on_dripleaf(&mut self, pos: Pos, now_ms: u64) -> DripleafTilt {
        match self.dripleafs.get_mut(&pos) {
            Some(e) => {
                let was_resetting = e.resetting;
                e.resetting = false;
                if e.tilt == DripleafTilt::Stable {
                    e.due_ms = e.due_ms.min(now_ms.saturating_add(DRIPLEAF_PARTIAL_MS));
                } else if e.tilt == DripleafTilt::Partial && was_resetting {
                    e.due_ms = now_ms.saturating_add(DRIPLEAF_FULL_MS);
                }
                e.tilt
            }
            None => {
                let due_ms = now_ms.saturating_add(DRIPLEAF_PARTIAL_MS);
                self.dripleafs.insert(
                    pos,
                    DripleafEntry {
                        tilt: DripleafTilt::Stable,
                        due_ms,
                        resetting: false,
                    },
                );
                DripleafTilt::Stable
            }
        }
    }

    /// 实体离开垂滴叶后排入自动复位计时。
    pub fn leave_dripleaf(&mut self, pos: Pos, now_ms: u64) {
        if let Some(e) = self.dripleafs.get_mut(&pos) {
            e.resetting = true;
            e.due_ms = now_ms.saturating_add(DRIPLEAF_RESET_MS);
        }
    }

    /// 查询垂滴叶当前倾斜态。
    pub fn dripleaf_tilt(&self, pos: Pos) -> DripleafTilt {
        self.dripleafs
            .get(&pos)
            .map_or(DripleafTilt::Stable, |e| e.tilt)
    }

    /// 实体踩上脆冰时触发开裂；`immune == true`（如寒袭者）免疫且不改变状态。
    pub fn step_on_brittle_ice(&mut self, pos: Pos, now_ms: u64, immune: bool) -> bool {
        if immune {
            return false;
        }
        self.brittle_ice.entry(pos).or_insert(BrittleIceEntry {
            stage: 1,
            due_ms: now_ms.saturating_add(BRITTLE_CRACK_STEP_MS),
        });
        true
    }

    /// 查询脆冰当前开裂阶段（0 表示完整）。
    pub fn brittle_ice_stage(&self, pos: Pos) -> u8 {
        self.brittle_ice.get(&pos).map_or(0, |e| e.stage)
    }

    /// 登记一根待监测光照/暗处生长的冰锥顶端坐标。
    pub fn track_icicle(&mut self, top_pos: Pos, now_ms: u64) {
        self.icicles
            .entry(top_pos)
            .or_insert_with(|| now_ms.saturating_add(ICICLE_GROW_STEP_MS));
    }

    /// 登记一块待催熟 4 阶段发光晶簇的晶簇母岩坐标。
    pub fn track_budding_crystal(&mut self, pos: Pos, now_ms: u64) {
        self.budding
            .entry(pos)
            .or_insert_with(|| now_ms.saturating_add(CRYSTAL_GROW_STEP_MS));
    }

    /// 显式将失支撑或需坍落的悬垂尖刺顶端排入坠落队列。
    pub fn queue_spike_collapse(&mut self, top_pos: Pos) {
        self.pending_collapse.insert(top_pos);
    }

    /// 判定滴水石锥上方隔一格实心顶板是否存在水源或熔岩源。
    pub fn drip_fluid_above(view: &dyn PhysicsRead, pos: Pos) -> Option<DripFluid> {
        let reg = view.registry();
        let y1 = pos[1].checked_add(1)?;
        let y2 = pos[1].checked_add(2)?;
        let ceil = view.block([pos[0], y1, pos[2]])?;
        if !reg.def(ceil).is_some_and(|d| d.solid) {
            return None;
        }
        let above = view.block([pos[0], y2, pos[2]])?;
        match reg.fluid_class(above)? {
            mw_world::FluidClass::Water => Some(DripFluid::Water),
            mw_world::FluidClass::Lava => Some(DripFluid::Lava),
        }
    }

    /// 监听地形变动：若某格变为非实心且正下方是悬垂尖刺/冰锥，排入坍落队列。
    pub(crate) fn observe_changed(&mut self, cells: &Cells, changed: &[BlockPos]) {
        let reg = cells.reg();
        for &p in changed {
            if !is_solid_support(reg, cells.block(p)) {
                self.check_hanging_below(cells, reg, p);
            }
            let arr = [p.x, p.y, p.z];
            let name = cells.block(bp(arr)).and_then(|b| block_name(reg, b));
            if name != Some(DRIPLEAF_BLOCK) {
                self.dripleafs.remove(&arr);
            }
            if name != Some(BRITTLE_ICE_BLOCK) {
                self.brittle_ice.remove(&arr);
            }
        }
    }

    fn check_hanging_below(&mut self, cells: &Cells, reg: &dyn BlockRegistry, p: BlockPos) {
        let below = p.offset([0, -1, 0]);
        let Some(bid) = cells.block(below) else {
            return;
        };
        let Some(name) = block_name(reg, bid).filter(|n| is_spike_name(n)) else {
            return;
        };
        if name == ICICLE_BLOCK {
            self.pending_collapse.insert([below.x, below.y, below.z]);
            return;
        }
        let mut cur = below;
        for _ in 0..SPIKE_MAX_SCAN {
            let next = cur.offset([0, -1, 0]);
            match cells.block(next) {
                Some(nb) if nb == bid => cur = next,
                None => break,
                other => {
                    if !is_solid_support(reg, other) {
                        self.pending_collapse.insert([below.x, below.y, below.z]);
                    }
                    break;
                }
            }
        }
    }
}
