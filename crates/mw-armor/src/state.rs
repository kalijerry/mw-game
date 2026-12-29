//! 载具各向异性装甲运行期稀疏损伤侧车 [`ArmorState`]。
//!
//! 蓝图与模板永远不存储本结构；未受损载具保持零条目与休眠态，每步仅检查活跃位。
//! 所有集合均使用 `BTreeMap` / `BTreeSet` / 规范序 `Vec`，杜绝哈希遍历不确定性。
use crate::types::{AnchorId, LocalCell, SeamId, StripId};
use std::collections::{BTreeMap, BTreeSet};

/// 单格稀疏运行期塑性变形记录。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellDamage {
    /// 量化后的残余塑性凹陷值 `dent_q`（带符号，反映凹入/凸出方向）。
    pub dent_q: i16,
    /// 量化后的等效累计塑性应变 `strain_q`。
    pub strain_q: u16,
    /// 局部偏移单位法线 `n'`；全零表示沿用板材基向法线。
    pub normal_offset: [f32; 3],
}

impl Default for CellDamage {
    fn default() -> Self {
        Self {
            dent_q: 0,
            strain_q: 0,
            normal_offset: [0.0, 0.0, 0.0],
        }
    }
}

impl CellDamage {
    /// 判断该格记录是否等价于完好无损状态。
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.dent_q == 0 && self.strain_q == 0 && self.normal_offset == [0.0, 0.0, 0.0]
    }
}

/// 载具运行期稀疏装甲损伤侧车。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArmorState {
    pub(crate) active: bool,
    pub(crate) rev: u64,
    pub(crate) cells: BTreeMap<LocalCell, CellDamage>,
    pub(crate) seam_damage_q: BTreeMap<SeamId, u16>,
    pub(crate) seam_efficiency_override: BTreeMap<SeamId, f32>,
    pub(crate) severed_seams: BTreeSet<SeamId>,
    pub(crate) buckled_strips: BTreeSet<StripId>,
    pub(crate) pending_unzip: Vec<SeamId>,
    pub(crate) patch_anchors: BTreeMap<SeamId, AnchorId>,
    pub(crate) dirty_cells: BTreeSet<LocalCell>,
    pub(crate) dirty_seams: BTreeSet<SeamId>,
}

impl ArmorState {
    /// 创建完好且处于休眠态的空白损伤侧车。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 返回当前载具装甲求解是否处于活跃态（未受击时为 `false`，用于零开销跳过）。
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// 设置活跃状态位。
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// 返回当前单调权威修订号。
    #[must_use]
    pub const fn rev(&self) -> u64 {
        self.rev
    }

    /// 递增修订号并返回新值。
    pub fn advance_rev(&mut self) -> u64 {
        self.rev = self.rev.saturating_add(1);
        self.rev
    }

    /// 覆盖设置修订号（用于解码快照或全量同步）。
    pub fn set_rev(&mut self, rev: u64) {
        self.rev = rev;
    }

    /// 判断侧车是否完全无损伤、无断缝且无待撕裂队列。
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.cells.is_empty()
            && self.seam_damage_q.is_empty()
            && self.seam_efficiency_override.is_empty()
            && self.severed_seams.is_empty()
            && self.buckled_strips.is_empty()
            && self.pending_unzip.is_empty()
            && self.patch_anchors.is_empty()
    }

    /// 查询单格稀疏损伤记录。
    #[must_use]
    pub fn cell_damage(&self, cell: LocalCell) -> Option<&CellDamage> {
        self.cells.get(&cell)
    }

    /// 查询全部有损伤的格（按局部坐标字典序）。
    #[must_use]
    pub const fn cells(&self) -> &BTreeMap<LocalCell, CellDamage> {
        &self.cells
    }

    /// 返回受损格数量。
    #[must_use]
    pub fn damaged_cell_count(&self) -> usize {
        self.cells.len()
    }

    /// 查询单格量化塑性凹陷值（未受损返回 `0`）。
    #[must_use]
    pub fn dent_q(&self, cell: LocalCell) -> i16 {
        self.cells.get(&cell).map_or(0, |d| d.dent_q)
    }

    /// 查询单格量化塑性应变（未受损返回 `0`）。
    #[must_use]
    pub fn strain_q(&self, cell: LocalCell) -> u16 {
        self.cells.get(&cell).map_or(0, |d| d.strain_q)
    }

    /// 查询单格偏移法线；若未记录则返回 `None`。
    #[must_use]
    pub fn normal_offset(&self, cell: LocalCell) -> Option<[f32; 3]> {
        let normal = self.cells.get(&cell)?.normal_offset;
        if normal == [0.0, 0.0, 0.0] {
            None
        } else {
            Some(normal)
        }
    }

    /// 换一套格子坐标的副本，给按别的朝向读损伤的一方用（画面）。接缝编号不变。
    #[must_use]
    pub fn map_cells(&self, f: impl Fn(LocalCell, &CellDamage) -> (LocalCell, CellDamage)) -> Self {
        let mut next = self.clone();
        next.cells = self.cells.iter().map(|(&c, d)| f(c, d)).collect();
        next
    }

    /// 写入单格稀疏损伤；若全零则自动回收条目并标记为脏。
    pub fn set_cell_damage(&mut self, cell: LocalCell, damage: CellDamage) {
        if damage.is_zero() {
            self.cells.remove(&cell);
        } else {
            self.cells.insert(cell, damage);
            self.active = true;
        }
        self.dirty_cells.insert(cell);
    }
}
