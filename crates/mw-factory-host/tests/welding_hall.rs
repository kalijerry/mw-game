//! 焊接厂：厚板从钢板走到一级焊缝件（次品刨开补焊再检），薄板着色探伤，射线室隔离前后的对比。

mod hall_kit;
mod works_kit;

use mw_mod_plant::Stall;
use works_kit::{raise, Works, TERMINAL};

/// 坡口、焊条、预热、手工焊、热处理、超声和补焊连成一圈。
const THICK: [&str; 18] = [
    "weld_bevel_mill_t4",
    "plant_control",
    "plant_power",
    "weld_coater_t4",
    "weld_oven_t4",
    "plant_furnace",
    "plant_control",
    "weld_preheat_t4",
    "plant_power",
    "plant_furnace",
    "weld_arc_t4",
    "weld_anneal_t4",
    "plant_control",
    "plant_power",
    "weld_ut_t4",
    "weld_repair_thick_t4",
    "weld_stub_t4",
    "plant_furnace",
];

fn view(works: &Works) -> mw_mod_plant::HallView {
    let hall = &works.hall;
    hall.state.plant_view(hall.at(TERMINAL)).unwrap()
}

/// 64 张钢板铣出 8 件坡口，焊完经超声退回 1 件；补焊后回到热处理，等下一批一起检。
#[test]
fn thick_plate_becomes_rated_welds_and_flaws_are_rewelded() {
    let items = [
        ("plate_steel", 64),
        ("plate_steel", 64),
        ("rod_steel", 24),
        ("clay", 12),
        ("limestone", 6),
    ];
    let mut row = THICK.to_vec();
    row.push("plant_control");
    let mut works = raise("plant_terminal_welding", &row, &items, &[], 0, ("", 0));
    works.hall.run(900_000);
    let view = view(&works);
    assert!(view.formed, "{view:?}");
    // 16 件坡口分两批过超声：各放行 7 件，退回的刨开补焊。
    let got = ["pressure_weld", "flawed_thick_weld", "iron_dust"].map(|k| works.made(k));
    assert!(got[0] >= 14, "{got:?} {view:?}");
    assert_eq!(works.made("flawed_thick_weld"), 0, "{view:?}");
    assert!(got[2] > 0, "焊条头回炉");
}

/// 氩弧焊管和射线探伤。`apart` 时射线室摆在最东头、中间空开，否则紧挨着焊机。
fn pipes(apart: bool) -> Works {
    pipes_with("weld_rt_t4", apart, &[], &[])
}

/// 同一排工位，`station` 换成哪一间探伤室，另备它要的料。
fn pipes_with(
    station: &'static str,
    apart: bool,
    items: &[(&'static str, u32)],
    fluids: &[(&'static str, u32)],
) -> Works {
    let mut row = vec![
        "weld_pipe_beveler_t4",
        "plant_control",
        "plant_power",
        "weld_tig_t4",
    ];
    let room = ["plant_power", "weld_lead_screen", station, "plant_control"];
    let rest = ["weld_repair_pipe_t4", "plant_control", "plant_power"];
    if apart {
        row.extend(rest);
        row.extend(["gap"; 6]);
        row.extend(room);
    } else {
        row.extend(room);
        row.extend(rest);
    }
    let stock = [("plate_stainless", 32), ("pipe", 32), ("welding_wire", 16)];
    let gas = [("argon", 6_000)];
    raise(
        "plant_terminal_welding",
        &row,
        &[&stock, items].concat(),
        &[&gas, fluids].concat(),
        1,
        ("", 0),
    )
}

/// 射线室挨着焊机就停着；隔开以后 16 段管先过 4 批探伤，放行合格管段。
#[test]
fn the_radiography_room_must_stand_apart() {
    let mut crowded = pipes(false);
    crowded.hall.run(400_000);
    let seen = view(&crowded);
    assert_eq!(seen.stall, Some(Stall::Exposed), "{seen:?}");
    assert_eq!(crowded.made("sound_pipe"), 0);

    let mut apart = pipes(true);
    apart.hall.run(400_000);
    assert!(apart.made("sound_pipe") >= 12, "{:?}", view(&apart));
}

/// 胶片室 8 段放行 7 段，耗胶片和定影液、出废液；没有胶片就不开工。
#[test]
fn film_passes_more_pipe_and_uses_up_film_and_fixer() {
    let fixer = [("fixer", 1_000)];
    let mut works = pipes_with("weld_film_t4", true, &[("xray_film", 4)], &fixer);
    works.hall.run(400_000);
    assert!(works.made("sound_pipe") >= 14, "{:?}", view(&works));
    assert_eq!(works.made("xray_film"), 0);
    assert_eq!(works.drained("spent_fixer"), 1_000);

    let mut bare = pipes_with("weld_film_t4", true, &[], &fixer);
    bare.hall.run(400_000);
    assert_eq!(bare.made("sound_pipe"), 0);
}
