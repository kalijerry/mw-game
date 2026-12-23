//! 底座熔炉归沙盒所有（不登记为工业机器），工业机器如压机登记到工业侧；
//! 工作台右键开合成窗口的测试在 `client/glue/tests/hosted/stations.rs`。
#[cfg(feature = "factory")]
mod bare;
use mw_play::Furnaces;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};

#[test]
fn a_placed_furnace_is_owned_by_base_not_industry() {
    let reg = mw_play::default_blocks().unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let at = BlockPos::new(1, 1, 1);
    world.set_block(at, reg.lookup("base:furnace").unwrap());
    let events = world.drain_events();
    let mut furnaces = Furnaces::new(&reg);
    furnaces.on_events(&world, &events);
    assert!(
        furnaces.furnace_at(&world, at).is_some(),
        "底座应接管 base:furnace"
    );
    #[cfg(feature = "factory")]
    {
        let mut ind = mw_play::Industry::new(&reg).unwrap();
        ind.apply(&world, &events);
        assert!(!ind.is_machine(at), "base:furnace 不应再登记为工业机器");
    }
}

#[cfg(feature = "factory")]
#[test]
fn a_placed_press_is_registered_as_a_machine() {
    let (ind, at) = bare::placed(&["press"]);
    assert!(ind.is_machine(at[0]), "压机没有登记到工业侧");
}
