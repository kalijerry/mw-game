//! 催化裂化的催化剂循环：新剂预热成热剂，反应后积炭，烧焦再生时折损八分之一。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

/// 放料、选出指定产物的配方并推进一段时间。
fn run(hall: &mut Hall, at: BlockPos, input: (&str, u32), fluid: Option<(&str, u32)>, out: &str) {
    let item = hall.item(input.0);
    let product = hall.item(out);
    let recipe = hall
        .state
        .industry
        .shop
        .recipes_at(at)
        .into_iter()
        .find(|r| r.inputs.iter().any(|s| s.0 == item) && r.outputs.iter().any(|s| s.0 == product))
        .unwrap_or_else(|| panic!("没有出 {out} 的配方"));
    hall.state
        .industry
        .shop
        .set_recipe_choice(at, Some(recipe.id))
        .unwrap();
    let fluid = fluid.map(|(key, ml)| (hall.state.industry.shop.fluid_id(key).unwrap(), ml));
    let load = |m: &mut Machine| {
        if let Some((id, ml)) = fluid {
            m.tanks_in[0].write().unwrap().fill(id, ml).unwrap();
        }
        m.input.insert(item, input.1)
    };
    assert_eq!(hall.state.industry.with_machine(at, load), Some(input.1));
    hall.run(30_000);
}

fn made(hall: &mut Hall, at: BlockPos, key: &str) -> u32 {
    let item = hall.item(key);
    let take = |m: &mut Machine| m.output.extract(item, u32::MAX);
    hall.state.industry.with_machine(at, take).unwrap()
}

#[test]
fn the_catalyst_goes_round_and_wears_down() {
    let mut hall = Hall::open(None);
    hall.world.insert_chunk(
        mw_world::ChunkPos::new(0, 0, 0),
        mw_world::Chunk::filled(mw_world::AIR),
    );
    let (regen, reactor) = (BlockPos::new(2, 2, 0), BlockPos::new(4, 2, 0));
    hall.put(regen, "foundry_controller_t3");
    hall.put(reactor, "chem_controller_t3");
    for x in 2..=4 {
        hall.put(BlockPos::new(x, 2, 1), "cable_t3");
    }
    let generator = BlockPos::new(2, 2, 2);
    hall.put(generator, "generator_rare_earth_t3");
    hall.run(2_000);
    assert!(hall.state.industry.add_fuel(generator, "coal", 64) > 0);

    let hot = "hot_cracking_catalyst";
    let coked = "coked_cracking_catalyst";
    run(&mut hall, regen, ("cracking_catalyst", 1), None, hot);
    assert_eq!(made(&mut hall, regen, hot), 1);
    let feed = Some(("wax_oil", 1_000));
    run(&mut hall, reactor, (hot, 1), feed, coked);
    assert_eq!(made(&mut hall, reactor, coked), 1);
    let air = Some(("oxygen", 2_000));
    run(&mut hall, regen, (coked, 8), air, hot);
    assert_eq!(made(&mut hall, regen, hot), 7);
}
