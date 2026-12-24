//! 从 `tests` 拆出：`spawned_mobs_are_published_as_actors_of_the_hostile_kind`、`nobody_online_means_no_spawning_and_gone_mobs_are_dropped`、`pending_hits_keep_only_the_newest` 等。

use super::*;

#[test]
fn spawned_mobs_are_published_as_actors_of_the_hostile_kind() {
    let (mut combat, mut wildlife) = server(SEED);
    let snap = terrain();
    for t in 1..=5 {
        advance(
            &mut combat,
            &mut wildlife,
            &snap,
            NIGHT,
            &[(ME, [0.5, 1.0, 0.5])],
            t * 1000,
        );
    }
    assert_eq!(combat.host.view().spawn_counter, 1);
    let mobs = wildlife.active_of_any(&MOB_KINDS);
    assert_eq!(mobs.len(), 1);
    assert!(MOB_KINDS.iter().any(|k| wildlife.is_kind(mobs[0].0, k)));
    assert!(combat.host.view().enemies.contains_key(&mobs[0].0));
    // 间隔没到不再刷。
    advance(
        &mut combat,
        &mut wildlife,
        &snap,
        NIGHT,
        &[(ME, [0.5, 1.0, 0.5])],
        5_000 + SPAWN_INTERVAL_MS - 1,
    );
    assert_eq!(wildlife.active_of_any(&MOB_KINDS).len(), 1);
}

#[test]
fn nobody_online_means_no_spawning_and_gone_mobs_are_dropped() {
    let (mut combat, mut wildlife) = server(SEED);
    let snap = terrain();
    advance(&mut combat, &mut wildlife, &snap, NIGHT, &[], 10_000);
    assert!(wildlife.active_of_any(&MOB_KINDS).is_empty());
    advance(
        &mut combat,
        &mut wildlife,
        &snap,
        NIGHT,
        &[(ME, [0.5, 1.0, 0.5])],
        15_000,
    );
    let id = wildlife.active_of_any(&MOB_KINDS)[0].0;
    wildlife.despawn(id);
    advance(&mut combat, &mut wildlife, &snap, NIGHT, &[], 16_000);
    assert!(combat.host.view().enemies.is_empty());
    assert_eq!(combat.host.view().kills, 0);
}

#[test]
fn pending_hits_keep_only_the_newest() {
    let (mut combat, _) = server(SEED);
    for i in 0..(MAX_PENDING_HITS as u64 + 3) {
        combat.push_hit(MobHit {
            at_ms: i,
            mob: 1,
            player: ME,
            damage: 2,
            attacker_pos_mm: [0, 5_000, 0],
            knockback_mm_s: [5_000, 2_770, 0],
        });
    }
    let hits = combat.take_hits();
    assert_eq!(hits.len(), MAX_PENDING_HITS);
    assert_eq!(hits[0].at_ms, 3);
}

#[test]
fn creative_players_are_never_chased_or_hit() {
    let (mut combat, mut wildlife) = server(SEED);
    let snap = terrain();
    combat.passive.insert(ME);
    for t in 1..=60 {
        advance(
            &mut combat,
            &mut wildlife,
            &snap,
            NIGHT,
            &[(ME, [0.5, 1.0, 0.5])],
            t * 1000,
        );
    }
    assert!(combat.host.view().spawn_counter >= 5, "照常在附近刷怪");
    assert!(combat.take_hits().is_empty(), "创造玩家不会被出手");
}
