//! 从 `resolver` 拆出：`a_formed_resolver_runs_two_batches_and_waits_for_the_hot_outlet`、`power_loss_pauses_and_a_higher_level_sample_is_refused`、`a_batch_survives_save_and_load_with_its_remainder` 等。

use super::*;

#[test]
fn a_formed_resolver_runs_two_batches_and_waits_for_the_hot_outlet() {
    for single in [false, true] {
        let mut s = Site::open(None);
        s.build(single);
        s.samples(1, 3);
        s.gas(100_000);
        s.run(599_000);
        assert_eq!(s.outputs(), [0, 0, 0]);
        assert!(s.reading().running);
        // 站点页读的就是这份读数。
        assert_eq!(
            s.state.endgame_view(at([0, 0, 0])),
            Some(mw_mod_endgame_site::EndgameView::Resolver(s.reading()))
        );
        s.run(2000);
        assert_eq!(s.outputs(), [420, 210, 10], "单机 {single}");
        assert_eq!(s.hot(), 80_000);
        assert_eq!(s.reading().spent_units, 1_200_000);
        // 出口罐没腾出来，下一批不开工，样本与工质不扣。
        s.gas(100_000);
        s.run(1000);
        assert_eq!(
            s.reading().blocked,
            Some(mw_mod_endgame_site::Blocked::OutputSpace { missing_ml: 80_000 })
        );
        s.drain_hot();
        s.run(601_000);
        assert_eq!(s.outputs(), [840, 420, 21]);
        assert_eq!(s.reading().batches, 2);
        let id = s.item("region_sample_t1");
        assert_eq!(s.with(SAMPLE, |m| m.input.count(id)), 3, "样本不消耗");
    }
}

#[test]
fn power_loss_pauses_and_a_higher_level_sample_is_refused() {
    let mut s = Site::open(None);
    s.build(false);
    s.samples(4, 1);
    s.gas(100_000);
    s.run(2000);
    assert_eq!(
        s.reading().blocked,
        Some(mw_mod_endgame_site::Blocked::LevelTooLow { need: 4, have: 3 })
    );
    s.samples(3, 1);
    s.run(80_000);
    s.power(0);
    s.run(220_000);
    s.power(2430);
    s.run(518_000);
    assert_eq!(s.outputs(), [0, 0, 0]);
    s.run(4000);
    assert_eq!(s.outputs(), [420, 210, 10]);
}

#[test]
fn a_batch_survives_save_and_load_with_its_remainder() {
    let dir = std::env::temp_dir().join(format!("mw-resolver-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Site::open(None);
    s.build(false);
    s.samples(1, 2);
    s.gas(100_000);
    s.run(250_000);
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(s.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let mut r = Site::open(Some(&mut store));
    r.world = s.world;
    r.now = s.now;
    r.state.align(s.now, &mut store).unwrap();
    r.source();
    r.feed_events(&[WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))]);
    r.power(2430);
    r.run(349_000);
    assert_eq!(r.outputs(), [0, 0, 0]);
    r.run(2000);
    assert_eq!(r.outputs(), [420, 210, 10]);
    let mark = r.item("star_mark_crystal");
    assert_eq!(r.with(OUTPUT, |m| m.output.count(mark)), 1);
    r.drain_hot();
    r.gas(100_000);
    r.run(602_000);
    assert_eq!(r.outputs(), [840, 420, 21]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 炉所在的区块流出、别的区块又流入：不暂停也不停放，到点照样出货，回来后不重复。
#[test]
fn a_batch_finishes_on_time_while_its_chunk_is_away() {
    for single in [false, true] {
        let mut s = Site::open(None);
        s.build(single);
        s.samples(1, 1);
        s.gas(100_000);
        s.run(300_000);
        let chunk = s.world.remove_chunk(ChunkPos::new(0, 0, 0)).unwrap();
        s.flush();
        s.world
            .insert_chunk(ChunkPos::new(5, 0, 0), Chunk::filled(AIR));
        s.flush();
        assert!(s.reading().running);
        s.run(301_000);
        s.world.insert_chunk(ChunkPos::new(0, 0, 0), chunk);
        s.flush();
        assert_eq!(s.outputs(), [420, 210, 10], "单机 {single}");
        assert_eq!((s.hot(), s.reading().batches), (80_000, 1));
        assert!(s
            .state
            .endgame_medals()
            .contains(&mw_factory_host::Medal::Resolver));
    }
}

/// 各档解析炉按结构等级拉开满额产出，3 级保持基准值兼容旧手算验收。
#[test]
fn sample_yields_scale_with_structure_level() {
    use mw_mod_endgame_site::{sample_yields_for_level, SAMPLE_YIELDS};
    assert_eq!(sample_yields_for_level(3), SAMPLE_YIELDS);
    assert!(sample_yields_for_level(4)[0].1 > sample_yields_for_level(3)[0].1);
    assert!(sample_yields_for_level(5)[0].1 > sample_yields_for_level(4)[0].1);
    assert!(sample_yields_for_level(6)[0].1 > sample_yields_for_level(5)[0].1);
    assert!(sample_yields_for_level(7)[0].1 > sample_yields_for_level(6)[0].1);
    assert!(sample_yields_for_level(7)[0].1 <= 4096);
}

#[test]
fn ascending_samples_are_locked_at_start_and_earn_extra_marks() {
    for single in [false, true] {
        let mut s = Site::open(None);
        s.build(single);
        let mark = s.item("star_mark_crystal");
        s.samples(1, 1);
        s.gas(100_000);
        s.run(1000);
        s.samples(2, 1);
        s.run(600_000);
        assert_eq!(s.with(OUTPUT, |m| m.output.count(mark)), 1);
        for expected in [3, 4] {
            s.drain_hot();
            s.gas(100_000);
            s.run(601_000);
            assert_eq!(s.with(OUTPUT, |m| m.output.count(mark)), expected);
        }
    }
}
