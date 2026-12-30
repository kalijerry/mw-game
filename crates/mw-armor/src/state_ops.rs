//! [`ArmorState`] 的接缝损伤、屈曲标记、撕裂队列与战地补丁管理方法。
use crate::state::ArmorState;
use crate::types::{AnchorId, LocalCell, SeamId, StripId};
use std::collections::{BTreeMap, BTreeSet};

impl ArmorState {
    /// 查询接缝量化损伤值（未受损返回 `0`）。
    #[must_use]
    pub fn seam_damage_q(&self, seam: SeamId) -> u16 {
        self.seam_damage_q.get(&seam).copied().unwrap_or(0)
    }

    /// 返回全部接缝损伤表（按 [`SeamId`] 升序）。
    #[must_use]
    pub const fn seam_damages(&self) -> &BTreeMap<SeamId, u16> {
        &self.seam_damage_q
    }

    /// 返回受损接缝数量。
    #[must_use]
    pub fn damaged_seam_count(&self) -> usize {
        self.seam_damage_q.len()
    }

    /// 写入接缝量化损伤；若为 `0` 则回收条目并标记为脏。
    pub fn set_seam_damage_q(&mut self, seam: SeamId, damage_q: u16) {
        if damage_q == 0 {
            self.seam_damage_q.remove(&seam);
        } else {
            self.seam_damage_q.insert(seam, damage_q);
            self.active = true;
        }
        self.dirty_seams.insert(seam);
    }

    /// 查询战地焊接覆盖的接缝效率（若有）。
    #[must_use]
    pub fn seam_efficiency_override(&self, seam: SeamId) -> Option<f32> {
        self.seam_efficiency_override.get(&seam).copied()
    }

    /// 返回全部战地焊接效率覆盖项（按 [`SeamId`] 升序）。
    #[must_use]
    pub const fn seam_efficiency_overrides(&self) -> &BTreeMap<SeamId, f32> {
        &self.seam_efficiency_override
    }

    /// 设置或清除战地焊接覆盖的接缝效率。
    pub fn set_seam_efficiency_override(&mut self, seam: SeamId, efficiency: Option<f32>) {
        match efficiency {
            Some(eta) => {
                self.seam_efficiency_override.insert(seam, eta);
            }
            None => {
                self.seam_efficiency_override.remove(&seam);
            }
        }
        self.dirty_seams.insert(seam);
    }

    /// 判断接缝是否已断开。
    #[must_use]
    pub fn is_seam_severed(&self, seam: SeamId) -> bool {
        self.severed_seams.contains(&seam)
    }

    /// 返回全部已断开接缝集合（升序）。
    #[must_use]
    pub const fn severed_seams(&self) -> &BTreeSet<SeamId> {
        &self.severed_seams
    }

    /// 返回已断开接缝数量。
    #[must_use]
    pub fn severed_seam_count(&self) -> usize {
        self.severed_seams.len()
    }

    /// 标记接缝已断开并登记脏标记。
    pub fn mark_seam_severed(&mut self, seam: SeamId) {
        if self.severed_seams.insert(seam) {
            self.active = true;
            self.dirty_seams.insert(seam);
        }
    }

    /// 恢复接缝连接状态（仅用于快照同步或维修重建）。
    pub fn clear_seam_severed(&mut self, seam: SeamId) {
        if self.severed_seams.remove(&seam) {
            self.dirty_seams.insert(seam);
        }
    }

    /// 判断条带是否已被标记为屈曲失稳。
    #[must_use]
    pub fn is_strip_buckled(&self, strip: StripId) -> bool {
        self.buckled_strips.contains(&strip)
    }

    /// 返回全部已屈曲条带集合。
    #[must_use]
    pub const fn buckled_strips(&self) -> &BTreeSet<StripId> {
        &self.buckled_strips
    }

    /// 标记条带屈曲状态。
    pub fn set_strip_buckled(&mut self, strip: StripId, buckled: bool) {
        if buckled {
            self.buckled_strips.insert(strip);
            self.active = true;
        } else {
            self.buckled_strips.remove(&strip);
        }
    }

    /// 查看确定性待撕裂队列。
    #[must_use]
    pub fn pending_unzip(&self) -> &[SeamId] {
        &self.pending_unzip
    }

    /// 按确定性去重顺序向待撕裂队列压入接缝。
    pub fn enqueue_unzip(&mut self, seam: SeamId) {
        if !self.severed_seams.contains(&seam) && !self.pending_unzip.contains(&seam) {
            self.pending_unzip.push(seam);
            self.active = true;
        }
    }

    /// 从待撕裂队列头部取出至多 `limit` 条接缝。
    pub fn pop_unzip_batch(&mut self, limit: usize) -> Vec<SeamId> {
        let count = limit.min(self.pending_unzip.len());
        self.pending_unzip.drain(..count).collect()
    }

    /// 查询接缝上安装的战地补丁止裂锚点。
    #[must_use]
    pub fn patch_anchor_for(&self, seam: SeamId) -> Option<AnchorId> {
        self.patch_anchors.get(&seam).copied()
    }

    /// 返回全部战地补丁止裂锚点表。
    #[must_use]
    pub const fn patch_anchors(&self) -> &BTreeMap<SeamId, AnchorId> {
        &self.patch_anchors
    }

    /// 在指定接缝登记战地补丁止裂锚点。
    pub fn insert_patch_anchor(&mut self, seam: SeamId, anchor: AnchorId) {
        self.patch_anchors.insert(seam, anchor);
        self.dirty_seams.insert(seam);
    }

    /// 返回当前脏格集合（按字典序）。
    #[must_use]
    pub const fn dirty_cells(&self) -> &BTreeSet<LocalCell> {
        &self.dirty_cells
    }

    /// 返回当前脏接缝集合（升序）。
    #[must_use]
    pub const fn dirty_seams(&self) -> &BTreeSet<SeamId> {
        &self.dirty_seams
    }

    /// 清空本轮增量同步已消费的脏标记集合。
    pub fn clear_dirty(&mut self) {
        self.dirty_cells.clear();
        self.dirty_seams.clear();
    }
}
