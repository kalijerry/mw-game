//! 旧厂换代工位：比旧工位快，但要挨着自己那一种配套组件。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_mod_plant::{Module, Stall};
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(2, 2, 2);
const IRON: BlockPos = BlockPos::new(1, 2, 3);
const OXYGEN: BlockPos = BlockPos::new(1, 2, 5);

/// 只摆一座换代转炉和它的组件的钢铁厂房。
fn open(row: &str) -> (Hall, [BlockPos; 2]) {
    let mut hall = Hall::open(None);
    let far = hall.line_up(&[row]).offset([2, 1, 2]);
    hall.shell(far, &["plant_siding", "plant_truss"]);
    let outlets = [3, 5].map(|z| BlockPos::new(far.x, 2, z));
    for at in outlets {
        hall.put(at, "port_fluid_out_t1");
    }
    hall.put(BlockPos::new(3, far.y, 4), "plant_exhaust");
    hall.put(IRON, "port_fluid_in_t1");
    hall.put(OXYGEN, "port_fluid_in_t1");
    hall.put(BlockPos::new(far.x, 2, 4), "port_energy_t5");
    hall.put(BlockPos::new(far.x + 1, 2, 4), "cable_t5");
    hall.put(BlockPos::new(far.x + 2, 2, 4), "creative_source");
    hall.put(TERMINAL, "plant_terminal_steel");
    hall.flush();
    (hall, outlets)
}

fn pour(hall: &mut Hall, at: BlockPos, key: &str, ml: u32) {
    let fluid = hall.state.industry.shop.fluid_id(key).unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(fluid, ml);
    hall.state.industry.with_machine(at, fill).unwrap().unwrap();
}

#[test]
fn a_fast_converter_runs_only_beside_the_air_station() {
    let (mut bare, _) = open("retrofit_converter_fast+plant_control+plant_power");
    bare.run(2_000);
    let stall = bare.state.plant_view(TERMINAL).unwrap().stall;
    let air = Module::Stage("retrofit_air_station");
    let view = bare.state.plant_view(TERMINAL).unwrap();
    assert_eq!(stall, Some(Stall::Module(air)), "{view:?}");

    let (mut hall, outlets) =
        open("retrofit_converter_fast+retrofit_air_station+plant_control+plant_power");
    hall.run(500);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(view.stall, Some(Stall::Trial), "{view:?}");
    pour(&mut hall, IRON, "molten_iron", 600);
    pour(&mut hall, OXYGEN, "oxygen", 300);
    // 试产两分钟，一批 4.8 秒。
    hall.run(140_000);
    assert_eq!(poured(&hall, outlets), 600);
}

/// 两个出液口里一共收到多少毫升钢水。
fn poured(hall: &Hall, outlets: [BlockPos; 2]) -> u32 {
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert!(matches!(view.stall, Some(Stall::Input(_))), "{view:?}");
    let read = |at: BlockPos| {
        let tank = |m: &Machine| m.tanks_out[0].read().unwrap().contents();
        let held = hall.state.industry.read_machine(at, tank).flatten();
        held.map_or(0, |(_, ml)| ml)
    };
    outlets.into_iter().map(read).sum()
}

#[test]
fn a_heat_recovering_caster_sends_steam_out() {
    let (mut hall, outlets) = open("retrofit_heat_steel+plant_control+plant_power");
    let out = BlockPos::new(outlets[0].x, 2, 6);
    hall.put(out, "port_item_out");
    hall.run(500);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(view.stall, Some(Stall::Trial), "{view:?}");
    pour(&mut hall, IRON, "molten_steel", 300);
    pour(&mut hall, OXYGEN, "water", 300);
    hall.run(140_000);
    let steam = hall.state.industry.shop.fluid_id("steam").unwrap();
    let read = |at: BlockPos| {
        let tank = |m: &Machine| m.tanks_out[0].read().unwrap().contents();
        let held = hall.state.industry.read_machine(at, tank).flatten();
        held.filter(|h| h.0 == steam).map_or(0, |(_, ml)| ml)
    };
    assert_eq!(outlets.into_iter().map(read).sum::<u32>(), 300);
    assert_eq!(hall.output(out, "ingot_steel"), 3);
}

#[test]
fn recovered_steam_reaches_the_corridor_through_an_ordinary_pipe() {
    let (mut hall, outlets) = open("retrofit_heat_steel+plant_control+plant_power");
    // 蒸汽从哪个出液口出来都行，两个口都接上。
    let inlets = outlets.map(|at| {
        hall.put(at.offset([1, 0, 0]), "fluid_pipe_t2");
        hall.put(at.offset([2, 0, 0]), "park_inlet");
        at.offset([2, 0, 0])
    });
    hall.put(BlockPos::new(outlets[0].x, 2, 6), "port_item_out");
    hall.run(500);
    pour(&mut hall, IRON, "molten_steel", 300);
    pour(&mut hall, OXYGEN, "water", 300);
    hall.run(160_000);
    let steam = hall.state.industry.shop.fluid_id("steam").unwrap();
    let held = |at: BlockPos| {
        let tank = |m: &Machine| m.tanks_in[0].read().unwrap().contents();
        let found = hall.state.industry.read_machine(at, tank).flatten();
        found.filter(|h| h.0 == steam).map_or(0, |(_, ml)| ml)
    };
    assert_eq!(inlets.into_iter().map(held).sum::<u32>(), 300);
}
