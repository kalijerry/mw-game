//! `MWD2` 全向近邻筛选、休眠去重、生命周期唤醒与事件窗口测试。

use super::*;
use crate::authority::decks::Decks;
use crate::authority::grants::{hash_ticket, AuthorityGrants};
use mw_mod_drops::{
    DropCollected, DropLocation, DropMerged, DropView, DropsSnapshot, FLAG_SLEEPING,
};
use mw_session::PlayerId;
use mw_world::{ChunkPos, NameTable};

fn sample_items() -> NameTable {
    NameTable::from_names(vec!["base:iron".into(), "base:copper".into()])
}

fn drop_view(id: u64, pos: [f64; 3], item: u32, count: u32, flags: u8) -> DropView {
    DropView {
        id,
        pos,
        vel: [0.0; 3],
        item,
        data: 0,
        count,
        age: 0.25,
        delay: 0.0,
        flags,
        impact_speed: 0.0,
    }
}

fn grants_for(
    ticket: [u8; 32],
    player: PlayerId,
    chunks: impl IntoIterator<Item = ChunkPos>,
) -> AuthorityGrants {
    let mut g = AuthorityGrants::new();
    for c in chunks {
        g.grant(hash_ticket(&ticket), player, 1, c).unwrap();
    }
    g
}

fn ask(last_rev: u64, last_event_seq: u64, want_full: bool) -> DropAsk {
    DropAsk {
        last_rev,
        last_event_seq,
        want_full,
    }
}

#[test]
fn proximity_includes_overhead_and_diagonals_and_caps_at_512_nearest() {
    let items = sample_items();
    let decks = Decks::default();
    let ticket = [3u8; 32];
    let player = PlayerId(11);
    let allowed = vec![
        ChunkPos::new(0, 0, 0),
        ChunkPos::new(0, 1, 0),
        ChunkPos::new(4, 3, 4),
        ChunkPos::new(-4, -3, -4),
        ChunkPos::new(5, 0, 0),
        ChunkPos::new(0, 4, 0),
        ChunkPos::new(1, 0, 0),
    ];
    let mut drops = vec![
        drop_view(1, [2.0, 17.0, 2.0], 0, 1, 0),      // 头顶 [0,+1,0]
        drop_view(2, [66.0, 49.0, 66.0], 0, 1, 0),    // 对角 [4,3,4]
        drop_view(3, [-62.0, -47.0, -62.0], 0, 1, 0), // 对角 [-4,-3,-4]
        drop_view(4, [82.0, 1.0, 2.0], 0, 1, 0),      // 超水平 [5,0,0]
        drop_view(5, [2.0, 65.0, 2.0], 0, 1, 0),      // 超竖直 [0,4,0]
    ];
    let grants = grants_for(ticket, player, allowed);
    grants.set_view_radius([12, 6]);
    let mut tracker = DropFeedTracker::default();
    let snap = DropsSnapshot {
        now_ms: 100,
        drops: drops.clone(),
        ..DropsSnapshot::default()
    };
    tracker
        .sync(&snap, &items, true, "base:overworld", &decks, 100)
        .unwrap();

    let feet = Some([1.0, 1.0, 1.0]);
    let frame = tracker.build_frame(
        player,
        &ticket,
        feet,
        &grants,
        "base:overworld",
        ask(0, 0, true),
    );
    assert_eq!(frame.viewer_id, 11);
    let ids: Vec<u64> = frame.upserts.iter().map(|e| e.id).collect();
    assert_eq!(ids, vec![1, 2, 3]);

    drops.clear();
    for i in 0..600u64 {
        drops.push(drop_view(
            i + 1,
            [i as f64 * 0.02, 1.0, 0.5],
            0,
            1,
            FLAG_SLEEPING,
        ));
    }
    let snap_many = DropsSnapshot {
        now_ms: 200,
        drops,
        ..DropsSnapshot::default()
    };
    tracker
        .sync(&snap_many, &items, true, "base:overworld", &decks, 200)
        .unwrap();
    let feet = Some([0.0, 1.0, 0.5]);
    let full = tracker.build_frame(
        player,
        &ticket,
        feet,
        &grants,
        "base:overworld",
        ask(0, 0, true),
    );
    assert_eq!(full.upserts.len(), MAX_DROPS);
    assert_eq!(full.upserts.first().unwrap().id, 1);
    assert_eq!(full.upserts.last().unwrap().id, MAX_DROPS as u64);

    let mut aged = snap_many;
    aged.now_ms = 500;
    aged.drops.iter_mut().for_each(|d| d.age += 0.3);
    tracker
        .sync(&aged, &items, true, "base:overworld", &decks, 500)
        .unwrap();
    let inc = tracker.build_frame(
        player,
        &ticket,
        feet,
        &grants,
        "base:overworld",
        ask(full.rev, full.event_seq, false),
    );
    assert!(inc.unchanged && inc.upserts.is_empty());

    let reset = tracker.build_frame(
        player,
        &ticket,
        feet,
        &grants,
        "base:overworld",
        ask(full.rev + 99, 0, false),
    );
    assert!(reset.full && reset.upserts.len() == MAX_DROPS);
}

