//! 给带钢板的载具挂装甲，接炮弹命中和补焊、敲平。
//!
//! 没有钢板的载具只在装进物理世界时看一遍方块，之后每步只查一次表。

use crate::catalog::Catalog;
use crate::fleet::{Fleet, State};
use crate::regions::Body;
use crate::run::Outcome;
use mw_armor::shell::ShellImpact;
use mw_armor::{ArmorBudgetConfig, ArmorTuning};
use mw_space_store::{SpaceKey, Spaces};
use mw_world::BlockPos;

/// 一辆船的装甲预算随钢板数放大，4096 格以内用原来的数。
#[must_use]
pub fn armor_budget(plates: usize) -> ArmorBudgetConfig {
    let base = ArmorBudgetConfig::default();
    ArmorBudgetConfig {
        max_vehicle_cells: base.max_vehicle_cells.max(plates),
        max_codec_entries: base.max_codec_entries.max(plates.saturating_mul(4)),
        ..base
    }
}

/// 解码存档和联机增量时的上限：按载具包围盒能装下的最多格数给。
/// 编解码另外按剩余字节数核对条目数，放大上限不会放大内存。
pub(crate) fn decode_budget() -> ArmorBudgetConfig {
    armor_budget(mw_vehicle::ROOMIEST as usize)
}

/// 对一格钢板做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldWork {
    /// 补焊这格上裂开和受损的接缝。
    Weld,
    /// 把凹下去的敲平。
    Hammer,
}

impl Fleet {
    /// 带钢板的载具挂上装甲，改过方块的重新编译。读档和解冻后存下的损伤装回去。
    pub(crate) fn fit_armor(&mut self, spaces: &Spaces, catalog: &Catalog) {
        let due: Vec<(SpaceKey, Body)> = self
            .berths
            .iter()
            .filter_map(|(&key, b)| match b.state {
                State::Live(id) if self.fitted.get(&key) != Some(&id) => Some((key, id)),
                _ => None,
            })
            .collect();
        for (key, id) in due {
            let (Some(space), Some(b)) = (spaces.get(key), self.berths.get(&key)) else {
                continue;
            };
            let inputs = catalog.hull_layout(space.cells().into_iter(), b.heading);
            self.fitted.insert(key, id);
            let had = self.physics.armor_state(id).is_some();
            let Some(root) = inputs.first().map(|c| c.cell) else {
                if had {
                    self.physics.detach_armor(id);
                }
                continue;
            };
            let budget = armor_budget(inputs.len());
            let tuning = ArmorTuning::default();
            if self
                .physics
                .attach_armor(id, &inputs, root, budget, tuning)
                .is_err()
            {
                continue;
            }
            let rec = self.armor.get_mut(&key);
            match rec {
                // 接缝编号重排过了，联机那头要整份换掉。
                Some(rec) if had => rec.tracker.mark_force_full(),
                Some(rec) if !rec.state.is_clean() => self.physics.restore_armor(id, &rec.state),
                _ => {}
            }
        }
    }

    /// 炮弹打中一辆载具。位置和方向是这辆载具空间里的坐标，下一步结算。
    /// 返回假表示没有这辆、它冻结着，或它没有装甲。
    pub fn shell(&mut self, key: SpaceKey, mut hit: ShellImpact) -> bool {
        let Some(b) = self.berths.get(&key) else {
            return false;
        };
        let State::Live(id) = b.state else {
            return false;
        };
        if self.fitted.get(&key) == Some(&id) && self.physics.armor_state(id).is_none() {
            return false;
        }
        hit.ray_origin = b.heading.turn_point(hit.ray_origin);
        hit.ray_dir = b.heading.turn_point(hit.ray_dir);
        self.shells.push((key, hit));
        true
    }

    /// 结算排着的炮弹。
    pub(crate) fn land_shells(
        &mut self,
        spaces: &mut Spaces,
        catalog: &Catalog,
        out: &mut Outcome,
    ) {
        for (key, hit) in std::mem::take(&mut self.shells) {
            let Some(State::Live(id)) = self.berths.get(&key).map(|b| &b.state) else {
                continue;
            };
            let id = *id;
            let events = self.physics.apply_shell(id, &hit);
            self.sync_live_armor();
            if !events.is_empty() {
                self.apply(spaces, catalog, (id.region, &events), out);
                self.fit_armor(spaces, catalog);
            }
        }
    }

    /// 在空间里的 `at` 那块钢板上补焊或敲平。返回修了几处，0 表示没什么可修。
    pub fn field_work(&mut self, key: SpaceKey, at: BlockPos, work: FieldWork) -> usize {
        let Some(b) = self.berths.get(&key) else {
            return 0;
        };
        let State::Live(id) = b.state else {
            return 0;
        };
        let cell = b.heading.turn(crate::ground::cell(at));
        let done = match work {
            FieldWork::Hammer => usize::from(self.physics.hammer(id, cell)),
            FieldWork::Weld => self.physics.weld(id, cell),
        };
        if done > 0 {
            self.sync_live_armor();
        }
        done
    }
}
