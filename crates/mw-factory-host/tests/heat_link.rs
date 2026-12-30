//! 热量互供：反应器挨着铸造厂控制器时裂化更快，隔开一格就照原工时。

mod hall_kit;
mod reactor_port_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::{BlockPos, Coord};
use reactor_port_kit::REACTOR;

/// 摆一台反应器和一台炉子（相距 `gap` 格），返回出料口收到积炭剂所需的推进次数。
fn steps_to_crack(gap: Coord) -> u32 {
    let mut hall = Hall::open(None);
    // 炉膛朝东延伸，热源在控制器西侧，避开外壳和端口。
    let regenerator = BlockPos::new(REACTOR.x - gap, REACTOR.y, REACTOR.z);
    hall.put(regenerator, "foundry_controller_t3");
    reactor_port_kit::build(&mut hall);
    assert_eq!(
        hall.state
            .industry
            .read_machine(REACTOR, Machine::heat_linked),
        Some(gap == 1)
    );

    let hot = hall.item("hot_cracking_catalyst");
    let coked = hall.item("coked_cracking_catalyst");
    let catalyst = hall.item("catalyst");
    let wax = hall.state.industry.shop.fluid_id("wax_oil").unwrap();
    let recipe = hall
        .state
        .industry
        .shop
        .recipes_at(REACTOR)
        .into_iter()
        .find(|r| r.inputs.contains(&(hot, 1)) && r.outputs.iter().any(|s| s.0 == coked))
        .expect("反应器能做催化裂化");
    hall.state
        .industry
        .shop
        .set_recipe_choice(REACTOR, Some(recipe.id))
        .unwrap();
    reactor_port_kit::fill(&mut hall, REACTOR.offset([1, 0, -1]), wax, 1_000);
    reactor_port_kit::give(&mut hall, REACTOR.offset([0, 0, -1]), hot);
    reactor_port_kit::give(&mut hall, REACTOR.offset([-1, 0, 1]), catalyst);

    let outlet = REACTOR.offset([4, 0, 0]);
    for step in 1..100 {
        hall.run(500);
        if hall.output(outlet, "coked_cracking_catalyst") == 1 {
            return step;
        }
    }
    panic!("裂化没有做完");
}

#[test]
fn a_reactor_beside_the_regenerator_cracks_faster() {
    let (beside, apart) = (steps_to_crack(1), steps_to_crack(2));
    // 8 秒工时借热后为 6 秒，两边有相同的口位搬运和轮询周期。
    assert_eq!(apart, beside + 4, "挨着 {beside} 步，隔开 {apart} 步");
}

/// 摆一台精炼炉和一台 `source`（相距 `gap` 格），返回真空脱气所需的推进次数。
fn steps_to_degas(source: &str, gap: i64) -> u32 {
    let mut hall = Hall::open(None);
    hall.world.insert_chunk(
        mw_world::ChunkPos::new(0, 0, 0),
        mw_world::Chunk::filled(mw_world::AIR),
    );
    let refiner = BlockPos::new(2, 2, 0);
    hall.put(refiner, "foundry_controller_t3");
    hall.put(BlockPos::new(2 + gap, 2, 0), source);
    hall.put(BlockPos::new(2, 2, 1), "cable_t3");
    let generator = BlockPos::new(2, 2, 2);
    hall.put(generator, "generator_rare_earth_t3");
    hall.run(2_000);
    assert!(hall.state.industry.add_fuel(generator, "coal", 64) > 0);

    let slag = hall.item("refining_slag");
    let steel = hall.state.industry.shop.fluid_id("molten_steel").unwrap();
    let recipe = hall
        .state
        .industry
        .shop
        .recipes_at(refiner)
        .into_iter()
        .find(|r| r.outputs.iter().any(|s| s.0 == slag))
        .expect("铸造炉能做真空脱气");
    let shop = &mut hall.state.industry.shop;
    shop.set_recipe_choice(refiner, Some(recipe.id)).unwrap();
    let load = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(steel, 2_000).unwrap();
    hall.state.industry.with_machine(refiner, load).unwrap();
    for step in 1..200 {
        hall.run(500);
        let done = |m: &Machine| m.output.count(slag);
        if hall.state.industry.read_machine(refiner, done) == Some(1) {
            return step;
        }
    }
    panic!("脱气没有做完");
}

#[test]
fn a_refiner_beside_the_converter_degasses_faster() {
    let beside = steps_to_degas("steel_converter", 1);
    let apart = steps_to_degas("steel_converter", 2);
    assert!(beside < apart, "挨着 {beside} 步，隔开 {apart} 步");
    // 两台精炼炉并排没有刚出钢的热可借。
    assert_eq!(steps_to_degas("foundry_controller_t3", 1), apart);
}
