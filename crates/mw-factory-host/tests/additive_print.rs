//! 照图纸建出来的增材车间能开工，粉尘工位不被热源停住。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::{hall_prints_of, HallPrint};
use mw_machine::Machine;
use mw_mod_plant::Stall;
use mw_world::{coord, BlockPos, Chunk, ChunkPos, AIR};

const TERMINAL: BlockPos = BlockPos::new(0, 80, 0);

/// 图纸上的一格在世界里的位置。
fn at(print: &HallPrint, [x, y, z]: [i32; 3]) -> BlockPos {
    let t = print.terminal;
    TERMINAL.offset([x - t[0], y - t[1], z - t[2]])
}

#[test]
fn the_printed_shop_makes_blades() {
    let print = hall_prints_of("base:plant_terminal_additive")
        .next()
        .unwrap()
        .1;
    let mut hall = Hall::open(None);
    for x in -2..=6 {
        for z in -2..=4 {
            for y in 4..9 {
                let pos = ChunkPos::new(coord(x), y, coord(z));
                hall.world.insert_chunk(pos, Chunk::filled(AIR));
            }
        }
    }
    hall.world.drain_events();
    hall.put(TERMINAL, print.terminal_block);
    let plan = print
        .plan(&hall.reg, TERMINAL, 0, |p| {
            mw_world::BlockAccess::block(&hall.world, p)
        })
        .unwrap();
    for (pos, block) in plan.gaps().collect::<Vec<_>>() {
        hall.world.set_block_with(pos, block, &hall.reg);
    }
    // 东墙接电口外面接上电缆和电源。
    let power: Vec<_> = print
        .fixtures
        .iter()
        .filter(|f| f.1 == "port_energy_t5")
        .collect();
    for &&(cell, _) in &power {
        let port = at(print, cell);
        hall.put(port.offset([1, 0, 0]), "cable_t5");
        // 一台创造电源出不了整间车间的电，接两台。
        hall.put(port.offset([2, 0, 0]), "creative_source");
        hall.put(port.offset([1, 1, 0]), "creative_source");
    }
    hall.flush();
    hall.run(3_000);
    let cells = |name: &str| -> Vec<BlockPos> {
        let named = print.fixtures.iter().filter(|f| f.1 == name);
        named.map(|f| at(print, f.0)).collect()
    };
    let items = [("superalloy_ingot", 48), ("titanium_sponge", 8)];
    for (pos, (key, n)) in cells("port_item_in").into_iter().zip(items) {
        let id = hall.item(key);
        let got = hall
            .state
            .industry
            .with_machine(pos, |m: &mut Machine| m.input.insert(id, n));
        assert_eq!(got, Some(n), "{key}");
    }
    let fluids = ["argon", "argon", "nitrogen"];
    for (pos, key) in cells("port_fluid_in_t4").into_iter().zip(fluids) {
        let id = hall.state.industry.shop.fluid_id(key).unwrap();
        let got = hall.state.industry.with_machine(pos, |m: &mut Machine| {
            m.tanks_in[0].write().unwrap().fill(id, 6_000)
        });
        assert_eq!(got, Some(Ok(6_000)), "{key}");
    }
    hall.run(600_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert!(view.formed, "{view:?}");
    assert_ne!(view.stall, Some(Stall::Spark), "{view:?}");
    let out = cells("port_item_out")[0];
    assert_eq!(hall.output(out, "turbine_blade"), 8, "{view:?}");
}
