//! 取出来却没送走的货要回到原处：机器的成品退回成品格，不进原料格，也不消失。

mod kit;

use mw_factory_host::FactoryState;
use mw_machine::FaceMode;
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};

#[test]
fn an_unpowered_driver_leaves_the_product_in_the_machine() {
    for only_out in [false, true] {
        let reg = kit::registry();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        let mut chests = Containers::new(&reg, 64);
        let at = |x| BlockPos::new(x, 1, 1);
        for (pos, name) in [
            (at(0), "crusher"),
            (at(1), "pipe_extractor"),
            (at(2), "pipe_t0"),
            (at(3), "chest"),
            (BlockPos::new(1, 2, 1), "small_driver"),
        ] {
            world.set_block(pos, reg.lookup(&format!("base:{name}")).unwrap());
        }
        let events = world.drain_events();
        state.on_events(&world, &events, &mut chests);
        state.conduits.set_arrow(&world, at(2), at(3));
        state.on_events(&world, &[], &mut chests);
        assert_eq!(state.industry.pipes().run_count(), 1);
        let dust = state.industry.items().id("copper_dust").unwrap().0;
        state.industry.with_machine(at(0), |m| {
            m.output.insert(dust, 8);
            if only_out {
                (0..6).for_each(|side| m.set_face_mode(side, FaceMode::Out));
            }
        });
        for _ in 0..20 {
            state.advance(1_000).unwrap();
        }
        let stock = state
            .industry
            .with_machine(at(0), |m| (m.input.count(dust), m.output.count(dust)));
        assert_eq!(stock, Some((0, 8)), "只出不进：{only_out}");
    }
}
