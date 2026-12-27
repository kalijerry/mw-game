//! 纳米碳厂和复合材料厂：从料走到成品；做梁的工位排没排成直线，热压罐整炉与混装的耗电。

mod hall_kit;
mod works_kit;

use mw_mod_plant::Stall;
use works_kit::{raise, Works, TERMINAL};

const NANO: [&str; 14] = [
    "plant_control",
    "nano_cvd_short_t6",
    "nano_cvd_long_t6",
    "plant_furnace",
    "nano_cvd_graphene_t6",
    "plant_power",
    "nano_wash_short_t6",
    "nano_wash_long_t6",
    "plant_pump",
    "nano_etch_t6",
    "plant_control",
    "nano_disperser_t6",
    "nano_spinner_t6",
    "plant_power",
];

/// 镍床 4 份出短管 32，酸洗回收 1 份镍粉，打成填料 32；铁床 4 份出长管 16，纺成 2 根长丝；
/// 铜箔每 4 张一批，12 张长成石墨烯箔，蚀刻一批吃 10 张、出石墨烯 10 片，剩 2 张等下一批。
#[test]
fn the_nano_hall_turns_gas_into_filler_filament_and_graphene() {
    let items = [
        ("nano_catalyst_ni", 4),
        ("nano_catalyst_fe", 4),
        ("copper_foil", 12),
        ("plate_plastic", 4),
    ];
    let fluids = [
        ("light_gas", 5_500),
        ("ethylene", 4_000),
        ("hydrochloric_acid", 2_000),
    ];
    let mut works = raise("plant_terminal_nano", &NANO, &items, &fluids, 2, ("", 0));
    works.hall.run(200_000);
    let view = works
        .hall
        .state
        .plant_view(works.hall.at(TERMINAL))
        .unwrap();
    assert!(view.formed, "{view:?}");
    assert_eq!(works.made("conductive_filler"), 32, "{view:?}");
    assert_eq!(works.made("nanotube_filament"), 2);
    assert_eq!(works.made("graphene_sheet"), 10);
    assert_eq!(works.made("copper_dust"), 1);
    assert_eq!(
        (works.made("powder_nickel"), works.made("iron_dust")),
        (1, 1)
    );
}

/// 做梁和做板的整条线，另有一台混装罐。
const COMPOSITE: [&str; 17] = [
    "comp_prepreg_t6",
    "plant_control",
    "plant_power",
    "comp_layup_uni_t6",
    "comp_vacuum_table",
    "comp_layup_quasi_t6",
    "plant_control",
    "plant_power",
    "comp_autoclave_beam_t6",
    "comp_pressure_station",
    "comp_autoclave_panel_t6",
    "plant_control",
    "plant_power",
    "comp_trim_beam_t6",
    "plant_loader",
    "comp_trim_panel_t6",
    "plant_control",
];

fn composite(shift: (&'static str, i32)) -> Works {
    let mut row = COMPOSITE.to_vec();
    row.extend(["plant_power", "comp_ndt_beam_t6", "comp_ndt_panel_t6"]);
    // 8 束配 2 份树脂铺 8 片。两台铺层机抢预浸料，料给足两边都开得了工。
    // 一个进料口一种料最多 64，碳纤维束分三个口。
    let items = [
        ("carbon_tow", 64),
        ("carbon_tow", 64),
        ("carbon_tow", 64),
        ("epoxy_resin", 48),
        ("polyimide_film", 32),
    ];
    raise(
        "plant_terminal_composite",
        &row,
        &items,
        &[("nitrogen", 6_000), ("nitrogen", 6_000)],
        0,
        shift,
    )
}

/// 预浸料 192 片，两种铺层机抢着用，梁和板都出得来。
#[test]
fn the_composite_hall_turns_tow_into_inspected_parts() {
    let mut works = composite(("", 0));
    works.hall.run(400_000);
    let view = works
        .hall
        .state
        .plant_view(works.hall.at(TERMINAL))
        .unwrap();
    assert!(view.formed && view.cleanliness >= 99, "{view:?}");
    assert!(works.made("composite_beam") >= 8, "{view:?}");
    assert!(works.made("composite_panel") >= 8, "{view:?}");
}

/// 长梁脱模台往南挪两格就掉出了直线：停着并报原因，梁出不来，板照做。
#[test]
fn a_beam_station_out_of_line_stops() {
    let mut works = composite(("comp_trim_beam_t6", 2));
    works.hall.run(400_000);
    let view = works
        .hall
        .state
        .plant_view(works.hall.at(TERMINAL))
        .unwrap();
    assert_eq!(view.stall, Some(Stall::OffLane), "{view:?}");
    assert_eq!(works.made("composite_beam"), 0);
    assert!(works.made("composite_panel") >= 8, "{view:?}");
}
