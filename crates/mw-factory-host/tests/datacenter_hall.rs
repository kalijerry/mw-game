//! 数据中心端到端：主板、芯片和钢板装成服务器，上架液冷，在跑的机柜经交换机柜给出算力。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(2, 2, 2);
const IN: BlockPos = BlockPos::new(1, 2, 3);
const WATER: BlockPos = BlockPos::new(1, 2, 4);

/// 一间机房：一排装配台、两台机柜、一座冷却塔；墙上两台精密空调，地上铺几块防静电地板。
/// 返回外壳最远一格。
fn build(hall: &mut Hall, hvac: bool) -> BlockPos {
    let devices = [
        "dc_bench_t6+plant_control+plant_power+plant_loader",
        "dc_rack_t6+dc_rack_t6+plant_control+plant_power+plant_pump",
        "dc_tower_t6+plant_control+plant_power",
        "dc_switch_t6",
    ];
    let far = hall.line_up(&devices).offset([2, 1, 2]);
    hall.shell(far, &["plant_wall"]);
    for x in (3..far.x).step_by(2) {
        for z in (3..far.z).step_by(2) {
            hall.put(BlockPos::new(x, 1, z), "plant_esd_floor");
        }
    }
    if hvac {
        for x in [5, 9] {
            hall.put(BlockPos::new(x, far.y, 5), "plant_hvac");
        }
    }
    hall.put(IN, "port_item_in");
    hall.put(WATER, "port_fluid_in_t4");
    for y in [2, 4, 6] {
        hall.put(BlockPos::new(far.x, y, 5), "port_energy_t7");
        hall.put(BlockPos::new(far.x + 1, y, 5), "cable_t7");
        hall.put(BlockPos::new(far.x + 2, y, 5), "creative_source");
    }
    hall.put(TERMINAL, "plant_terminal_data");
    hall.flush();
    hall.run(3_000);
    far
}

#[test]
fn servers_are_built_racked_cooled_and_counted_as_compute() {
    let mut hall = Hall::open(None);
    build(&mut hall, true);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert!(view.formed && view.missing.is_empty(), "{view:?}");
    assert!(hall.state.hall_compute().values().all(|c| c.1 == 0));
    for (key, n) in [("control_board_t5", 4), ("ic_g3", 8), ("plate_steel", 8)] {
        let id = hall.item(key);
        let put = |m: &mut Machine| m.input.insert(id, n);
        assert_eq!(hall.state.industry.with_machine(IN, put), Some(n));
    }
    let water = hall
        .state
        .industry
        .shop
        .fluid_id("distilled_water")
        .unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(water, 8_000);
    assert_eq!(
        hall.state.industry.with_machine(WATER, fill),
        Some(Ok(8_000))
    );
    hall.run(60_000);
    let sources = hall.state.hall_compute();
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(sources.len(), 1, "{view:?}");
    let (&switch, &(group, units, _)) = sources.iter().next().unwrap();
    assert_eq!((group, units), (TERMINAL, 4), "{view:?}");
    let tally = hall.state.switch_view(switch).unwrap();
    assert_eq!((tally.running, tally.racks), (2, 2));
}

#[test]
fn a_room_without_climate_control_stays_dark() {
    let mut hall = Hall::open(None);
    build(&mut hall, false);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert!(!view.missing.is_empty(), "{view:?}");
}

/// 图纸搭出来的机房：条件齐、每个工位的配套都够。
#[test]
fn the_printed_rooms_have_every_station_served() {
    let prints = mw_factory_host::hall_prints_of("base:plant_terminal_data");
    let mut seen = 0;
    for (_, print) in prints {
        let mut hall = Hall::open_at(BlockPos::new(0, 0, 0), None);
        hall.put(TERMINAL, print.terminal_block);
        let terminal = hall.at(TERMINAL);
        let plan = print.plan(&hall.reg, terminal, 0, |_| Some(mw_world::AIR));
        for (pos, block) in plan.unwrap().gaps() {
            hall.world.set_block(pos, block);
        }
        hall.run(3_000);
        let view = hall.state.plant_view(terminal).unwrap();
        assert!(
            view.formed && view.missing.is_empty(),
            "{}: {view:?}",
            print.id
        );
        let from = terminal.offset(print.terminal.map(|v| -v));
        for (at, name) in print.layout() {
            if name.starts_with("dc_") && name != "dc_switch_t6" {
                let piece = hall.state.plant_piece(from.offset(at)).unwrap();
                assert!(piece.lacking.is_empty(), "{} {name}{at:?}", print.id);
            }
        }
        seen += 1;
    }
    assert_eq!(seen, 2);
}
