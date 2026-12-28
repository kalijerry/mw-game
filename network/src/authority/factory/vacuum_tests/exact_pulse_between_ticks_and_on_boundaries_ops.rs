//! 从 `vacuum_tests` 拆出：`exact_pulse_between_ticks_and_on_boundaries`、`save_and_reopen_keeps_deadline_filter_and_contents`、`moving_pile_is_still_inside_at_500ms_but_outside_at_600ms`。

use super::*;

#[test]
fn exact_pulse_between_ticks_and_on_boundaries() {
    for (dt, n) in [(50, 1), (100, 4), (125, 2), (200, 1), (500, 2), (1000, 3)] {
        let dir = tempfile::tempdir().unwrap();
        let initial = || {
            let mut st = server(&[A], dt, n);
            spawn(&mut st, 1200, 0, 2, 500);
            spawn(&mut st, 4500, 1, 7, 550);
            st.storage.handoff = Some(HandoffLog::open(dir.path()).unwrap());
            st
        };
        let mut st = initial();
        while st.world.now_ms() < 500 {
            step(&mut st);
        }
        if dt <= 500 {
            assert_eq!(count(&st, A), 2, "{dt}ms 只能拿到第一堆");
        }
        while st.world.now_ms() < 1000 {
            step(&mut st);
        }
        assert_eq!(count(&st, A), 9, "{dt}ms 两拍全部拿到");
        assert_eq!(st.chests.rev(), 2);
        drop(st);
        let mut back = initial();
        let out = recover(&mut back, 0).unwrap();
        assert_eq!(out.redone, 2);
        assert_eq!((count(&back, A), drops(&back).drop_count), (9, 0));
    }
}

#[test]
fn save_and_reopen_keeps_deadline_filter_and_contents() {
    let dir = tempfile::tempdir().unwrap();
    let reg = registry();
    {
        let mut st = server(&[A], 50, 1);
        spawn(&mut st, 1200, 0, 2, 0);
        for _ in 0..14 {
            step(&mut st);
        }
        st.apply_card((PlayerId(8), OpId(5), 0, Digest(11)), A, SNAPSHOT_CARD)
            .unwrap();
        let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
        store.begin_batch();
        st.factory.as_mut().unwrap().save(&mut store).unwrap();
        st.chests.stage_save(&mut store).unwrap();
        store.flush().unwrap();
    }
    let mut st = server(&[A], 50, 2);
    st.world.advance(700).unwrap();
    let mut store = DirStore::open(dir.path(), &reg).unwrap();
    st.factory = FactoryHost::for_plan(&plan(), &reg, (1, 700), &mut store).unwrap();
    st.chests = ChestHost::load(&mut store, st.chests.items().clone()).unwrap();
    st.sync_factory().unwrap();
    assert_eq!(
        st.factory.as_ref().unwrap().state.vacuum.next_due_ms(),
        Some(1000)
    );
    spawn(&mut st, 1200, 0, 3, 0);
    spawn(&mut st, 5500, 1, 4, 0);
    for _ in 0..5 {
        step(&mut st);
    }
    assert_eq!(count(&st, A), 2);
    step(&mut st);
    assert_eq!((count(&st, A), drops(&st).drop_count), (5, 1));
    st.apply_card((PlayerId(8), OpId(6), 0, Digest(13)), A, SNAPSHOT_CARD)
        .unwrap();
    for _ in 0..10 {
        step(&mut st);
    }
    assert_eq!((count(&st, A), drops(&st).drop_count), (9, 0));
}

#[test]
fn moving_pile_is_still_inside_at_500ms_but_outside_at_600ms() {
    for (dt, threads) in [(50, 1), (200, 4), (1000, 2)] {
        let mut st = server(&[A], dt, threads);
        st.dim
            .world
            .submit(RawCmd {
                target: DROPS_ID.into(),
                player: 77,
                op: 1,
                expected_revision: st.dim.world.revision(DROPS_ID).unwrap(),
                payload: b"spawn 3500 5000 1500 10000 0 0 0 5 500".to_vec(),
            })
            .unwrap();
        while st.world.now_ms() < 500 {
            step(&mut st);
        }
        assert_eq!((count(&st, A), drops(&st).drop_count), (5, 0));
    }
}
