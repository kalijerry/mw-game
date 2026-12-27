//! 合成气补氢合成甲醇：两个进液罐各进一种。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

#[test]
fn syngas_and_hydrogen_become_methanol() {
    let mut hall = Hall::open(None);
    hall.world.insert_chunk(
        mw_world::ChunkPos::new(0, 0, 0),
        mw_world::Chunk::filled(mw_world::AIR),
    );
    let at = BlockPos::new(2, 2, 0);
    hall.put(at, "chem_controller_t3");
    hall.put(BlockPos::new(2, 2, 1), "cable_t3");
    let generator = BlockPos::new(2, 2, 2);
    hall.put(generator, "generator_rare_earth_t3");
    hall.run(2_000);
    assert!(hall.state.industry.add_fuel(generator, "coal", 64) > 0);

    let shop = &hall.state.industry.shop;
    let [syngas, hydrogen, methanol] =
        ["syngas", "hydrogen", "methanol"].map(|key| shop.fluid_id(key).unwrap());
    let recipe = shop
        .recipes_at(at)
        .into_iter()
        .find(|r| r.fluids.outputs.iter().any(|&(f, _)| f == methanol))
        .expect("化工控制器能合成甲醇");
    hall.state
        .industry
        .shop
        .set_recipe_choice(at, Some(recipe.id))
        .unwrap();
    let catalyst = hall.item("catalyst");
    let load = |m: &mut Machine| {
        m.tanks_in[0].write().unwrap().fill(syngas, 3_000).unwrap();
        m.tanks_in[1]
            .write()
            .unwrap()
            .fill(hydrogen, 1_000)
            .unwrap();
        m.input.insert(catalyst, 1)
    };
    assert_eq!(hall.state.industry.with_machine(at, load), Some(1));
    hall.run(30_000);
    let held = |m: &Machine| {
        m.tanks_out[0]
            .read()
            .unwrap()
            .contents()
            .map(|c| (c.0, c.1))
    };
    let out = hall.state.industry.read_machine(at, held).unwrap();
    assert_eq!(out, Some((methanol, 1_000)));
}
