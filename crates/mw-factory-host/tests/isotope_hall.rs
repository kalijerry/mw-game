//! 同位素车间：从靶件原料走到热源、射线源和示踪剂；水池和热室排没排成直线。

mod hall_kit;
mod works_kit;

use mw_mod_plant::Stall;
use works_kit::{raise, Works, TERMINAL};

const ROW: [&str; 16] = [
    "iso_target_press",
    "plant_control",
    "plant_power",
    "iso_core_channel",
    "iso_beam_target",
    "plant_power",
    "plant_control",
    "iso_pool",
    "iso_hot_cell",
    "iso_manipulator",
    "plant_control",
    "iso_hot_cell_heavy",
    "iso_manipulator",
    "plant_power",
    "iso_dispenser",
    "plant_control",
];

fn isotope(shift: (&'static str, i32)) -> Works {
    let items = [
        ("high_level_waste", 4),
        ("powder_cobalt", 4),
        ("plate_steel", 4),
        ("salt", 4),
        ("plate_steel", 4),
        ("plate_lead", 8),
    ];
    let mut row = ROW.to_vec();
    row.push("plant_power");
    raise("plant_terminal_isotope", &row, &items, &[], 0, shift)
}

/// 16 件靶件冷却后分出热源同位素 4 份、放射钴 5 份，分装两炉各 4 件；四件示踪靶件出 2 瓶示踪剂。
#[test]
fn the_isotope_hall_turns_targets_into_sources_and_tracer() {
    let mut works = isotope(("", 0));
    works.hall.run(1_600_000);
    let view = works
        .hall
        .state
        .plant_view(works.hall.at(TERMINAL))
        .unwrap();
    assert!(view.formed, "{view:?}");
    assert_eq!(works.made("tracer_vial"), 2, "{view:?}");
    assert_eq!(works.made("iso_heat_source"), 4, "{view:?}");
    assert_eq!(works.made("ndt_source"), 4);
}

/// 热室往南挪两格就掉出了单向通道：停着并报原因，长寿命线出不了货。
#[test]
fn a_hot_cell_out_of_line_stops() {
    let mut works = isotope(("iso_hot_cell", 2));
    works.hall.run(1_600_000);
    let view = works
        .hall
        .state
        .plant_view(works.hall.at(TERMINAL))
        .unwrap();
    assert_eq!(view.stall, Some(Stall::OffLane), "{view:?}");
    assert_eq!(works.made("ndt_source"), 0);
}

/// 放射源探伤室比射线管探伤室省电，代价是每批耗掉一只密封射线源。
#[test]
fn the_source_radiography_room_saves_power_and_uses_up_a_source() {
    let steps: Vec<_> = mw_factory_host::plant_steps()
        .filter(|s| s.block.starts_with("weld_rt_"))
        .collect();
    let source = steps
        .iter()
        .find(|s| s.block == "weld_rt_source_t4")
        .unwrap();
    assert!(source.inputs.contains(&("ndt_source", 1)));
    assert_eq!(
        source.outputs,
        &[("sound_pipe", 12), ("flawed_pipe_weld", 4)]
    );
}
