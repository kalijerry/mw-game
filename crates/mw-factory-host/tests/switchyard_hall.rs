//! 开关与铁塔车间：铁塔角钢链和开关柜链各从进料走到成品。

mod hall_kit;
mod works_kit;

use works_kit::{raise, TERMINAL};

const TOWER: [&str; 8] = [
    "angle_mill_t4",
    "angle_punch_t4",
    "plant_control",
    "plant_power",
    "angle_pickler_t4",
    "galvanize_bath_t4",
    "plant_control",
    "plant_power",
];

/// 轧、冲、洗、镀：24 块钢板出 24 根镀锌角钢，冲下的角料另出。
#[test]
fn plate_becomes_galvanized_angle() {
    let items = [("plate_steel", 24), ("ingot_zinc", 6), ("coal", 6)];
    let fluids = [("sulfuric_acid", 1_000)];
    let mut works = raise(
        "plant_terminal_switchyard",
        &TOWER,
        &items,
        &fluids,
        1,
        ("", 0),
    );
    works.hall.run(900_000);
    let view = works
        .hall
        .state
        .plant_view(works.hall.at(TERMINAL))
        .unwrap();
    assert!(view.formed, "{view:?}");
    assert_eq!(works.made("steel_galvanized"), 24, "{view:?}");
    assert_eq!(works.made("punch_offcut"), 6, "{view:?}");
}

const CABINET: [&str; 9] = [
    "breaker_bench_t4",
    "instr_winder_t4",
    "plant_control",
    "plant_power",
    "relay_bench_t4",
    "cabinet_bench_t4",
    "plant_control",
    "plant_power",
    "cabinet_test_t4",
];

/// 三种元件合装，8 台过试验固定出 7 台合格、1 台接错线。
#[test]
fn parts_become_tested_switch_cabinets() {
    let items = [
        ("insulator", 16),
        ("wire", 64),
        ("wire", 32),
        ("plate_brass", 24),
        ("transformer_core", 4),
        ("winding_copper", 8),
        ("insulating_varnish", 4),
        ("copper_busbar", 32),
        ("plate_steel", 32),
    ];
    let mut works = raise(
        "plant_terminal_switchyard",
        &CABINET,
        &items,
        &[],
        0,
        ("", 0),
    );
    works.hall.run(1_800_000);
    let view = works
        .hall
        .state
        .plant_view(works.hall.at(TERMINAL))
        .unwrap();
    assert!(view.formed, "{view:?}");
    assert_eq!(works.made("switch_cabinet"), 7, "{view:?}");
    assert_eq!(works.made("switch_cabinet_miswired"), 1, "{view:?}");
}
