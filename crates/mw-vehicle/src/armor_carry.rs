//! 拓扑重新编译后把损伤搬过去，读档时把存下的损伤装回去。
//!
//! 接缝编号由拓扑决定，格子一增减就会重排，所以按接缝两侧的格子认。

use crate::armor_bridge::apply_armor_breaches;
use crate::armor_collider::ArmorColliderState;
use crate::craft::CraftId;
use crate::hydro_geom::build_hydro_cells;
use crate::world::World;
use mw_armor::state::ArmorState;
use mw_armor::topology::ArmorTopology;
use std::collections::BTreeSet;

/// `old` 拓扑上的损伤换到 `new` 拓扑上；两边没有的格子和接缝丢掉。
pub(crate) fn carry_state(
    old: &ArmorTopology,
    was: &ArmorState,
    new: &ArmorTopology,
) -> ArmorState {
    let mut state = ArmorState::new();
    for (&cell, &damage) in was.cells() {
        if new.strip_at(cell).is_some() {
            state.set_cell_damage(cell, damage);
        }
    }
    let recorded: BTreeSet<_> = was
        .seam_damages()
        .keys()
        .chain(was.severed_seams())
        .chain(was.seam_efficiency_overrides().keys())
        .chain(was.patch_anchors().keys())
        .copied()
        .collect();
    for id in recorded {
        let Some(before) = old.seam(id) else {
            continue;
        };
        let mates = new.seams_touching_cell(before.cell_a).iter();
        let Some(seam) = mates
            .filter_map(|&id| new.seam(id))
            .find(|e| (e.cell_a, e.cell_b) == (before.cell_a, before.cell_b))
        else {
            continue;
        };
        let damage = was.seam_damage_q(before.id);
        if damage > 0 {
            state.set_seam_damage_q(seam.id, damage);
        }
        if was.is_seam_severed(before.id) {
            state.mark_seam_severed(seam.id);
        }
        if let Some(eta) = was.seam_efficiency_override(before.id) {
            state.set_seam_efficiency_override(seam.id, Some(eta));
        }
        if let Some(anchor) = was.patch_anchor_for(before.id) {
            state.insert_patch_anchor(seam.id, anchor);
        }
    }
    state.set_rev(was.rev().saturating_add(1));
    state
}

impl World {
    /// 把存下的损伤装回刚挂好装甲的载具：碰撞体和进水口跟着恢复。
    pub fn restore_armor(&mut self, id: CraftId, saved: &ArmorState) {
        let Some(craft) = self.crafts.get_mut(&id) else {
            return;
        };
        let Some(armor) = craft.armor.as_mut() else {
            return;
        };
        armor.state = saved.clone();
        armor.last_severed_count = armor.state.severed_seam_count();
        armor.collider_state = ArmorColliderState::default();
        let rebuilt =
            armor
                .collider_state
                .sync_if_needed(&armor.state, &armor.topology, &armor.tuning);
        if apply_armor_breaches(&mut craft.holds, &armor.topology, &armor.state) {
            craft.hydro_cells = build_hydro_cells(&craft.grid, &craft.holds);
        }
        if rebuilt {
            self.attach(id);
        }
    }

    /// 载具上已经没有装甲板时撤掉装甲。
    pub fn detach_armor(&mut self, id: CraftId) {
        if let Some(craft) = self.crafts.get_mut(&id) {
            craft.armor = None;
        }
    }
}
