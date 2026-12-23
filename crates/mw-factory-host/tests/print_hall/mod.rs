//! 照一键图纸搭好一栋厂房，从进料口供料。

#![allow(dead_code)]

use crate::hall_kit::Hall;
use mw_factory_host::{HallPrint, HALL_PRINTS};
use mw_machine::Machine;
use mw_world::{coord, BlockAccess, BlockPos, Chunk, ChunkPos, AIR};

pub const TERMINAL: BlockPos = BlockPos::new(0, 80, 0);

/// 图纸上名字以 `kind` 开头的格子在世界里的位置，按图纸顺序。
pub fn cells(id: &str, kind: &str) -> Vec<BlockPos> {
    let print = HALL_PRINTS.iter().find(|p| p.id == id).unwrap();
    let layout = print.layout().into_iter();
    let found = layout.filter(|(_, name)| name.starts_with(kind));
    found.map(|(cell, _)| world_of(print, cell)).collect()
}

fn world_of(print: &HallPrint, cell: [i32; 3]) -> BlockPos {
    TERMINAL.offset([0, 1, 2].map(|i| cell[i] - print.terminal[i]))
}

/// 外墙上的一格朝哪边是厂外。
fn outward(print: &HallPrint, [x, _, z]: [i32; 3]) -> [i32; 3] {
    // 脚本画的图纸四周多留一格，外墙从 1 起。
    match (x, z) {
        (0, _) => [-1, 0, 0],
        (x, _) if x == print.last[0] => [1, 0, 0],
        (_, 0 | 1) => [0, 0, -1],
        _ => [0, 0, 1],
    }
}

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
        let at = world_of(print, cell);
        match name {
            "port_item_in" => ins.push(at),
            "port_item_out" => outs.push(at),
            _ if name.starts_with("port_energy_") => {
                let out = outward(print, cell);
                let cable = name.replace("port_energy", "cable");
                hall.put(at.offset(out), &cable);
                hall.put(at.offset(out.map(|v| 2 * v)), "creative_source");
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
