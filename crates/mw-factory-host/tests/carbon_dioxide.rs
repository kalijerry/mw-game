//! 变换气脱出的二氧化碳压成干冰，干冰把热铁锭急冷成硬铁锭。

mod fractionation_tower_kit;
mod hall_kit;
mod reactor_layout;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

/// 选出指定产物的配方。
fn choose(hall: &mut Hall, at: BlockPos, out: &str) {
    let fluid = hall.state.industry.shop.fluid_id(out);
    let item = fluid.is_none().then(|| hall.item(out));
    let recipe = hall
        .state
        .industry
        .shop
        .recipes_at(at)
        .into_iter()
        .find(|r| match item {
            Some(item) => r.outputs.iter().any(|s| s.0 == item),
            None => r.fluids.outputs.iter().any(|&(f, _)| Some(f) == fluid),
        })
        .unwrap_or_else(|| panic!("没有出 {out} 的配方"));
    let shop = &mut hall.state.industry.shop;
    shop.set_recipe_choice(at, Some(recipe.id)).unwrap();
}

#[test]
fn shifted_gas_carbon_quenches_iron() {
    let mut hall = Hall::open(None);
    hall.world.insert_chunk(
        mw_world::ChunkPos::new(0, 0, 0),
        mw_world::Chunk::filled(mw_world::AIR),
    );
    let (tower, chem) = (BlockPos::new(3, 2, 4), BlockPos::new(6, 2, 4));
    fractionation_tower_kit::build(&mut hall, tower, 3);
    hall.put(chem, "chem_controller_t3");
    for (offset, block) in reactor_layout::shell(3) {
        hall.put(chem.offset(offset), &block);
    }
    for x in 3..=6 {
        hall.put(BlockPos::new(x, 2, 6), "cable_t3");
    }
    let generator = BlockPos::new(3, 2, 7);
    hall.put(generator, "generator_rare_earth_t3");
    hall.run(2_000);
    assert!(hall.state.industry.add_fuel(generator, "coal", 64) > 0);

    choose(&mut hall, tower, "carbon_dioxide");
    let shifted = hall.state.industry.shop.fluid_id("shifted_gas").unwrap();
    let carbon = hall.state.industry.shop.fluid_id("carbon_dioxide").unwrap();
    let load = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(shifted, 4_000).unwrap();
    hall.state
        .industry
        .with_machine(tower.offset([1, 0, 0]), load)
        .unwrap();
    hall.run(40_000);
    let drain = |m: &mut Machine| {
        m.tanks_out.iter().any(|t| {
            let mut tank = t.write().unwrap();
            matches!(tank.drain(1_000), Some((f, _)) if f == carbon)
        })
    };
    assert!(hall
        .state
        .industry
        .with_machine(tower.offset([-1, 2, 0]), drain)
        .unwrap());

    let catalyst = hall.item("catalyst");
    let supply = chem.offset(reactor_layout::SUPPLY);
    let load = |m: &mut Machine| m.input.insert(catalyst, 1);
    assert_eq!(hall.state.industry.with_machine(supply, load), Some(1));
    let item_out = chem.offset(reactor_layout::ITEM_OUT);
    choose(&mut hall, chem, "dry_ice");
    let load = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(carbon, 1_000).unwrap();
    hall.state.industry.with_machine(chem, load).unwrap();
    hall.run(40_000);
    let ice = hall.item("dry_ice");
    let take = |m: &mut Machine| m.output.extract(ice, u32::MAX);
    assert_eq!(hall.state.industry.with_machine(item_out, take).unwrap(), 2);

    choose(&mut hall, chem, "hard_iron_ingot");
    let hot = hall.item("hot_iron_ingot");
    let load = |m: &mut Machine| {
        assert_eq!(m.input.insert(hot, 4), 4);
        assert_eq!(m.input.insert(ice, 1), 1);
    };
    hall.state.industry.with_machine(chem, load).unwrap();
    hall.run(40_000);
    let hard = hall.item("hard_iron_ingot");
    let take = |m: &mut Machine| m.output.extract(hard, u32::MAX);
    assert_eq!(hall.state.industry.with_machine(item_out, take).unwrap(), 4);
}
