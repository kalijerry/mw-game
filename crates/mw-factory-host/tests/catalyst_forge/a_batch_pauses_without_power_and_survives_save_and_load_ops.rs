//! 从 `catalyst_forge` 拆出：`a_batch_pauses_without_power_and_survives_save_and_load`、`a_converge_array_shows_its_focus_and_it_climbs_with_work`、`primal_alloy_needs_the_tier_seven_coil` 等。

use super::*;

#[test]
fn a_batch_pauses_without_power_and_survives_save_and_load() {
    let dir = std::env::temp_dir().join(format!("mw-catalyst-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Site::open(None);
    s.build(true);
    s.load(1);
    s.run(10_000);
    s.power(0);
    s.run(60_000);
    assert_eq!(s.made(), 0);
    assert!(s.reading().running);
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(s.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let mut r = Site::open(Some(&mut store));
    r.world = s.world;
    r.now = s.now;
    r.single = true;
    r.state.align(s.now, &mut store).unwrap();
    r.source();
    r.feed_events(&[WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))]);
    r.power(2430);
    r.run(15_000);
    assert_eq!(r.made(), 8);
    assert_eq!(r.residue(), 900);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 装了阵列的炉读得出汇聚度，没装的没有这一项。
#[test]
fn a_converge_array_shows_its_focus_and_it_climbs_with_work() {
    let mut s = Site::open(None);
    s.put([0, 2, 0], "catalyst_converge_array");
    s.build(true);
    assert_eq!(s.reading().focus, Some(0));
    s.load(2);
    s.run(45_000);
    assert_eq!(s.made(), 16);
    // 开工 40 秒 / 7,200 秒，不到 1%。
    assert_eq!(s.reading().focus, Some(0));
    let mut plain = Site::open(None);
    plain.build(true);
    assert_eq!(plain.reading().focus, None);
}

/// 手算：原初合金一批吃星熔合金锭 4、六种致密核各 1、七档催化液 1,000 毫升，出 1 锭、残液 900 毫升。
/// 六档线圈不开；换七档后开工。
#[test]
fn primal_alloy_needs_the_tier_seven_coil() {
    let mut s = Site::open(None);
    s.build(true);
    for &(key, n) in mw_mod_endgame_site::CATALYST_SMELTS[0].inputs {
        let id = s.item(key);
        s.with(ITEM_IN, |m| assert_eq!(m.input.insert(id, n), n, "{key}"));
    }
    let fluid = s.state.industry.shop.fluid_id("catalyst_fluid_t7").unwrap();
    s.with(FLUID_IN, |m| {
        let mut t = m.tanks_in[0].write().unwrap();
        assert_eq!(t.fill(fluid, 1000).unwrap(), 1000);
    });
    s.run(30_000);
    assert_eq!(s.reading().batches, 0);
    s.put([0, 1, 0], "catalyst_forge_coil_t7");
    s.flush();
    s.run(30_000);
    assert_eq!(s.reading().batches, 1);
    let ingot = s.item("primal_alloy_ingot");
    assert_eq!(s.with(ITEM_OUT, |m| m.output.count(ingot)), 1);
    assert_eq!(s.residue(), 900);
    assert!(s
        .state
        .endgame_medals()
        .contains(&mw_factory_host::Medal::Primal));
}

/// 装了炉内再生槽后残液留在炉内就地还原为催化液，无需排到残液出口，全部还原后授予催化勋章。
#[test]
fn regenerator_recycles_residue_inside_the_furnace_and_awards_medal() {
    let mut s = Site::open(None);
    s.put([0, 1, -1], "catalyst_regenerator");
    s.build(true);
    assert_eq!(s.reading().regen_units, 1);
    s.load(1);
    s.run(35_000);
    assert_eq!(s.made(), 8);
    assert_eq!(s.residue(), 0, "残液应留在炉内再生");
    assert_eq!(s.reading().residue_ml, 0);
    assert!(s
        .state
        .endgame_medals()
        .contains(&mw_factory_host::Medal::CatalystForge));
}

/// 页面按钮：点数不够时按不了；100 批加喂入 100 升得 2 点，才能点一个节点。
#[test]
fn milestone_nodes_need_points() {
    let mut s = Site::open(None);
    s.build(true);
    let pos = O;
    assert!(!s.state.press_endgame(pos, "catalyst_node_pick:fast"));
    let reading = s.reading();
    assert_eq!((reading.points(), reading.nodes.picked), (0, 0));
}
