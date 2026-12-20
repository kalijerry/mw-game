//! 固定版本分页、撤权迟到帧和 A→B→A 到达次序。
use super::wire::*;
use super::*;
use crate::authority::hash_ticket;
use mw_runtime::{ActorPose, MemoryStore};
use mw_session::PlayerId;
const A: ChunkPos = ChunkPos::new(0, 0, 0);
const B: ChunkPos = ChunkPos::new(-1, 0, 0);
const KEY: [u8; 32] = [7; 32];
const PLAYER: PlayerId = PlayerId(1);

fn pose(x: i32) -> ActorPose {
    ActorPose {
        pos_mm: [x, 2000, 500],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    }
}
fn fixture(n: usize) -> (Wildlife, AuthorityGrants, WildlifeClient) {
    let mut grants = AuthorityGrants::new();
    for pos in [A, B] {
        grants.grant(hash_ticket(&KEY), PLAYER, 1, pos).unwrap();
    }
    let mut host = Wildlife::open(
        &mut MemoryStore::default(),
        42,
        0,
        &grants.positions(),
        Default::default(),
    )
    .unwrap();
    let kind = Handle(0);
    let spec = host.specs[&kind];
    for _ in 0..n {
        host.book.spawn(kind, spec, pose(1500), 0);
    }
    let all: Vec<_> = host
        .book
        .active()
        .copied()
        .map(ActorDelta::Spawned)
        .collect();
    host.streams.publish(&host.book, &all);
    (host, grants, WildlifeClient::default())
}
fn update(host: &mut Wildlife, x: i32) {
    let d = host.book.set_pose(0, pose(x)).unwrap();
    host.streams.publish(&host.book, &[d]);
}
fn poll(
    host: &mut Wildlife,
    grants: &AuthorityGrants,
    client: &mut WildlifeClient,
    positions: &[ChunkPos],
) -> Vec<u8> {
    let q = client.query(KEY, positions).unwrap();
    let raw = host.reply(grants, q.clone()).unwrap();
    client.apply(&q, &raw).unwrap();
    raw
}
#[test]
fn first_packet_and_request_bounds() {
    let (_, _, mut client) = fixture(0);
    let encoded = client.query(KEY, &[A]).unwrap().encode();
    let mut expected = b"MWA2".to_vec();
    expected.extend(KEY);
    expected.extend([1, 0, 0, 0, 0, 0, 0, 0, 1]);
    expected.extend([0; 48]);
    assert_eq!(encoded, expected);
    let mut raw = encoded[4..].to_vec();
    assert!(Query::read(&raw).is_ok());
    raw.push(0);
    assert!(Query::read(&raw).is_err());
    assert!(client.query(KEY, &[A, A]).is_err());
    let all: Vec<_> = (0..65).map(|x| ChunkPos::new(x, 0, 0)).collect();
    assert!(client.query(KEY, &all[..64]).is_ok());
    assert!(client.query(KEY, &all).is_err());
}

#[test]
fn either_arrival_order_round_trip_and_no_late_resurrection() {
    for order in [[A, B], [B, A]] {
        let (mut host, g, mut c) = fixture(1);
        poll(&mut host, &g, &mut c, &[A, B]);
        update(&mut host, -1);
        poll(&mut host, &g, &mut c, &order);
        assert_eq!(c.view().unwrap().actors[0].pos_mm[0], -1);
        update(&mut host, 555);
        poll(&mut host, &g, &mut c, &order);
        let view = c.view().unwrap();
        assert_eq!(view.actors.len(), 1);
        assert_eq!(view.actors[0].pos_mm[0], 555);
        update(&mut host, 666);
        let late = c.query(KEY, &[A]).unwrap();
        let stale = host.reply(&g, late.clone()).unwrap();
        g.set_visible(PLAYER, A, false).unwrap();
        let denied = c.query(KEY, &[A]).unwrap();
        let raw = host.reply(&g, denied.clone()).unwrap();
        assert_eq!(c.apply(&denied, &raw).unwrap(), [A]);
        c.apply(&late, &stale).unwrap();
        assert!(c.view().unwrap().actors.is_empty());
        update(&mut host, 888);
        g.set_visible(PLAYER, A, true).unwrap();
        let fresh = c.query(KEY, &[A]).unwrap();
        let current = host.reply(&g, fresh.clone()).unwrap();
        assert_eq!(
            Reply::decode(&fresh, &current).unwrap().parts[0].status,
            SNAPSHOT
        );
        c.apply(&fresh, &current).unwrap();
        c.apply(&denied, &raw).unwrap();
        assert_eq!(c.view().unwrap().actors[0].pos_mm[0], 888);
        host.book.remove(0).unwrap();
        host.streams
            .publish(&host.book, &[ActorDelta::Removed { id: 0 }]);
        poll(&mut host, &g, &mut c, &[A]);
        assert!(c.view().unwrap().actors.is_empty());
    }
}

