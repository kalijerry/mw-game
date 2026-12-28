//! 水热长红晶（#5436 第四段）：水热釜靠着铸造厂控制器长得更快，长成的晶簇带着母液出釜。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::{Machine, SiteKind, SiteSpec};
use mw_power::SourceKind;
use mw_world::BlockPos;

/// 摆一座水热釜和一台铸造厂控制器（相距 `gap` 格），返回长一批要推进几次。
fn steps_to_grow(gap: i64) -> u32 {
    let mut hall = Hall::open(None);
    hall.world.insert_chunk(
        mw_world::ChunkPos::new(0, 0, 0),
        mw_world::Chunk::filled(mw_world::AIR),
    );
    let vessel = BlockPos::new(4, 2, 4);
    hall.put(vessel, "hydro_autoclave_t6");
    hall.put(BlockPos::new(4 + gap, 2, 4), "foundry_controller_t3");
    hall.put(BlockPos::new(4, 2, 5), "cable_t6");
    // 创造电源只到四档，六档机器另登记一个六档免费电源。
    let source = BlockPos::new(4, 2, 6);
    let spec = SiteSpec {
        tier: 6,
        width: 1,
        priority: 0,
        kind: SiteKind::Source {
            kind: SourceKind::Free,
            max_output: 7_290,
        },
    };
    let factory = &mut hall.state.industry.shop.factory;
    factory.set_site_terminals_for("test", &[(source, spec)]);
    hall.run(1_000);
    let factory = &mut hall.state.industry.shop.factory;
    let power = factory.power.site_source(source).unwrap();
    factory.plant.grid_mut().set_free_output(power, 7_290);
    hall.run(2_000);

    let nutrient = hall.item("ruby_nutrient");
    let seed = hall.item("ruby_seed");
    let cluster = hall.item("ruby_cluster");
    let shop = &hall.state.industry.shop;
    let liquor = shop.fluid_id("mineral_liquor").unwrap();
    let shop = &mut hall.state.industry.shop;
    let recipe = shop.recipes_at(vessel).remove(0).id;
    shop.set_recipe_choice(vessel, Some(recipe)).unwrap();
    let load = |m: &mut Machine| {
        let filled = m.tanks_in[0].write().unwrap().fill(liquor, 1_000);
        filled.unwrap();
        m.input.insert(nutrient, 4) + m.input.insert(seed, 1)
    };
    assert_eq!(hall.state.industry.with_machine(vessel, load), Some(5));
    for step in 1..1_000 {
        hall.run(500);
        let done = |m: &Machine| m.output.count(cluster);
        if hall.state.industry.read_machine(vessel, done) == Some(1) {
            let left = |m: &Machine| m.tanks_out[0].read().unwrap().amount();
            assert_eq!(
                hall.state.industry.read_machine(vessel, left),
                Some(1_000),
                "母液随晶簇一起出釜"
            );
            return step;
        }
    }
    panic!("晶簇没有长成");
}

#[test]
fn an_autoclave_beside_spare_heat_grows_faster() {
    let (beside, apart) = (steps_to_grow(1), steps_to_grow(2));
    assert!(beside < apart, "挨着 {beside} 步，隔开 {apart} 步");
}
