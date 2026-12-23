//! “整车”物品的内容核对。放下、下水、开动见 `client/glue/tests/hosted`、
//! `network/tests/live_vehicle.rs` 与 `mw-fleet` 的蓝图物理用例。
use mw_play::{default_items, spaces::PRESETS};

#[test]
fn every_plan_has_an_item() {
    let (items, _) = default_items().unwrap();
    for id in PRESETS {
        assert!(items.id(&mw_vehicle_plan::item_of(id)).is_some(), "{id}");
    }
}

/// 完整内容下，发动机等到蒸汽时代，机翼等到电气时代；没有高级部件的图纸不用提前等。
#[test]
fn parts_wait_for_their_era() {
    let (items, recipes) = default_items().unwrap();
    let uses = |part: &str| -> Vec<&str> {
        let id = items.id(part).unwrap();
        let mut made = recipes.all().iter().filter(|r| r.output.item == id);
        let r = made.next().expect("有配方");
        assert!(made.next().is_none(), "{part} 不止一条配方");
        r.ingredients()
            .iter()
            .map(|i| items.get(i.item).key.as_str())
            .collect()
    };
    for (part, metal) in [
        ("vehicle_engine", "plate_steel"),
        ("vehicle_burner", "plate_brass"),
        ("vehicle_wing", "plate_aluminum"),
        ("vehicle_rotor", "plate_aluminum"),
        ("vehicle_gyro", "gear_aluminum"),
    ] {
        assert!(uses(part).contains(&metal), "{part}");
    }
    for id in ["car", "truck", "digger", "boat", "airship"] {
        let parts = mw_vehicle_plan::plan(id).unwrap().parts();
        for late in ["wing", "rotor", "gyro"] {
            let name = format!("base:vehicle_{late}");
            assert!(!parts.contains_key(name.as_str()), "{id} 用了 {late}");
        }
    }
}
