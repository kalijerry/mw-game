//! [`Fleet`] 稀疏装甲侧车访问、物理世界同步与拆分/击碎/销毁生命周期钩子。
use super::{apply_armor_delta, pack_armor_delta, unpack_armor_delta, ArmorRecord};
use crate::fleet::{Fleet, State};
use crate::seen::ArmorDeltaView;
use mw_armor::config::ArmorBudgetConfig;
use mw_armor::state::{ArmorState, CellDamage};
use mw_armor::types::{ArmorError, LocalCell};
use mw_space_store::SpaceKey;
use std::collections::BTreeSet;

impl Fleet {
    /// 只读访问指定载具的稀疏装甲运行期状态（优先读取活跃物理世界）。
    #[must_use]
    pub fn armor_state(&self, key: SpaceKey) -> Option<&ArmorState> {
        if let Some(State::Live(id)) = self.berths.get(&key).map(|b| &b.state) {
            if let Some(live) = self.physics.armor_state(*id) {
                return Some(live);
            }
        }
        self.armor.get(&key).map(ArmorRecord::state)
    }

    /// 获取指定载具的稀疏装甲侧车可变引用（若无则懒创建空白记录）。
    pub fn armor_state_mut(&mut self, key: SpaceKey) -> Option<&mut ArmorState> {
        self.berths.get(&key)?;
        Some(&mut self.armor.entry(key).or_default().state)
    }

    /// 将物理世界中的活跃装甲状态同步到 `Fleet` 稀疏侧车。
    pub(crate) fn sync_live_armor(&mut self) {
        let updates: Vec<(SpaceKey, ArmorState)> = self
            .berths
            .iter()
            .filter_map(|(&key, berth)| match berth.state {
                State::Live(id) => self
                    .physics
                    .armor_state(id)
                    .filter(|s| !s.is_clean() || s.rev() > 0)
                    .map(|s| (key, s.clone())),
                State::Frozen(..) | State::Mirrored(..) => None,
            })
            .collect();
        for (key, live) in updates {
            let rec = self.armor.entry(key).or_default();
            if rec.unknown_raw.is_some() {
                continue;
            }
            if live.cells() != rec.state.cells()
                || live.seam_damages() != rec.state.seam_damages()
                || live.severed_seams() != rec.state.severed_seams()
                || live.patch_anchors() != rec.state.patch_anchors()
                || live.rev() != rec.state.rev()
                || !live.dirty_seams().is_empty()
            {
                rec.state = live;
            }
        }
    }

    /// 抽取单辆载具的脏增量快照并清空其侧车脏标记；完好或无变化时返回 `None`。
    pub fn take_armor_delta(&mut self, key: SpaceKey) -> Option<ArmorDeltaView> {
        self.sync_live_armor();
        let rec = self.armor.get_mut(&key)?;
        let delta = rec.tracker.drain_delta(&mut rec.state)?;
        Some(pack_armor_delta(key, &delta))
    }

    /// 生成供后加入客户端衔接增量流的全量稀疏快照；完好载具返回 `None`。
    pub fn armor_full_snapshot(&mut self, key: SpaceKey) -> Option<ArmorDeltaView> {
        self.sync_live_armor();
        let rec = self.armor.get_mut(&key)?;
        let snap = rec.tracker.full_snapshot(&rec.state)?;
        Some(pack_armor_delta(key, &snap))
    }

    /// 按客户端独立游标收集需要下发的权威装甲快照（多端互不吞包，完好不发）。
    ///
    /// `reset_keys` 中的载具（如客户端尚未持有方块修订）游标按 `0` 处理并发送全量快照。
    pub fn collect_armor_deltas_for_client(
        &mut self,
        client_id: u64,
        visible: &[SpaceKey],
        reset_keys: &BTreeSet<SpaceKey>,
    ) -> Vec<ArmorDeltaView> {
        self.sync_live_armor();
        let mut out = Vec::new();
        for &key in visible {
            let Some(rec) = self.armor.get_mut(&key) else {
                continue;
            };
            rec.tracker.publish(&mut rec.state);
            let cursor = if reset_keys.contains(&key) {
                0
            } else {
                rec.client_revs.get(&client_id).copied().unwrap_or(0)
            };
            if let Some(delta) = rec.tracker.delta_for_client(&rec.state, cursor) {
                rec.client_revs.insert(client_id, delta.rev);
                out.push(pack_armor_delta(key, &delta));
            }
        }
        out
    }

