//! 水泥大厂房照图纸搭好能开工：十二台设备都带上了配套柜，石灰岩进去，混凝土出来。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::{coord, BlockPos};

/// 图纸西北下角在世界里的位置。
const ORIGIN: [i32; 3] = [4, 1, 6];

fn at([x, y, z]: [i32; 3]) -> BlockPos {
    BlockPos::new(
        coord(ORIGIN[0] + x),
        coord(ORIGIN[1] + y),
        coord(ORIGIN[2] + z),
    )
}

#[test]
fn the_large_hall_print_runs() {
    let mut hall = Hall::open(None);
    let print = mw_factory_host::HALL_PRINTS
        .iter()
        .find(|p| p.id == "cement_hall")
        .unwrap();
    let layout = print.layout();
    for (&cell, name) in &layout {
        hall.put(at(cell), name);
    }
    let cells = |key: &str| {
        let hits = layout.iter().filter(|(_, name)| **name == key);
        hits.map(|(c, _)| *c).collect::<Vec<_>>()
    };
    for [x, y, z] in cells("port_energy_t5") {
        hall.put(at([x, y, z - 1]), "cable_t5");
        hall.put(at([x, y, z - 2]), "creative_source");
    }
    let terminal = at(print.terminal);
    hall.put(terminal, print.terminal_block);
    hall.flush();
    hall.run(5_000);
    // 进料口从北往南：石灰岩、黏土、煤、沙、碎石、炉渣。炉渣这次不给。
    let mut ins = cells("port_item_in");
    ins.sort_by_key(|c| c[2]);
    let goods = [
        ("limestone", 48),
        ("clay", 16),
        ("coal", 32),
        ("sand", 32),
        ("cobble", 32),
    ];
    for (cell, (key, n)) in ins.iter().zip(goods) {
        let item = hall.item(key);
        let load = |m: &mut Machine| m.input.insert(item, n);
        let done = hall.state.industry.with_machine(at(*cell), load);
        assert_eq!(done, Some(n), "{key}");
    }
    hall.run(600_000);
    let view = hall.state.plant_view(terminal).unwrap();
    assert_eq!((view.devices, view.busy), (12, 0), "{view:?}");
    let out = at(cells("port_item_out")[0]);
    assert!(hall.output(out, "concrete") >= 64, "{view:?}");
}
