//! 合成气补氢合成甲醇：通过反应炉的两路进液口上料，从出液口收取。

mod hall_kit;
mod reactor_port_kit;

use hall_kit::Hall;
use reactor_port_kit::REACTOR;

#[test]
fn syngas_and_hydrogen_become_methanol() {
    let mut hall = Hall::open(None);
    reactor_port_kit::build(&mut hall);

    let shop = &hall.state.industry.shop;
    let [syngas, hydrogen, methanol] =
        ["syngas", "hydrogen", "methanol"].map(|key| shop.fluid_id(key).unwrap());
    let recipe = shop
        .recipes_at(REACTOR)
        .into_iter()
        .find(|r| r.fluids.outputs.iter().any(|&(f, _)| f == methanol))
        .expect("化工控制器能合成甲醇");
    hall.state
        .industry
        .shop
        .set_recipe_choice(REACTOR, Some(recipe.id))
        .unwrap();

    reactor_port_kit::fill(&mut hall, REACTOR.offset([1, 0, -1]), syngas, 3_000);
    reactor_port_kit::fill(&mut hall, REACTOR.offset([2, 0, -1]), hydrogen, 1_000);
    let catalyst = hall.item("catalyst");
    // 首批既要一份配方原料，也要给催化床一份耗材。
    reactor_port_kit::give(&mut hall, REACTOR.offset([0, 0, -1]), catalyst);
    reactor_port_kit::give(&mut hall, REACTOR.offset([-1, 0, 1]), catalyst);

    hall.run(30_000);
    let out = hall
        .state
        .industry
        .read_machine(REACTOR.offset([1, 0, 1]), |m| {
            m.tanks_out[0].read().unwrap().contents()
        })
        .unwrap();
    assert_eq!(out, Some((methanol, 1_000)));
}