    /// 为一批可见载具收集需要下发的权威装甲快照（默认单游标封装）。
    pub fn collect_armor_deltas(
        &mut self,
        visible: &[SpaceKey],
        newcomers: &BTreeSet<SpaceKey>,
    ) -> Vec<ArmorDeltaView> {
        self.collect_armor_deltas_for_client(0, visible, newcomers)
    }

    /// 在客户端镜像上幂等应用一条 [`ArmorDeltaView`]。
    ///
    /// # Errors
    ///
    /// 线上字节流损坏、超限或元数据不一致时返回 [`ArmorError::Codec`]。
    pub fn apply_armor_delta_view(
        &mut self,
        view: &ArmorDeltaView,
        budget: &ArmorBudgetConfig,
    ) -> Result<bool, ArmorError> {
        let delta = unpack_armor_delta(view, budget)?;
        let key = SpaceKey(view.key);
        let rec = self.armor.entry(key).or_default();
        Ok(apply_armor_delta(&mut rec.state, &delta))
    }

    /// 在格被击碎时清理对应的稀疏装甲格损伤。
    pub(crate) fn on_armor_cell_broken(&mut self, key: SpaceKey, grid_cell: LocalCell) {
        if let Some(rec) = self.armor.get_mut(&key) {
            if rec.state.cell_damage(grid_cell).is_some() {
                rec.state.set_cell_damage(grid_cell, CellDamage::default());
                rec.state.advance_rev();
            }
        }
    }

    /// 在载具拆分为两辆时迁移对应格损伤，并标记双方下次同步发送全量替换快照。
    pub(crate) fn on_armor_split(
        &mut self,
        from: SpaceKey,
        into: SpaceKey,
        moved_cells: &BTreeSet<LocalCell>,
    ) {
        let Some(src) = self.armor.get_mut(&from) else {
            return;
        };
        if src.state.is_clean() && src.unknown_raw.is_none() {
            return;
        }
        let mut moved = ArmorState::new();
        let to_move: Vec<(LocalCell, CellDamage)> = src
            .state
            .cells()
            .iter()
            .filter(|(c, _)| moved_cells.contains(*c))
            .map(|(&c, &d)| (c, d))
            .collect();
        for (cell, dmg) in to_move {
            moved.set_cell_damage(cell, dmg);
            src.state.set_cell_damage(cell, CellDamage::default());
        }
        src.state.advance_rev();
        src.tracker.mark_force_full();
        if !moved.is_clean() {
            moved.advance_rev();
            let mut dst = ArmorRecord::from_restored(moved);
            dst.tracker.mark_force_full();
            self.armor.insert(into, dst);
        }
    }

    /// 在载具消失时回收其稀疏装甲侧车记录。
    pub(crate) fn on_armor_gone(&mut self, key: SpaceKey) {
        self.armor.remove(&key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_vehicle::Tune;

    #[test]
    fn lifecycle_hooks_clear_migrate_and_force_full_snapshot() {
        let mut fleet = Fleet::new(Tune::default());
        let (a, b) = (SpaceKey(1), SpaceKey(2));
        let mut st = ArmorState::new();
        let d1 = CellDamage {
            dent_q: -120,
            strain_q: 30,
            normal_offset: [0.0; 3],
        };
        let d2 = CellDamage {
            dent_q: -250,
            strain_q: 75,
            normal_offset: [0.0; 3],
        };
        st.set_cell_damage([0, 0, 0], d1);
        st.set_cell_damage([3, 0, 0], d2);
        fleet.armor.insert(a, ArmorRecord::from_restored(st));

        // 拆分迁移：格 [3, 0, 0] 随新载具迁出，双方均强制发全量快照。
        let moved = BTreeSet::from([[3, 0, 0]]);
        fleet.on_armor_split(a, b, &moved);
        assert!(fleet
            .armor_state(a)
            .unwrap()
            .cell_damage([3, 0, 0])
            .is_none());
        assert_eq!(fleet.armor_state(a).unwrap().dent_q([0, 0, 0]), -120);
        assert_eq!(fleet.armor_state(b).unwrap().dent_q([3, 0, 0]), -250);
        assert!(fleet.take_armor_delta(a).unwrap().is_full);
        assert!(fleet.take_armor_delta(b).unwrap().is_full);

        // 击碎格损伤清理与载具消失回收。
        fleet.on_armor_cell_broken(a, [0, 0, 0]);
        assert!(fleet
            .armor_state(a)
            .unwrap()
            .cell_damage([0, 0, 0])
            .is_none());
        fleet.on_armor_gone(b);
        assert!(fleet.armor_state(b).is_none());
    }
}
