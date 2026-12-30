//! 热量互供和甲醇合成用的三节化工反应炉。

use crate::hall_kit::Hall;
use mw_world::BlockPos;

pub const REACTOR: BlockPos = BlockPos::new(8, 4, 8);

pub fn build(hall: &mut Hall) {
    for (offset, block) in [
        ([0, 0, 0], "chem_controller_t3"),
        ([0, 1, 0], "reaction_coil_t2"),
        ([0, -1, 0], "catalyst_bed"),
        ([-1, 0, 1], "port_supply"),
        ([0, 0, 1], "port_energy_t3"),
        ([0, 0, -1], "port_item_in"),
        ([1, 0, -1], "port_fluid_in_t3"),
        ([2, 0, -1], "port_fluid_in_t3"),
        ([1, 0, 1], "port_fluid_out_t3"),
        ([2, 0, 1], "port_fluid_out_t3"),
        ([4, 0, 0], "port_item_out"),
        ([0, 0, 2], "cable_t3"),
        ([0, 0, 3], "generator_rare_earth_t3"),
    ] {
        hall.put(REACTOR.offset(offset), block);
    }
    for x in 1..=3 {
        hall.put(REACTOR.offset([x, 0, 0]), "shell_t3");
        hall.put(REACTOR.offset([x, -1, 0]), "shell_t3");
    }
    hall.flush();
    assert!(hall.state.process.view_at(REACTOR).unwrap().formed);
    let generator = REACTOR.offset([0, 0, 3]);
    assert!(hall.state.industry.add_fuel(generator, "coal", 64) > 0);
}

pub fn fill(hall: &mut Hall, port: BlockPos, fluid: u32, ml: u32) {
    let filled = hall.state.industry.with_machine(port, |m| {
        m.tanks_in[0].write().unwrap().fill(fluid, ml).unwrap()
    });
    assert_eq!(filled, Some(ml));
}

pub fn give(hall: &mut Hall, port: BlockPos, item: u32) {
    let inserted = hall
        .state
        .industry
        .with_machine(port, |m| m.input.insert(item, 1));
    assert_eq!(inserted, Some(1));
}
