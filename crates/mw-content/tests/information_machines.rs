//! 五档主要机器走组件线；晶圆厂和封装厂的设备不要五档组件。

use mw_items::Kind;

fn input_keys(key: &str) -> Vec<String> {
    let (items, recipes) = mw_content::default_items().unwrap();
    let makers = recipes.makers(items.id(key).unwrap());
    assert!(!makers.is_empty(), "{key} 没有配方");
    let Kind::Process { inputs, .. } = &makers[0].kind else {
        panic!("{key} 应走装配机");
    };
    inputs
        .iter()
        .map(|s| items.get(s.item).key.clone())
        .collect()
}

#[test]
fn tier5_controllers_take_tier5_components() {
    for key in [
        "fusion_ring_controller_t5",
        "plasma_turbine_controller_t5",
        "foundry_controller_t5",
        "component_line_controller_t5",
    ] {
        let inputs = input_keys(key);
        for part in ["casing_t5", "control_board_t5", "drive_t5"] {
            assert!(inputs.iter().any(|k| k == part), "{key} 缺 {part}");
        }
    }
}

#[test]
fn chip_hall_equipment_does_not_need_chips() {
    for key in ["crystal_puller_t5", "wafer_stepper_t5", "trim_tester_t5"] {
        assert!(
            input_keys(key).iter().all(|k| k != "control_board_t5"),
            "{key} 要先有芯片"
        );
    }
}
