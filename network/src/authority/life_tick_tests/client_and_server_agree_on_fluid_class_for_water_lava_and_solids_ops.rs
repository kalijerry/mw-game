//! 从 `life_tick_tests` 拆出：`client_and_server_agree_on_fluid_class_for_water_lava_and_solids`、`server_breath_gear_extends_max_air_to_45_seconds`、`a_hungry_wearer_of_the_nourish_charm_is_fed_by_the_server`。

use super::*;

#[test]
fn client_and_server_agree_on_fluid_class_for_water_lava_and_solids() {
    use mw_world::BlockRegistry;
    let mut client_reg = mw_world::Registry::new();
    mw_worldgen::Palette::register(&mut client_reg).unwrap();
    let server_reg = super::super::block_table::reference().unwrap();
    for name in [
        "base:water",
        "base:water_flow1",
        "base:lava",
        "base:lava_flow1",
        "base:stone",
        "base:air",
    ] {
        let c = client_reg
            .lookup(name)
            .and_then(|id| client_reg.fluid_class(id));
        let s = server_reg
            .lookup(name)
            .and_then(|id| server_reg.fluid_class(id));
        assert_eq!(c, s, "客户端与服务端对 {name} 的流体分类应一致");
    }
}

#[test]
fn server_breath_gear_extends_max_air_to_45_seconds() {
    let mut st = host(Intensity::Standard, 20);
    let reg = mw_items::ItemRegistry::from_json(
        r#"{"items":[{"key":"module_gill","name":"水行模块","category":"other"}]}"#,
    )
    .unwrap();
    let gill = reg.id("module_gill").unwrap();
    let recipes = mw_items::RecipeRegistry::from_json(&reg, r#"{"recipes":[]}"#).unwrap();
    let mut core = st.players.state.core(P.0).unwrap().clone();
    st.players =
        super::super::players::Players::new(std::sync::Arc::new(reg), std::sync::Arc::new(recipes));
    core.active_mut()
        .trinkets
        .set(0, Some(mw_items::ItemStack::new(gill, 1)));
    st.players.state.insert(P.0, core, 0);
    let env = st.surroundings(P);
    assert_eq!(env.max_air_ms, 45_000);
}

#[test]
fn a_hungry_wearer_of_the_nourish_charm_is_fed_by_the_server() {
    use mw_items::{ItemRegistry, ItemStack, RecipeRegistry};
    let json = r#"{"items":[{"key":"charm_nourish","name":"滋养护符","category":"other"},
        {"key":"bread","name":"面包","category":"other","food":{"satiety":6}}]}"#;
    let reg = ItemRegistry::from_json(json).unwrap();
    let (charm, bread) = (reg.id("charm_nourish").unwrap(), reg.id("bread").unwrap());
    let recipes = RecipeRegistry::from_json(&reg, r#"{"recipes":[]}"#).unwrap();
    let mut st = host(Intensity::Standard, 20);
    st.life.diets =
        super::super::diet::DietHost::new(&reg, Intensity::Standard, Default::default());
    st.life.diets.admit(P.0);
    let mut core = st.players.state.core(P.0).unwrap().clone();
    st.players = super::super::players::Players::new(Arc::new(reg), Arc::new(recipes));
    core.active_mut()
        .trinkets
        .set(5, Some(ItemStack::new(charm, 1)));
    core.active_mut().inv.set(0, Some(ItemStack::new(bread, 4)));
    st.players.state.insert(P.0, core, 0);
    let mut hungry = PlayerDiet::new(Intensity::Standard);
    hungry.exert_micro(400_000_000);
    let before = hungry.bar();
    assert!(before < 10, "{before}");
    st.life.diets.state.insert(P.0, hungry);
    run(&mut st, 1000, 3000);
    let left = st.players.state.core(P.0).unwrap().active().inv.get(0);
    assert_eq!(left.map(|s| s.count), Some(3));
    assert!(st.life.diets.get(P.0).unwrap().bar() > before);
    // 冷却中不会接着吃。
    let mut hungry = PlayerDiet::new(Intensity::Standard);
    hungry.exert_micro(400_000_000);
    st.life.diets.state.insert(P.0, hungry);
    run(&mut st, 1000, 1000);
    let left = st.players.state.core(P.0).unwrap().active().inv.get(0);
    assert_eq!(left.map(|s| s.count), Some(3));
}
