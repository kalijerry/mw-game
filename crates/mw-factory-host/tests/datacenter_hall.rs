//! 数据中心端到端：主板、芯片和钢板装成服务器，上架液冷，在跑的机柜经交换机柜给出算力。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(2, 2, 2);
const IN: BlockPos = BlockPos::new(1, 2, 3);
/// 出料口：机柜换下的整机从这里走。
const OUT: BlockPos = BlockPos::new(1, 2, 5);
const WATER: BlockPos = BlockPos::new(1, 2, 4);

/// 一间机房：一排装配台、两台机柜、一座冷却塔；墙上两台精密空调，地上铺几块防静电地板。
/// 返回外壳最远一格。
fn build(hall: &mut Hall, hvac: bool) -> BlockPos {
    let devices = [
        "dc_bench_t5+plant_control+plant_power+plant_loader",
        "dc_burnin_t5+plant_control+plant_power+plant_pump",
        "dc_rack_t6+dc_rack_t6+plant_control+plant_power+plant_pump",
        "dc_tower_t6+plant_control+plant_power",
        "dc_switch_t6",
    ];
    build_with(hall, &devices, hvac)
}

fn build_with(hall: &mut Hall, devices: &[&str], hvac: bool) -> BlockPos {
    let far = hall.line_up(devices).offset([2, 1, 2]);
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

fn fill_water(hall: &mut Hall, ml: u32) {
    let shop = &hall.state.industry.shop;
    let water = shop.fluid_id("distilled_water").unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(water, ml);
    assert_eq!(hall.state.industry.with_machine(WATER, fill), Some(Ok(ml)));
}

#[test]
fn servers_are_built_racked_cooled_and_counted_as_compute() {
    let mut hall = Hall::open(None);
    build(&mut hall, true);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert!(view.formed && view.missing.is_empty(), "{view:?}");
    assert!(hall.state.hall_compute().values().all(|c| c.1 == 0));
    for (key, n) in [
        ("server_mainboard", 8),
        ("memory_stick", 32),
        ("psu_module", 16),
        ("cold_plate", 16),
        ("plate_steel", 16),
    ] {
        let id = hall.item(key);
        let put = |m: &mut Machine| m.input.insert(id, n);
        assert_eq!(hall.state.industry.with_machine(IN, put), Some(n));
    }
    // 先是老化架用掉一箱冷却水，出机后两台机柜再要一箱。
    fill_water(&mut hall, 8_000);
    hall.run(200_000);
    fill_water(&mut hall, 8_000);
    hall.run(100_000);
    let sources = hall.state.hall_compute();
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(sources.len(), 1, "{view:?}");
    let (&switch, &(group, units, _)) = sources.iter().next().unwrap();
    assert_eq!((group, units), (TERMINAL, 4), "{view:?}");
    let tally = hall.state.switch_view(switch).unwrap();
    assert_eq!((tally.running, tally.racks), (2, 2));
}

/// 换代的一套：装配台把服务器插上光模块，挨着交换机柜的光互连机柜接上光纤。
#[test]
fn optical_servers_on_a_linked_rack_give_triple_compute() {
    let mut hall = Hall::open(None);
    build_with(
        &mut hall,
        &[
            "dc_bench_optical+plant_control+plant_power+plant_loader",
            "dc_switch_t6+dc_rack_optical+plant_control+plant_power+plant_pump",
            "dc_tower_t6+plant_control+plant_power",
        ],
        true,
    );
    for (key, n) in [("server_node", 1), ("optical_module", 2)] {
        let id = hall.item(key);
        let put = |m: &mut Machine| m.input.insert(id, n);
        assert_eq!(hall.state.industry.with_machine(IN, put), Some(n));
    }
    fill_water(&mut hall, 8_000);
    hall.run(60_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    let sources = hall.state.hall_compute();
    let (&switch, &(_, units, _)) = sources.iter().next().unwrap();
    assert_eq!(units, 6, "{view:?}");
    let tally = hall.state.switch_view(switch).unwrap();
    assert_eq!((tally.linked, tally.optical), (1, 1));
}

#[test]
fn a_room_without_climate_control_stays_dark() {
    let mut hall = Hall::open(None);
    build(&mut hall, false);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert!(!view.missing.is_empty(), "{view:?}");
}

/// 按用途分型的两种机柜照样上得了架：加速型接水，风冷不接水。
#[test]
fn accelerator_and_air_cooled_racks_supply_compute() {
    let mut hall = Hall::open(None);
    build_with(
        &mut hall,
        &[
            "dc_switch_t6+dc_rack_accel+plant_control+plant_power+plant_pump",
            "dc_rack_air+plant_control+plant_power",
        ],
        true,
    );
    fill_water(&mut hall, 8_000);
    hall.put(OUT, "port_item_out");
    hall.flush();
    hall.run(3_000);
    for key in ["server_node_accel", "server_node_air"] {
        let id = hall.item(key);
        let put = |m: &mut Machine| m.input.insert(id, 1);
        assert_eq!(hall.state.industry.with_machine(IN, put), Some(1));
    }
    hall.run(60_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    let sources = hall.state.hall_compute();
    let (&switch, _) = sources.iter().next().unwrap();
    let tally = hall.state.switch_view(switch).unwrap();
    assert_eq!(
        (tally.running, tally.accel, tally.air),
        (2, 1, 1),
        "{view:?}"
    );
    assert_eq!(tally.units, 6, "{view:?}");
    // 服役期满的整机退到出料口，等着拉去拆解。
    hall.run(240_000);
    assert!(hall.output(OUT, "retired_server") >= 1);
}

/// 轻量版和空岛版的服务器用到底：跑完一批，出料口里什么也没有。
#[test]
fn light_editions_keep_their_servers() {
    for (keep, left) in [(false, 1), (true, 0)] {
        let mut hall = Hall::open(None);
        hall.state.set_keep_servers(keep);
        build_with(&mut hall, &["dc_rack_air+plant_control+plant_power"], true);
        hall.put(OUT, "port_item_out");
        hall.flush();
        hall.run(3_000);
        let id = hall.item("server_node_air");
        let put = |m: &mut Machine| m.input.insert(id, 1);
        assert_eq!(hall.state.industry.with_machine(IN, put), Some(1));
        hall.run(300_000);
        assert_eq!(hall.output(OUT, "retired_server"), left, "keep = {keep}");
    }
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

/// 训练成排产的处理器装进神经机架：四台并排走一条供养回路，调度路数比服务器机柜多得多。
#[test]
fn neural_racks_on_one_loop_give_order_slots() {
    let mut hall = Hall::open(None);
    build_with(
        &mut hall,
        &[
            "dc_switch_t6+dc_rack_neural+dc_rack_neural+dc_rack_neural+dc_rack_neural\
             +plant_control+plant_power+plant_pump",
        ],
        true,
    );
    let id = hall.item("processor_schedule");
    let put = |m: &mut Machine| m.input.insert(id, 4);
    assert_eq!(hall.state.industry.with_machine(IN, put), Some(4));
    let nutrient = hall.state.industry.shop.fluid_id("nutrient").unwrap();
    // 进液口一次装 8 升，四台要两次。
    for _ in 0..2 {
        let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(nutrient, 8_000);
        assert_eq!(
            hall.state.industry.with_machine(WATER, fill),
            Some(Ok(8_000))
        );
        hall.run(30_000);
    }
    let view = hall.state.plant_view(TERMINAL).unwrap();
    let sources = hall.state.hall_compute();
    let &(_, units, slots) = sources.values().next().expect("交换机柜应有来源");
    // 一条四台的回路：每台 1+1 份算力、2 路调度。
    assert_eq!((units, slots), (8, 8), "{view:?}");
}
