//! 内装机器人班组：坞挨着充电换具架快四分之一；三种坞按工时一比三比二摆才不空等。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::{Machine, SiteKind, SiteSpec};
use mw_power::SourceKind;
use mw_world::BlockPos;

/// 在 `at` 登记一个六档免费电源。
fn free_power(hall: &mut Hall, at: BlockPos) {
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
    factory.set_site_terminals_for("test", &[(at, spec)]);
    hall.state.advance(1_000).unwrap();
    let factory = &mut hall.state.industry.shop.factory;
    let i = factory.power.site_source(at).unwrap();
    factory.plant.grid_mut().set_free_output(i, 7_290);
}

/// 摆一座搬运坞，换具架放在主机位正前方第 `gap` 格，返回配一盘通用料所需的推进次数。
fn steps_to_haul(gap: i64) -> u32 {
    let mut hall = Hall::open(None);
    let dock = BlockPos::new(8, 2, 8);
    hall.put(dock, "stw_haul_dock");
    hall.put(BlockPos::new(8, 2, 8 - gap), "stw_tool_rack");
    hall.put(BlockPos::new(8, 1, 8), "cable_t6");
    hall.flush();
    free_power(&mut hall, BlockPos::new(8, 0, 8));
    hall.run(2_000);

    let kit = hall.item("general_kit");
    let recipe = hall
        .state
        .industry
        .shop
        .recipes_at(dock)
        .into_iter()
        .find(|r| r.outputs.iter().any(|s| s.0 == kit))
        .expect("搬运坞能配通用料盘");
    let parts: Vec<_> = recipe.inputs.clone();
    let shop = &mut hall.state.industry.shop;
    shop.set_recipe_choice(dock, Some(recipe.id)).unwrap();
    let load = |m: &mut Machine| {
        for (item, count) in &parts {
            m.input.insert(*item, *count);
        }
    };
    hall.state.industry.with_machine(dock, load).unwrap();
    for step in 1..100 {
        hall.run(500);
        let done = |m: &Machine| m.output.count(kit);
        if hall.state.industry.read_machine(dock, done) == Some(1) {
            return step;
        }
    }
    panic!("料盘没有配完");
}

#[test]
fn a_dock_beside_the_tool_rack_works_faster() {
    let (beside, apart) = (steps_to_haul(1), steps_to_haul(2));
    assert!(beside < apart, "挨着 {beside} 步，隔开 {apart} 步");
}