#[test]
fn news_rev_lifecycle_and_event_window_follow_game_time() {
    let items = sample_items();
    let decks = Decks::default();
    let ticket = [5u8; 32];
    let player = PlayerId(2);
    let grants = grants_for(ticket, player, [ChunkPos::new(0, 0, 0)]);
    let feet = Some([2.0, 2.0, 2.0]);
    let mut tracker = DropFeedTracker::default();

    let mut snap = DropsSnapshot {
        now_ms: 100,
        drops: vec![drop_view(1, [2.0, 2.0, 2.0], 0, 1, 0)],
        ..DropsSnapshot::default()
    };
    tracker
        .sync(&snap, &items, true, "base:overworld", &decks, 100)
        .unwrap();
    let rev_after_spawn = tracker.news_rev();
    assert_eq!(rev_after_spawn, 1);

    for step in 1..=5u64 {
        snap.now_ms = 100 + step * 50;
        snap.drops[0].pos[0] += 0.25;
        tracker
            .sync(&snap, &items, true, "base:overworld", &decks, snap.now_ms)
            .unwrap();
        assert_eq!(tracker.news_rev(), rev_after_spawn);
    }

    snap.drops[0].flags = FLAG_SLEEPING;
    tracker
        .sync(&snap, &items, true, "base:overworld", &decks, 400)
        .unwrap();
    assert_eq!(tracker.news_rev(), rev_after_spawn);
    snap.drops[0].flags = 0;
    tracker
        .sync(&snap, &items, true, "base:overworld", &decks, 450)
        .unwrap();
    assert_eq!(tracker.news_rev(), rev_after_spawn + 1);

    snap.drops.clear();
    snap.event_seq = 2;
    snap.recent_collected = vec![(
        1,
        DropCollected {
            drop_id: 1,
            collector_id: 2,
            from_pos: [3.0, 2.0, 2.0],
            item: 0,
            count: 1,
        },
    )];
    snap.recent_merged = vec![(
        2,
        DropMerged {
            survivor_id: 1,
            absorbed_id: 9,
            pos: [3.0, 2.0, 2.0],
            item: 0,
            count: 1,
        },
    )];
    tracker
        .sync(&snap, &items, true, "base:overworld", &decks, 500)
        .unwrap();
    let f = tracker.build_frame(
        player,
        &ticket,
        feet,
        &grants,
        "base:overworld",
        ask(0, 0, false),
    );
    assert_eq!(f.removed, vec![1]);
    assert_eq!(f.events.len(), 2);

    snap.recent_collected.clear();
    snap.recent_merged.clear();
    let expired_ms = 500 + DROP_EVENT_WINDOW_MS + 1;
    tracker
        .sync(&snap, &items, true, "base:overworld", &decks, expired_ms)
        .unwrap();
    let expired = tracker.build_frame(
        player,
        &ticket,
        feet,
        &grants,
        "base:overworld",
        ask(f.rev, 0, false),
    );
    assert!(expired.events.is_empty());

    snap.recent_merged = (0..(MAX_DROP_EVENTS as u64 + 10))
        .map(|i| {
            let ev = DropMerged {
                survivor_id: i,
                absorbed_id: i + 1000,
                pos: [2.0, 2.0, 2.0],
                item: 0,
                count: 1,
            };
            (10 + i, ev)
        })
        .collect();
    snap.event_seq = 10 + MAX_DROP_EVENTS as u64 + 10;
    tracker
        .sync(&snap, &items, true, "base:overworld", &decks, 3_000)
        .unwrap();
    let capped = tracker.build_frame(
        player,
        &ticket,
        feet,
        &grants,
        "base:overworld",
        ask(expired.rev, 0, false),
    );
    assert_eq!(capped.events.len(), MAX_DROP_EVENTS);

    let mut other_dim = DropFeedTracker::default();
    let other_snap = DropsSnapshot {
        now_ms: 3_000,
        drops: vec![drop_view(77, [2.0, 2.0, 2.0], 1, 2, FLAG_SLEEPING)],
        locs: [(77, DropLocation::in_space("base:other", 1))]
            .into_iter()
            .collect(),
        ..DropsSnapshot::default()
    };
    other_dim
        .sync(&other_snap, &items, true, "base:overworld", &decks, 3_000)
        .unwrap();
    assert_eq!(other_dim.news_rev(), 0);
}
