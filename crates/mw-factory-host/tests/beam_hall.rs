//! 束流大厅端到端：束线接通的终端才开工，拆一段管道就停。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(2, 2, 2);
const IN: BlockPos = BlockPos::new(1, 2, 3);
const WATER: BlockPos = BlockPos::new(1, 2, 4);
const OUT: BlockPos = BlockPos::new(1, 2, 8);
const SOURCE: BlockPos = BlockPos::new(3, 2, 7);
const PIPE: BlockPos = BlockPos::new(3, 2, 4);

/// 离子注入终端在北头，束线往南：管道、加速腔、聚焦磁铁、质子源。
fn build(hall: &mut Hall) {
    hall.line_up(&["beam_implanter+plant_control+plant_power"]);
    hall.put(PIPE, "beam_pipe");
    hall.put(BlockPos::new(3, 2, 5), "beam_cavity");
    hall.put(BlockPos::new(3, 2, 6), "beam_quad");
    hall.put(SOURCE, "beam_source_proton");
    hall.put(BlockPos::new(5, 2, 7), "plant_pump");
    hall.put(BlockPos::new(2, 2, 6), "plant_power");
    let far = BlockPos::new(14, 7, 12);
    hall.shell(far, &["plant_wall"]);
    hall.put(IN, "port_item_in");
    hall.put(WATER, "port_fluid_in_t4");
    hall.put(OUT, "port_item_out");
    for y in [2, 4] {
        hall.put(BlockPos::new(far.x, y, 5), "port_energy_t7");
        hall.put(BlockPos::new(far.x + 1, y, 5), "cable_t7");
        hall.put(BlockPos::new(far.x + 2, y, 5), "creative_source");
    }
    hall.put(TERMINAL, "plant_terminal_beam");
    hall.flush();
    hall.run(3_000);
}

fn feed(hall: &mut Hall) {
    let wafers = hall.item("wafer_clean");
    let put = |m: &mut Machine| m.input.insert(wafers, 8);
    assert_eq!(hall.state.industry.with_machine(IN, put), Some(8));
    let water = hall
        .state
        .industry
        .shop
        .fluid_id("distilled_water")
        .unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(water, 4_000);
    assert_eq!(
        hall.state.industry.with_machine(WATER, fill),
        Some(Ok(4_000))
    );
}

fn doped(hall: &mut Hall) -> u32 {
    let id = hall.item("wafer_doped");
    let count = |m: &mut Machine| m.output.count(id);
    hall.state.industry.with_machine(OUT, count).unwrap()
}

#[test]
fn a_terminal_works_only_while_the_line_reaches_it() {
    let mut hall = Hall::open(None);
    build(&mut hall);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert!(view.formed && view.missing.is_empty(), "{view:?}");
    let beam = hall.state.beam_view(hall.at(SOURCE)).unwrap();
    assert_eq!(beam, vec![Ok(1000)]);

    hall.put(PIPE, "plant_wall");
    hall.flush();
    feed(&mut hall);
    hall.run(30_000);
    assert_eq!(doped(&mut hall), 0);

    hall.put(PIPE, "beam_pipe");
    hall.flush();
    hall.run(30_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(doped(&mut hall), 8, "{view:?}");
}
