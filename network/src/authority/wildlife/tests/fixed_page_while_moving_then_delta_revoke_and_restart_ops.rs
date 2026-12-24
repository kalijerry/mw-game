//! 从 `tests` 拆出：`fixed_page_while_moving_then_delta_revoke_and_restart`、`malformed_later_part_cannot_change_earlier_chunk_or_environment`、`budget_exhaustion_returns_deferred_without_affecting_empty_chunks` 等。

use super::*;

#[test]
fn fixed_page_while_moving_then_delta_revoke_and_restart() {
    let (mut host, g, mut c) = fixture(PAGE + 1);
    let first = poll(&mut host, &g, &mut c, &[A]);
    assert_eq!(
        part_decode_reply(&first, &[A]).unwrap().chunks[0].status,
        PartStatus::Partial
    );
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
    let late = c.query(&[A]).unwrap();
    assert_eq!(late.items[0].offset, PAGE as u32);
    g.set_visible(PLAYER, A, false).unwrap();
    let denied = host.reply(&g, query(&late)).unwrap();
    assert_eq!(c.apply(&late, &denied).unwrap(), [A]);
    g.set_visible(PLAYER, A, true).unwrap();
    let denied = host.reply(&g, query(&late)).unwrap();
    assert_eq!(
        part_decode_reply(&denied, &[A]).unwrap().chunks[0].status,
        PartStatus::NoAccess
    );
    poll(&mut host, &g, &mut c, &[A]);
    host.unload(A);
    host.load(A);
    let q = c.query(&[A]).unwrap();
    let raw = host.reply(&g, query(&q)).unwrap();
    assert_eq!(
        part_decode_reply(&raw, &[A]).unwrap().chunks[0].payload,
        Some(PartPayload::Restart)
    );
    c.apply(&q, &raw).unwrap();
    assert!(c.view().unwrap().actors.is_empty());
    poll(&mut host, &g, &mut c, &[A]);
    poll(&mut host, &g, &mut c, &[A]);
    assert_eq!(c.view().unwrap().actors.len(), PAGE + 1);
}

#[test]
fn malformed_later_part_cannot_change_earlier_chunk_or_environment() {
    let (mut host, g, mut c) = fixture(1);
    poll(&mut host, &g, &mut c, &[A, B]);
    let before = c.view().unwrap();
    update(&mut host, -1);
    host.tick(50).unwrap();
    let q = c.query(&[A, B]).unwrap();
    let mut raw = host.reply(&g, query(&q)).unwrap();
    raw.pop();
    assert!(c.apply(&q, &raw).is_err());
    assert_eq!(before, c.view().unwrap());
    let env = environment(&mut host, &g);
    let (_, sync) = mw_wire::open_environment(&env).unwrap();
    c.apply_environment(&env).unwrap();
    let after = c.view().unwrap();
    assert_eq!(after.env, sync.env);
    assert_eq!(after.env.sim_ms(), 50);
    assert_eq!(after.actors, before.actors);
}

#[test]
fn budget_exhaustion_returns_deferred_without_affecting_empty_chunks() {
    let limits = WildlifeLimits {
        snapshots: crate::sync::PartStoreConfig {
            per_player_bytes: 1,
            ..Default::default()
        },
        ..Default::default()
    };
    let (mut host, g, mut c) = fixture_with_limits(PAGE + 1, limits);
    let raw = poll(&mut host, &g, &mut c, &[A, B]);
    let reply = part_decode_reply(&raw, &[A, B]).unwrap();
    assert_eq!(reply.chunks[0].status, PartStatus::Deferred);
    assert_eq!(reply.chunks[1].status, PartStatus::Complete);
    assert!(
        matches!(&reply.chunks[1].payload, Some(PartPayload::Snapshot { entities, .. }) if entities.is_empty())
    );
}

#[test]
fn forgotten_first_reply_cannot_restore_a_chunk_until_a_new_request() {
    let (mut host, g, mut c) = fixture(1);
    c.apply_environment(&environment(&mut host, &g)).unwrap();
    let first = c.query(&[A]).unwrap();
    let delayed = host.reply(&g, query(&first)).unwrap();
    c.retain(&Default::default());
    c.apply(&first, &delayed).unwrap();
    assert!(c.view().unwrap().actors.is_empty());
    poll(&mut host, &g, &mut c, &[A]);
    assert_eq!(c.view().unwrap().actors.len(), 1);
}
