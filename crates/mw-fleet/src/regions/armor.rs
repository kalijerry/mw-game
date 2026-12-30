//! 把装甲操作转给载具所在的那块区域。

use super::{Body, Regions};
use mw_armor::shell::ShellImpact;
use mw_armor::{ArmorBudgetConfig, ArmorState, ArmorTuning, CellInput};
use mw_vehicle::{Cell3, Event};

impl Regions {
    pub fn attach_armor(
        &mut self,
        b: Body,
        inputs: &[CellInput],
        root: Cell3,
        budget: ArmorBudgetConfig,
        tuning: ArmorTuning,
    ) -> Result<(), mw_armor::ArmorError> {
        let Some(r) = self.of_mut(b) else {
            return Err(mw_armor::ArmorError::InvalidInput("没有这辆载具".into()));
        };
        r.physics
            .attach_armor(b.craft, inputs, root, budget, tuning)
    }

    pub fn detach_armor(&mut self, b: Body) {
        if let Some(r) = self.of_mut(b) {
            r.physics.detach_armor(b.craft);
        }
    }

    pub fn restore_armor(&mut self, b: Body, state: &ArmorState) {
        if let Some(r) = self.of_mut(b) {
            r.physics.restore_armor(b.craft, state);
        }
    }

    pub fn apply_shell(&mut self, b: Body, hit: &ShellImpact) -> Vec<Event> {
        self.of_mut(b).map_or_else(Vec::new, |r| {
            r.physics
                .apply_shell_impacts(b.craft, std::slice::from_ref(hit))
                .events
        })
    }

    pub fn hammer(&mut self, b: Body, at: Cell3) -> bool {
        self.of_mut(b)
            .is_some_and(|r| r.physics.repair_armor_dent(b.craft, at).is_some())
    }

    /// 焊上这一格两侧裂开和受损的接缝，返回焊了几条。
    pub fn weld(&mut self, b: Body, at: Cell3) -> usize {
        let Some(r) = self.of_mut(b) else {
            return 0;
        };
        let (Some(topo), Some(state)) = (
            r.physics.armor_topology(b.craft),
            r.physics.armor_state(b.craft),
        ) else {
            return 0;
        };
        let hurt: Vec<_> = topo
            .seams_touching_cell(at)
            .iter()
            .copied()
            .filter(|&s| state.is_seam_severed(s) || state.seam_damage_q(s) > 0)
            .collect();
        let welded = hurt
            .into_iter()
            .filter(|&s| r.physics.repair_armor_weld(b.craft, s).is_some());
        welded.count()
    }
}
