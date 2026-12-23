//! 照一键图纸搭好一栋厂房，从进料口供料。

#![allow(dead_code)]

use crate::hall_kit::Hall;
use mw_factory_host::HALL_PRINTS;
use mw_machine::Machine;
use mw_world::{coord, BlockAccess, BlockPos, Chunk, ChunkPos, AIR};

const TERMINAL: BlockPos = BlockPos::new(0, 80, 0);

/// 照图纸搭好，每个能量口往墙外接一格线和一台电源；返回厂房和各进料口、出料口。
pub fn raise(id: &str) -> (Hall, Vec<BlockPos>, Vec<BlockPos>) {
    let print = HALL_PRINTS.iter().find(|p| p.id == id).unwrap();
    let mut hall = Hall::open(None);
    let far = print.last.into_iter().max().unwrap() / 16 + 1;
    for (x, z) in (-far..=far).flat_map(|x| (-far..=far).map(move |z| (x, z))) {
        for y in 4..9 {
            let empty = Chunk::filled(AIR);
            hall.world
                .insert_chunk(ChunkPos::new(coord(x), y, coord(z)), empty);
        }
    }
    hall.world.drain_events();
    hall.put(TERMINAL, print.terminal_block);
    let look = |p| hall.world.block(p);
    let plan = print.plan(&hall.reg, TERMINAL, 0, look).unwrap();
    for (at, block) in plan.gaps().collect::<Vec<_>>() {
        hall.world.set_block_with(at, block, &hall.reg);
    }
    let (mut ins, mut outs) = (Vec::new(), Vec::new());
    for (cell, name) in print.layout() {
        let at = TERMINAL.offset([0, 1, 2].map(|i| cell[i] - print.terminal[i]));
        match name {
            "port_item_in" => ins.push(at),
            "port_item_out" => outs.push(at),
            "port_energy_t5" => {
                let east = i32::from(cell[0] == print.last[0]);
                hall.put(at.offset([east, 0, east - 1]), "cable_t5");
                hall.put(at.offset([2 * east, 0, 2 * (east - 1)]), "creative_source");
            }
            _ => {}
        }
    }
    hall.run(20_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert!(view.formed, "{view:?}");
    (hall, ins, outs)
}

/// 每样料一个进料口，一次放不下就等它收走再放。
pub fn stock(hall: &mut Hall, ins: &[BlockPos], goods: &[(&str, u32)]) {
    let mut left: Vec<_> = goods.iter().map(|&(k, n)| (hall.item(k), n)).collect();
    for _ in 0..200 {
        for (&at, (item, n)) in ins.iter().zip(&mut left) {
            let some = (*n).min(16);
            let load = |m: &mut Machine| m.input.insert(*item, some);
            *n -= hall.state.industry.with_machine(at, load).unwrap();
        }
        if left.iter().all(|l| l.1 == 0) {
            return;
        }
        hall.run(500);
    }
    panic!("放不进去：{left:?}");
}
