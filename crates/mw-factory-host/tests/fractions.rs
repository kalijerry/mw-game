//! 减压塔出润滑基础油，基础油调润滑脂。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

#[test]
fn vacuum_tower_lube_becomes_grease() {
    let mut hall = Hall::open(None);
    hall.world.insert_chunk(
        mw_world::ChunkPos::new(0, 0, 0),
        mw_world::Chunk::filled(mw_world::AIR),
    );
    let (tower, mixer) = (BlockPos::new(2, 2, 0), BlockPos::new(4, 2, 0));
    hall.put(tower, "refinery_vacuum_tower_t4");
    hall.put(mixer, "mixer_t4");
    for x in 2..=4 {
        hall.put(BlockPos::new(x, 2, 1), "cable_t4");
    }
    hall.put(BlockPos::new(2, 2, 2), "creative_source");
    hall.run(2_000);

    let fluid = |hall: &Hall, key: &str| hall.state.industry.shop.fluid_id(key).unwrap();
    let residue = fluid(&hall, "residue_k3");
    let lube = fluid(&hall, "lube_base");
    let recipe = hall
        .state
        .industry
        .shop
        .recipes_at(tower)
        .into_iter()
        .find(|r| r.fluids.inputs.iter().any(|&(f, _)| f == residue))
        .expect("减压塔吃三号渣油");
    let shop = &mut hall.state.industry.shop;
    shop.set_recipe_choice(tower, Some(recipe.id)).unwrap();
    let load = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(residue, 1_000).unwrap();
    hall.state.industry.with_machine(tower, load).unwrap();
    hall.run(40_000);
    let drain = |m: &mut Machine| {
        m.tanks_out.iter().any(|t| {
            let mut tank = t.write().unwrap();
            matches!(tank.drain(1_000), Some((f, _)) if f == lube)
        })
    };
    assert!(hall.state.industry.with_machine(tower, drain).unwrap());

    let grease = hall.item("lubricating_grease");
    let recipe = hall
        .state
        .industry
        .shop
        .recipes_at(mixer)
        .into_iter()
        .find(|r| r.fluids.inputs.iter().any(|&(f, _)| f == lube))
        .expect("基础油能调脂");
    let shop = &mut hall.state.industry.shop;
    shop.set_recipe_choice(mixer, Some(recipe.id)).unwrap();
    let clay = hall.item("clay");
    let load = |m: &mut Machine| {
        m.tanks_in[0].write().unwrap().fill(lube, 250).unwrap();
        assert_eq!(m.input.insert(clay, 1), 1);
    };
    hall.state.industry.with_machine(mixer, load).unwrap();
    hall.run(40_000);
    let take = |m: &mut Machine| m.output.extract(grease, u32::MAX);
    assert_eq!(hall.state.industry.with_machine(mixer, take).unwrap(), 4);
}