#[test]
fn fixed_page_while_moving_then_delta_revoke_and_restart() {
    let (mut host, g, mut c) = fixture(PAGE + 1);
    poll(&mut host, &g, &mut c, &[A]);
    assert!(c.view().unwrap().actors.is_empty());
    update(&mut host, 3500);
    poll(&mut host, &g, &mut c, &[A]);
    let snapshot = c.view().unwrap();
    assert_eq!(snapshot.actors.len(), PAGE + 1);
    assert_eq!(snapshot.actors[0].pos_mm[0], 1500);
    poll(&mut host, &g, &mut c, &[A]);
    assert_eq!(c.view().unwrap().actors[0].pos_mm[0], 3500);
    c.forget(A);
    poll(&mut host, &g, &mut c, &[A]);
    let late = c.query(KEY, &[A]).unwrap();
    g.set_visible(PLAYER, A, false).unwrap();
    let denied = host.reply(&g, late.clone()).unwrap();
    assert_eq!(c.apply(&late, &denied).unwrap(), [A]);
    g.set_visible(PLAYER, A, true).unwrap();
    let denied = host.reply(&g, late.clone()).unwrap();
    assert_eq!(
        Reply::decode(&late, &denied).unwrap().parts[0].status,
        DENIED
    );
    poll(&mut host, &g, &mut c, &[A]);
    host.unload(A);
    host.load(A);
    let q = c.query(KEY, &[A]).unwrap();
    let raw = host.reply(&g, q.clone()).unwrap();
    assert_eq!(Reply::decode(&q, &raw).unwrap().parts[0].status, RESTART);
    c.apply(&q, &raw).unwrap();
    assert!(c.view().unwrap().actors.is_empty());
}

#[test]
fn malformed_later_part_cannot_change_earlier_chunk_or_environment() {
    let (mut host, g, mut c) = fixture(1);
    poll(&mut host, &g, &mut c, &[A, B]);
    let before = c.view().unwrap();
    update(&mut host, -1);
    host.tick(50).unwrap();
    let q = c.query(KEY, &[A, B]).unwrap();
    let mut raw = host.reply(&g, q.clone()).unwrap();
    raw.pop();
    assert!(c.apply(&q, &raw).is_err());
    assert_eq!(before, c.view().unwrap());
}

#[test]
fn budget_exhaustion_returns_deferred_without_affecting_empty_chunks() {
    let (host, _, _) = fixture(3);
    let mut s = Streams::new(WildlifeLimits {
        snapshots: crate::sync::PartStoreConfig {
            per_player_bytes: 1,
            ..Default::default()
        },
        ..Default::default()
    });
    let all: Vec<_> = host
        .book
        .active()
        .copied()
        .map(ActorDelta::Spawned)
        .collect();
    s.publish(&host.book, &all);
    let budget = 64 + EVENT_COST;
    let first = s.read(&host.book, (PLAYER, A), Some(1), Cursor::default(), budget);
    assert_eq!(first.status, DEFERRED);
    let empty = s.read(&host.book, (PLAYER, B), Some(1), Cursor::default(), budget);
    assert_eq!(empty.status, SNAPSHOT);
    assert!(empty.events.is_empty());
}
