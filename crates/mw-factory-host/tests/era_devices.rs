//! 时代入口设备在实际工厂里能开工，供电档位都不超过放行它的那个时代。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::{Machine, SiteKind, SiteSpec};
use mw_power::SourceKind;
use mw_world::BlockPos;

/// 在 `tier` 档电网上放下 `device`，投料投液，选出一件 `out` 的做法，推进后取出成品数。
fn run(device: &str, tier: u8, out: &str, items: &[(&str, u32)], fluid: (&str, u32)) -> u32 {
    let mut hall = Hall::open(None);
    hall.world.insert_chunk(
        mw_world::ChunkPos::new(0, 0, 0),
        mw_world::Chunk::filled(mw_world::AIR),
    );
    let spot = BlockPos::new(2, 2, 0);
    hall.put(spot, device);
    hall.put(BlockPos::new(2, 2, 1), &format!("cable_t{tier}"));
    // 电缆另一头接一个五档恒定电源。
    let source = BlockPos::new(2, 2, 2);
    hall.run(100);
    let spec = SiteSpec {
        tier,
        width: 1,
        priority: 0,
        kind: SiteKind::Source {
            kind: SourceKind::Free,
            max_output: 2_430,
        },
    };
    let factory = &mut hall.state.industry.shop.factory;
    factory.set_site_terminals_for("test", &[(source, spec)]);
    hall.run(1_000);
    let factory = &mut hall.state.industry.shop.factory;
    let i = factory.power.site_source(source).unwrap();
    factory.plant.grid_mut().set_free_output(i, 2_430);
    hall.run(1_000);
    let out = hall.item(out);
    let items: Vec<_> = items.iter().map(|&(k, n)| (hall.item(k), n)).collect();
    let liquid = hall.state.industry.shop.fluid_id(fluid.0).unwrap();
    let recipe = (hall.state.industry.shop.recipes_at(spot).into_iter())
        .find(|r| r.outputs.first().is_some_and(|o| o.0 == out))
        .expect("炉子上有这条做法");
    let shop = &mut hall.state.industry.shop;
    shop.set_recipe_choice(spot, Some(recipe.id)).unwrap();
    let load = |m: &mut Machine| {
        m.tanks_in[0]
            .write()
            .unwrap()
            .fill(liquid, fluid.1)
            .unwrap();
        for &(item, n) in &items {
            assert_eq!(m.input.insert(item, n), n);
        }
    };
    hall.state.industry.with_machine(spot, load).unwrap();
    hall.run(120_000);
    let take = |m: &mut Machine| m.output.extract(out, u32::MAX);
    hall.state.industry.with_machine(spot, take).unwrap()
}

#[test]
fn the_star_fuser_runs_on_the_same_power_as_the_foundry() {
    let parts = [("drive_t6", 1), ("rotor_ground", 1), ("gear_platinum", 2)];
    let made = run(
        "star_fuser_t7",
        3,
        "drive_t7",
        &parts,
        ("molten_platinum", 200),
    );
    assert!(made >= 1, "没有出件");
}

#[test]
fn the_tungsten_reducer_runs_on_a_tier_five_line() {
    let parts = [("tungsten_oxide", 2)];
    let made = run(
        "tungsten_reducer_t5",
        5,
        "powder_tungsten",
        &parts,
        ("hydrogen", 1500),
    );
    assert!(made >= 2, "没有出件");
}
