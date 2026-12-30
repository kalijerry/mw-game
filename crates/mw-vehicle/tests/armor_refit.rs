//! 装甲拓扑重挂后保留稀疏战损，接缝编号变了时按位置搬运。

use mw_armor::{
    AnchorId, ArmorBudgetConfig, ArmorState, ArmorTuning, CellDamage, CellInput, SeamId, StripAxis,
};
use mw_motion::Pose;
use mw_physics::{ArmorMaterialDef, MaterialId};
use mw_vehicle::{Cell, Grid, Tune, World};

#[test]
fn armor_refit_remaps_persisted_damage_by_seam_cells() {
    let mut grid = Grid::new();
    let mut plates = Vec::new();
    for x in 0..5 {
        for z in 0..2 {
            let cell = [x, 0, z];
            grid.set(cell, Cell::block(1.0, 60.0));
            plates.push(CellInput {
                cell,
                axis: StripAxis::X,
                plate_normal: [0, 1, 0],
                thickness: 1.0,
                material: MaterialId::new("steel").unwrap(),
                armor_def: ArmorMaterialDef::baseline_steel(),
            });
        }
    }
    let mut world = World::new(1.0 / 120.0, Tune::default());
    let craft = world.add(grid, &Pose::REST).unwrap();
    let budget = ArmorBudgetConfig::default();
    let tuning = ArmorTuning::default();
    world
        .attach_armor(craft, &plates, [0, 0, 0], budget, tuning)
        .unwrap();

    let mut saved = ArmorState::new();
    let dent = CellDamage {
        dent_q: -30,
        ..CellDamage::default()
    };
    saved.set_cell_damage([0, 0, 0], dent);
    saved.set_cell_damage([4, 0, 0], dent);
    saved.set_seam_damage_q(SeamId(0), 100);
    saved.set_seam_damage_q(SeamId(1), 200);
    saved.mark_seam_severed(SeamId(2));
    saved.set_seam_efficiency_override(SeamId(3), Some(0.55));
    saved.insert_patch_anchor(SeamId(4), AnchorId(8));
    saved.set_rev(10);
    saved.clear_dirty();
    world.restore_armor(craft, &saved);

    world.edit(craft, [0, 0, 0], None).unwrap();
    world
        .attach_armor(craft, &plates[1..], [0, 0, 1], budget, tuning)
        .unwrap();
    let state = world.armor_state(craft).unwrap();
    assert_eq!(state.rev(), 11);
    assert_eq!(state.dent_q([0, 0, 0]), 0);
    assert_eq!(state.dent_q([4, 0, 0]), -30);
    assert_eq!(state.seam_damages().len(), 1);
    assert_eq!(state.seam_damage_q(SeamId(0)), 200);
    assert_eq!(state.severed_seam_count(), 1);
    assert!(state.is_seam_severed(SeamId(1)));
    assert_eq!(state.seam_efficiency_override(SeamId(2)), Some(0.55));
    assert_eq!(state.patch_anchor_for(SeamId(3)), Some(AnchorId(8)));
}
