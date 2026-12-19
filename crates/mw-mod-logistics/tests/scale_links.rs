//! 5000 级物品管线布置性能、多跳递送、惰性快照与存档往返等价性测试。

use mw_mod_logistics::{LogisticsModule, LogisticsSnapshot, LOGISTICS_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};
use std::time::{Duration, Instant};

fn build_world() -> World {
    ModuleSet::new()
        .add(LogisticsModule)
        .build(WorldConfig {
            threads: 1,
            tick_ms: 50,
            seed: 42,
        })
        .unwrap()
}

fn submit_cmd(w: &mut World, op: &mut u64, payload: &str) {
    *op += 1;
    let cmd = RawCmd {
        target: LOGISTICS_ID.into(),
        player: 1,
        op: *op,
        expected_revision: w.revision(LOGISTICS_ID).unwrap(),
        payload: payload.as_bytes().to_vec(),
    };
    w.submit(cmd).unwrap();
}

#[test]
fn place_5000_item_links_and_deliver_multi_hop() {
    const LINKS: usize = 5_000;
    const CHESTS: usize = LINKS + 1;

    let mut w = build_world();
    let mut op = 0u64;

    let started = Instant::now();
    for i in 0..CHESTS {
        submit_cmd(&mut w, &mut op, &format!("chest_add {i} 0 0 4 64"));
    }
    for i in 0..LINKS {
        submit_cmd(
            &mut w,
            &mut op,
            &format!("link_item {i} 0 0 {} 0 0 1 1", i + 1),
        );
    }
    let place_elapsed = started.elapsed();
    let limit = if cfg!(debug_assertions) {
        Duration::from_secs(3)
    } else {
        Duration::from_secs(1)
    };
    eprintln!(
        "scale_links: placed {CHESTS} chests + {LINKS} links in {:.3}s (limit {:.1}s)",
        place_elapsed.as_secs_f64(),
        limit.as_secs_f64()
    );
    assert!(
        place_elapsed < limit,
        "布置 {LINKS} 条物品线耗时 {place_elapsed:?}，超过上限 {limit:?}"
    );

    // 验证多跳递送与守恒，并在途中触发惰性快照及存档往返核对。
    submit_cmd(&mut w, &mut op, "chest_put 0 0 0 7 4");
    assert_eq!(
        w.snapshot::<LogisticsSnapshot>()
            .unwrap()
            .1
            .items_in_transit,
        4
    );

    // 每段 FAST(1) 服务耗时 500ms，推进 5 跳到达 5 号箱并立即进入 5->6 线。
    for hop in 1..=5 {
        w.advance(500).unwrap();
        let snap = w.snapshot::<LogisticsSnapshot>().unwrap().1;
        assert_eq!(snap.chest_count, CHESTS);
        assert_eq!(snap.item_link_count, LINKS);
        assert_eq!(snap.items_stored + snap.items_in_transit, 4);
        assert_eq!(snap.items_in_transit, 4);
        let busy = snap.lines.iter().find(|l| l.room == 0).unwrap();
        assert_eq!((busy.from.x, busy.to.x), (hop, hop + 1));
    }

    // 在途状态下存档往返：摘要与快照等价，且恢复后可继续推进到下一跳。
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut reloaded = build_world();
    reloaded.load(&mut store).unwrap();
    assert_eq!(w.digest(), reloaded.digest());
    let snap_re = reloaded.snapshot::<LogisticsSnapshot>().unwrap().1;
    assert_eq!(snap_re.chest_count, CHESTS);
    assert_eq!(snap_re.item_link_count, LINKS);
    assert_eq!(snap_re.items_stored, 0);
    assert_eq!(snap_re.items_in_transit, 4);
    let busy_re = snap_re.lines.iter().find(|l| l.room == 0).unwrap();
    assert_eq!((busy_re.from.x, busy_re.to.x), (5, 6));

    reloaded.advance(500).unwrap();
    let snap_next = reloaded.snapshot::<LogisticsSnapshot>().unwrap().1;
    let busy_next = snap_next.lines.iter().find(|l| l.room == 0).unwrap();
    assert_eq!((busy_next.from.x, busy_next.to.x), (6, 7));
    assert_eq!(snap_next.items_in_transit, 4);

    // 拆除 6->7 后货物退回 6 号箱并完全守恒。
    submit_cmd(&mut reloaded, &mut op, "unlink_item 6 0 0 7 0 0");
    let snap_done = reloaded.snapshot::<LogisticsSnapshot>().unwrap().1;
    assert_eq!(snap_done.item_link_count, LINKS - 1);
    assert_eq!(snap_done.chests[6].total, 4);
    assert_eq!(snap_done.items_stored, 4);
    assert_eq!(snap_done.items_in_transit, 0);
}

#[test]
fn unlink_rebuilds_indices_and_preserves_backpressure() {
    let mut w = build_world();
    let mut op = 0u64;
    for i in 0..4 {
        submit_cmd(&mut w, &mut op, &format!("chest_add {i} 0 0 1 4"));
    }
    // link 0: 0->1, link 1: 1->2, link 2: 2->3
    submit_cmd(&mut w, &mut op, "link_item 0 0 0 1 0 0 1 1");
    submit_cmd(&mut w, &mut op, "link_item 1 0 0 2 0 0 1 1");
    submit_cmd(&mut w, &mut op, "link_item 2 0 0 3 0 0 1 1");

    // 塞满 1->2->3 后拆除 0->1，剩余链路索引前移后仍需正确推进与守恒。
    submit_cmd(&mut w, &mut op, "chest_put 0 0 0 1 4");
    submit_cmd(&mut w, &mut op, "chest_put 1 0 0 1 4");
    submit_cmd(&mut w, &mut op, "unlink_item 0 0 0 1 0 0");
    w.advance(1_500).unwrap();

    let snap = w.snapshot::<LogisticsSnapshot>().unwrap().1;
    assert_eq!(snap.item_link_count, 2);
    assert_eq!(snap.chests[0].total, 4);
    assert_eq!(snap.chests[3].total, 4);
    assert_eq!(snap.items_stored, 8);
    assert_eq!(snap.items_in_transit, 0);
}
