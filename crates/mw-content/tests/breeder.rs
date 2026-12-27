//! 用正式设备配方，从上游材料走到升级件，再用电站退回的物品走回收路线。
use std::collections::BTreeSet;

#[test]
fn shop_builds_cycle_equipment_and_recovers_parts() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let mut have = BTreeSet::from([
        "tailings",
        "iron_plate",
        "plate_steel",
        "plate_titanium",
        "rod_steel",
        "wire",
        "gear",
        "circuit",
        "salt",
    ]);
    for key in [
        "ingot_uranium",
        "rod_uranium",
        "fission_rod_fresh",
        "rod_tongs",
        "source_rod_t1",
        "source_rod_t2",
        "source_rod_t3",
        "accelerator_t1",
        "accelerator_t2",
        "accelerator_t3",
        "regulator",
        "decay_pellet",
        "source_rod_t1",
    ] {
        if key == "decay_pellet" {
            have.extend([
                "fission_rod_spent",
                "source_rod_depleted",
                "decay_pellet_spent",
            ]);
            have.remove("plate_steel");
        }
        let id = items.id(key).unwrap();
        assert!(
            recipes.makers(id).into_iter().any(|r| r
                .ingredients()
                .iter()
                .all(|s| have.contains(items.get(s.item).key.as_str()))),
            "{key}"
        );
        have.insert(key);
    }
}
