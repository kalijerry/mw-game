//! 催化裂化的催化剂循环：新剂预热成热剂，反应后积炭，烧焦再生时折损八分之一。

mod hall_kit;
mod reactor_port_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_mod_machine::PROCESS_PERIOD_MS;
use mw_world::BlockPos;
use reactor_port_kit::REACTOR;

fn choose(hall: &mut Hall, at: BlockPos, input: (u32, u32), output: (u32, u32)) {
    let shop = &mut hall.state.industry.shop;
    let recipe = shop
        .recipes_at(at)
        .into_iter()
        .find(|r| r.inputs.contains(&input) && r.outputs.contains(&output))
        .expect("设备能做指定的催化工序");
    shop.set_recipe_choice(at, Some(recipe.id)).unwrap();
}

fn load(hall: &mut Hall, at: BlockPos, item: u32, count: u32) {
    let inserted = hall
        .state
        .industry
        .with_machine(at, |machine| machine.input.insert(item, count));
    assert_eq!(inserted, Some(count));
}

fn take(hall: &mut Hall, at: BlockPos, item: u32) -> u32 {
    hall.state
        .industry
        .with_machine(at, |machine| machine.output.extract(item, u32::MAX))
        .unwrap()
}

#[test]
fn the_catalyst_goes_round_and_wears_down() {
    let mut hall = Hall::open(None);
    // 再生炉和控制器仍隔一格，沿反应炉夹具的供电电缆分一路。
    let regen = REACTOR.offset([-2, 0, 0]);
    hall.put(regen, "foundry_controller_t3");
    for offset in [[-2, 0, 1], [-2, 0, 2], [-1, 0, 2]] {
        hall.put(REACTOR.offset(offset), "cable_t3");
    }
    reactor_port_kit::build(&mut hall);
    assert_eq!(
        hall.state
            .industry
            .read_machine(REACTOR, Machine::heat_linked),
        Some(false)
    );

    let [fresh, hot, coked, catalyst] = [
        "cracking_catalyst",
        "hot_cracking_catalyst",
        "coked_cracking_catalyst",
        "catalyst",
    ]
    .map(|key| hall.item(key));
    let [wax, vapor, oxygen, exhaust] = ["wax_oil", "cat_vapor", "oxygen", "exhaust_gas"]
        .map(|key| hall.state.industry.shop.fluid_id(key).unwrap());

    choose(&mut hall, regen, (fresh, 1), (hot, 1));
    load(&mut hall, regen, fresh, 8);
    // 预热每批 8 秒，留出开批调度时间。
    hall.run(8 * 8_000 + 500);
    let hot_count = take(&mut hall, regen, hot);
    assert_eq!(hot_count, 8);

    // 普通裂化每批用 1 份热剂，深度裂化的投入和积炭产出都是 2 份。
    choose(&mut hall, REACTOR, (hot, 1), (coked, 1));
    let supply = REACTOR.offset([-1, 0, 1]);
    reactor_port_kit::give(&mut hall, supply, catalyst);
    hall.run(2 * PROCESS_PERIOD_MS);
    assert_eq!(hall.state.process.view_at(REACTOR).unwrap().supply_buf, 1);

    let item_in = REACTOR.offset([0, 0, -1]);
    let item_out = REACTOR.offset([4, 0, 0]);
    let fluid_in = REACTOR.offset([1, 0, -1]);
    let fluid_out = REACTOR.offset([1, 0, 1]);
    let mut coked_count = 0;
    for batch in 0..hot_count {
        reactor_port_kit::give(&mut hall, item_in, hot);
        reactor_port_kit::fill(&mut hall, fluid_in, wax, 1_000);
        // 裂化本身耗时 8 秒，两次口位搬运之外留出开批调度时间。
        hall.run(8_000 + 5 * PROCESS_PERIOD_MS);
        if batch == 0 {
            assert_eq!(hall.state.process.view_at(REACTOR).unwrap().supply_buf, 0);
        }
        let recovered = take(&mut hall, item_out, coked);
        assert_eq!(recovered, 1);
        coked_count += recovered;
        let collected = hall.state.industry.with_machine(fluid_out, |m| {
            m.tanks_out[0].write().unwrap().drain(u32::MAX)
        });
        assert_eq!(collected, Some(Some((vapor, 1_000))));
    }

    choose(&mut hall, regen, (coked, 8), (hot, 7));
    load(&mut hall, regen, coked, coked_count);
    reactor_port_kit::fill(&mut hall, regen, oxygen, 2_000);
    hall.run(12_000 + 500);
    assert_eq!(take(&mut hall, regen, hot), 7);
    let released = hall
        .state
        .industry
        .read_machine(regen, |m| m.tanks_out[0].read().unwrap().contents());
    assert_eq!(released, Some(Some((exhaust, 2_000))));
}
