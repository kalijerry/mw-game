//! 从 `tests_crew` 拆出：`digging_moves_every_block_into_the_depot`、`filling_takes_from_the_depot_and_waits_when_it_runs_dry`、`a_full_depot_stops_the_digging` 等。

use super::*;

#[test]
fn digging_moves_every_block_into_the_depot() {
    let mut st = host(1);
    send(&mut st, P, 1, work([8, 8], [11, 11], Job::Dig(2))).unwrap();
    assert_eq!(st.crew_remaining(P), 32);
    run_out(&mut st, P, 600);
    assert_eq!(st.block_at([8, 15, 8]), Some(AIR));
    assert_eq!(st.block_at([11, 14, 11]), Some(AIR));
    assert_eq!(st.block_at([11, 13, 11]), Some(STONE));
    assert_eq!(st.block_at([12, 15, 11]), Some(DIRT));
    assert_eq!((stock(&st, "dirt"), stock(&st, "cobble")), (16, 16));
    assert!(told(&st, P).contains("已完工"));
    assert!(!told(&st, Q).contains("工程"), "别人看不到");
    assert!(st.dirty_chunks.contains(&ChunkPos::new(0, 0, 0)));
}

#[test]
fn filling_takes_from_the_depot_and_waits_when_it_runs_dry() {
    let mut st = host(1);
    let order = work([8, 8], [9, 9], Job::Fill(2));
    assert!(send(&mut st, P, 1, order.clone()).is_err(), "手里没有材料");
    hold(&mut st, P, "dirt", 1);
    put_stock(&mut st, "dirt", 5);
    send(&mut st, P, 2, order).unwrap();
    run(&mut st, 200);
    assert_eq!((stock(&st, "dirt"), st.crew_remaining(P)), (0, 3));
    assert!(told(&st, P).contains("在等料"));
    put_stock(&mut st, "dirt", 10);
    run_out(&mut st, P, 200);
    assert_eq!(stock(&st, "dirt"), 7);
    assert_eq!(st.block_at([9, 17, 9]), Some(DIRT));
}

#[test]
fn a_full_depot_stops_the_digging() {
    let mut st = host(1);
    put_stock(&mut st, "cobble", 64 * SLOTS as u32);
    send(&mut st, P, 1, work([8, 8], [8, 8], Job::Dig(1))).unwrap();
    run(&mut st, 200);
    assert_eq!(st.crew_remaining(P), 1);
    assert_eq!(st.block_at([8, 15, 8]), Some(DIRT));
    assert!(told(&st, P).contains("仓满了"));
}

#[test]
fn creative_players_neither_fill_nor_drain_the_depot() {
    let mut st = host(1);
    creative(&mut st, P);
    hold(&mut st, P, "dirt", 1);
    send(&mut st, P, 1, work([8, 8], [9, 9], Job::Dig(1))).unwrap();
    send(&mut st, P, 2, work([12, 8], [13, 9], Job::Fill(1))).unwrap();
    run_out(&mut st, P, 400);
    assert_eq!(st.block_at([8, 15, 8]), Some(AIR));
    assert_eq!(st.block_at([12, 16, 8]), Some(DIRT));
    assert_eq!(stock(&st, "dirt"), 0);
}

#[test]
fn units_are_shown_while_working_and_never_saved() {
    let mut st = host(1);
    send(&mut st, P, 1, work([8, 8], [11, 11], Job::Dig(2))).unwrap();
    run(&mut st, 20);
    let (drones, trucks) = units(&st);
    assert_eq!(drones, DRONES);
    assert!(trucks > 0);
    let mut store = MemoryStore::default();
    st.wildlife.save(&mut store).unwrap();
    let none = BTreeSet::new();
    let again = Wildlife::open(&mut store, 0, 1000, &none, Default::default()).unwrap();
    let book = again.actors.book();
    assert_eq!(book.active().chain(book.parked()).count(), 0);
    // 区块卸载又装回，单位重新出现，不会多出来。
    let home = ChunkPos::new(0, 1, 0);
    st.wildlife.unload(home);
    run(&mut st, 2);
    st.wildlife.load(home);
    run(&mut st, 2);
    assert_eq!(units(&st).0, DRONES);
    run_out(&mut st, P, 600);
    run(&mut st, 100);
    assert_eq!(units(&st), (0, 0), "收工后撤下");
}
