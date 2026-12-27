//! 从钢水走到轴承钢：真空脱气、连铸钢坯、淬火回火。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

/// 放料放液、选配方并推进，再取走指定产物。
fn run(hall: &mut Hall, at: BlockPos, item: Option<(&str, u32)>, fluid: (&str, u32), out: &str) {
    let item = item.map(|(key, n)| (hall.item(key), n));
    let id = hall.state.industry.shop.fluid_id(fluid.0).unwrap();
    let product_item = hall.state.industry.shop.fluid_id(out);
    let made = product_item.is_none().then(|| hall.item(out));
    let recipe = hall
        .state
        .industry
        .shop
        .recipes_at(at)
        .into_iter()
        .find(|r| match made {
            Some(made) => r.outputs.iter().any(|s| s.0 == made),
            None => r
                .fluids
                .outputs
                .iter()
                .any(|&(f, _)| Some(f) == product_item),
        })
        .unwrap_or_else(|| panic!("没有出 {out} 的配方"));
    hall.state
        .industry
        .shop
        .set_recipe_choice(at, Some(recipe.id))
        .unwrap();
    let load = |m: &mut Machine| {
        m.tanks_in[0].write().unwrap().fill(id, fluid.1).unwrap();
        if let Some((item, n)) = item {
            assert_eq!(m.input.insert(item, n), n);
        }
    };
    hall.state.industry.with_machine(at, load).unwrap();
    hall.run(40_000);
}

fn made(hall: &mut Hall, at: BlockPos, key: &str) -> u32 {
    let item = hall.item(key);
    let take = |m: &mut Machine| m.output.extract(item, u32::MAX);
    hall.state.industry.with_machine(at, take).unwrap()
}

#[test]
fn molten_steel_becomes_bearing_steel() {
    let mut hall = Hall::open(None);
    hall.world.insert_chunk(
        mw_world::ChunkPos::new(0, 0, 0),
        mw_world::Chunk::filled(mw_world::AIR),
    );
    let (foundry, caster) = (BlockPos::new(2, 2, 0), BlockPos::new(4, 2, 0));
    hall.put(foundry, "foundry_controller_t3");
    hall.put(caster, "caster_t3");
    for x in 2..=4 {
        hall.put(BlockPos::new(x, 2, 1), "cable_t3");
    }
    let generator = BlockPos::new(2, 2, 2);
    hall.put(generator, "generator_rare_earth_t3");
    hall.run(2_000);
    assert!(hall.state.industry.add_fuel(generator, "coal", 64) > 0);

    run(
        &mut hall,
        foundry,
        None,
        ("molten_steel", 2_000),
        "degassed_steel",
    );
    assert_eq!(made(&mut hall, foundry, "refining_slag"), 1);
    let chromium = Some(("ingot_chromium", 1));
    run(
        &mut hall,
        caster,
        chromium,
        ("degassed_steel", 400),
        "bearing_billet",
    );
    assert_eq!(made(&mut hall, caster, "bearing_billet"), 4);
    let billet = Some(("bearing_billet", 4));
    run(
        &mut hall,
        foundry,
        billet,
        ("water", 1_000),
        "bearing_steel",
    );
    assert_eq!(made(&mut hall, foundry, "bearing_steel"), 4);
}
