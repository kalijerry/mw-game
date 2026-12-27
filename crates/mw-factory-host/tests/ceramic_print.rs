//! 陶瓷车间按图纸搭起来，制粉离窑炉和磨床够远。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::HALL_PRINTS;
use mw_mod_plant::Stall;
use mw_world::{coord, BlockPos, Chunk, ChunkPos, AIR};

const TERMINAL: BlockPos = BlockPos::new(0, 80, 0);

#[test]
fn a_printed_ceramics_hall_is_clear_of_sparks() {
    let print = HALL_PRINTS.iter().find(|p| p.id == "ceramic_shop").unwrap();
    let mut hall = Hall::open(None);
    let far = print.last.into_iter().max().unwrap() / 16 + 1;
    for x in -far..=far {
        for z in -far..=far {
            for y in 4..9 {
                hall.world
                    .insert_chunk(ChunkPos::new(coord(x), y, coord(z)), Chunk::filled(AIR));
            }
        }
    }
    hall.world.drain_events();
    hall.put(TERMINAL, print.terminal_block);
    let look = |p| mw_world::BlockAccess::block(&hall.world, p);
    let plan = print.plan(&hall.reg, TERMINAL, 0, look).unwrap();
    assert_eq!(plan.blocked, 0);
    for (at, block) in plan.gaps().collect::<Vec<_>>() {
        hall.world.set_block_with(at, block, &hall.reg);
    }
    hall.run(3_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert!(view.formed, "{view:?}");
    assert_ne!(view.stall, Some(Stall::Spark), "{view:?}");
}
