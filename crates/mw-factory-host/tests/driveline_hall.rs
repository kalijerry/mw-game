//! 传动总装厂：整线从钢锭走到驱动件，以及精密工位离模锻压力线远近的对照。

mod hall_kit;
mod works_kit;

use hall_kit::Hall;
use mw_factory_host::HALL_PRINTS;
use mw_mod_plant::Stall;
use mw_world::{coord, BlockPos, Chunk, ChunkPos, AIR};
use works_kit::{raise, Works, TERMINAL};

/// 热加工和长件在西边，怕振的齿轮和跑合放在东头。
const GOOD: [&str; 15] = [
    "plant_control",
    "plant_power",
    "plant_furnace",
    "dl_billet_furnace_t4",
    "dl_forge_press_t4",
    "dl_temper_line_t4",
    "plant_control",
    "plant_power",
    "dl_box_cell_t4",
    "dl_drive_line_t4",
    "plant_control",
    "plant_power",
    "dl_gear_center_t4",
    "dl_run_in_t4",
    "plant_power",
];

/// 同样的设备，齿轮加工中心挨着模锻压力线。
const BAD: [&str; 15] = [
    "plant_control",
    "plant_power",
    "plant_furnace",
    "dl_billet_furnace_t4",
    "dl_forge_press_t4",
    "dl_gear_center_t4",
    "plant_control",
    "plant_power",
    "dl_temper_line_t4",
    "dl_box_cell_t4",
    "dl_drive_line_t4",
    "plant_control",
    "plant_power",
    "dl_run_in_t4",
    "plant_power",
];

fn works(row: &[&str]) -> Works {
    let items = [
        ("ingot_steel", 16),
        ("forging_die", 1),
        ("coke", 4),
        ("housing_machined", 4),
        ("ball_bearing", 16),
        ("rubber_gasket", 4),
        ("drive_t3", 4),
        ("motor_constant", 4),
        ("coupling_t4", 4),
        ("brake_t4", 4),
        ("lubricating_grease", 6),
        ("drive_blank_t5", 8),
    ];
    let fluids = [("quench_oil", 2_000), ("cutting_coolant", 500)];
    raise("plant_terminal_driveline", row, &items, &fluids, 2, ("", 0))
}

/// 一批钢锭经锻、调质、齿轮、箱体汇到总装；跑合台同时把八件半成品分成七件优级、一件普通。
#[test]
fn steel_becomes_drives() {
    let mut works = works(&GOOD);
    works.hall.run(1_200_000);
    let view = works
        .hall
        .state
        .plant_view(works.hall.at(TERMINAL))
        .unwrap();
    assert!(view.formed, "{view:?}");
    assert_eq!(works.made("drive_t4"), 4, "{view:?}");
    assert_eq!(works.made("drive_t5_prime"), 7, "{view:?}");
    assert_eq!(works.made("drive_t5"), 1, "{view:?}");
}

/// 齿轮加工中心挨着压力线就停着，减速箱缺齿轮，总装出不了货；跑合台离得远，照常。
#[test]
fn gear_center_beside_the_press_stops_the_line() {
    let mut works = works(&BAD);
    works.hall.run(1_200_000);
    let view = works
        .hall
        .state
        .plant_view(works.hall.at(TERMINAL))
        .unwrap();
    assert_eq!(view.stall, Some(Stall::Shaken), "{view:?}");
    assert_eq!(works.made("drive_t4"), 0, "{view:?}");
    assert_eq!(works.made("drive_t5_prime"), 7, "{view:?}");
}

/// 图纸搭出来就成形，长件连成线，怕振的工位离压力线够远。
#[test]
fn the_printed_hall_breaks_no_layout_rule() {
    let print = HALL_PRINTS
        .iter()
        .find(|p| p.id == "driveline_hall")
        .unwrap();
    let terminal = BlockPos::new(0, 80, 0);
    let mut hall = Hall::open(None);
    let far = print.last.into_iter().max().unwrap() / 16 + 1;
    for x in -far..=far {
        for z in -far..=far {
            for y in 4..9 {
                let chunk = ChunkPos::new(coord(x), y, coord(z));
                hall.world.insert_chunk(chunk, Chunk::filled(AIR));
            }
        }
    }
    hall.world.drain_events();
    hall.put(terminal, print.terminal_block);
    let look = |p| mw_world::BlockAccess::block(&hall.world, p);
    let plan = print.plan(&hall.reg, terminal, 0, look).unwrap();
    assert_eq!(plan.blocked, 0);
    for (at, block) in plan.gaps().collect::<Vec<_>>() {
        hall.world.set_block_with(at, block, &hall.reg);
    }
    hall.run(3_000);
    let view = hall.state.plant_view(terminal).unwrap();
    assert!(view.formed, "{view:?}");
    assert!(
        !matches!(view.stall, Some(Stall::OffLane | Stall::Shaken)),
        "{view:?}"
    );
}
