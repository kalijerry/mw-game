//! 热量互供：反应器挨着铸造厂控制器时裂化更快，隔开一格就照原工时。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

/// 摆一台反应器和一台炉子（相距 `gap` 格），返回裂化出积炭剂所需的推进次数。
fn steps_to_crack(gap: i64) -> u32 {
    let mut hall = Hall::open(None);
    hall.world.insert_chunk(
        mw_world::ChunkPos::new(0, 0, 0),
        mw_world::Chunk::filled(mw_world::AIR),
    );
    let reactor = BlockPos::new(2, 2, 0);
    hall.put(reactor, "chem_controller_t3");
    hall.put(BlockPos::new(2 + gap, 2, 0), "foundry_controller_t3");
    hall.put(BlockPos::new(2, 2, 1), "cable_t3");
    let generator = BlockPos::new(2, 2, 2);
    hall.put(generator, "generator_rare_earth_t3");
    hall.run(2_000);
    assert!(hall.state.industry.add_fuel(generator, "coal", 64) > 0);

    let hot = hall.item("hot_cracking_catalyst");
    let coked = hall.item("coked_cracking_catalyst");
    let wax = hall.state.industry.shop.fluid_id("wax_oil").unwrap();
    let recipe = hall
        .state
        .industry
        .shop
        .recipes_at(reactor)
        .into_iter()
        .find(|r| r.inputs.iter().any(|s| *s == (hot, 1)) && r.outputs.iter().any(|s| s.0 == coked))
        .expect("反应器能做催化裂化");
    hall.state
        .industry
        .shop
        .set_recipe_choice(reactor, Some(recipe.id))
        .unwrap();
    let load = |m: &mut Machine| {
        m.tanks_in[0].write().unwrap().fill(wax, 1_000).unwrap();
        m.input.insert(hot, 1)
    };
    assert_eq!(hall.state.industry.with_machine(reactor, load), Some(1));
    for step in 1..100 {
        hall.run(500);
        let done = |m: &Machine| m.output.count(coked);
        if hall.state.industry.read_machine(reactor, done) == Some(1) {
            return step;
        }
    }
    panic!("裂化没有做完");
}

#[test]
fn a_reactor_beside_the_regenerator_cracks_faster() {
    let (beside, apart) = (steps_to_crack(1), steps_to_crack(2));
    assert!(beside < apart, "挨着 {beside} 步，隔开 {apart} 步");
}
