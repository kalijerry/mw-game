use mw_combat::deep_warden::{
    compute_sonic_blast, spherical_distance_sq, DeepWardenEvent, DeepWardenPhase, DeepWardenState,
    DeepWardenVibrationKind, VibrationEvent, WarningTracker,
    DEEP_WARDEN_ANGER_DECAY_INTERVAL_TICKS, DEEP_WARDEN_BURROW_TICKS, DEEP_WARDEN_DARKNESS_RADIUS,
    DEEP_WARDEN_EMERGE_TICKS, DEEP_WARDEN_ENRAGED_THRESHOLD, DEEP_WARDEN_IDLE_BURROW_TICKS,
    DEEP_WARDEN_LISTEN_RADIUS, DEEP_WARDEN_MAX_ANGER, DEEP_WARDEN_MAX_WARNING_LEVEL,
    DEEP_WARDEN_SNIFF_ANGER, DEEP_WARDEN_SONIC_CHARGE_TICKS, DEEP_WARDEN_SONIC_COOLDOWN_TICKS,
    DEEP_WARDEN_SONIC_DAMAGE, DEEP_WARDEN_SONIC_KNOCKBACK_H_BPS, DEEP_WARDEN_SONIC_KNOCKBACK_V_BPS,
    DEEP_WARDEN_SONIC_RANGE, DEEP_WARDEN_WARNING_DECAY_TICKS,
};
use mw_coord::Coord;

fn vib(
    source_id: u64,
    pos: [Coord; 3],
    kind: DeepWardenVibrationKind,
    occluded: bool,
) -> VibrationEvent {
    VibrationEvent {
        source_id,
        pos,
        kind,
        occluded,
    }
}

#[test]
fn warning_tracker_clamps_and_decays_deterministically() {
    let mut tracker = WarningTracker::new(DEEP_WARDEN_WARNING_DECAY_TICKS);
    assert_eq!(tracker.level, 0);
    assert!(!tracker.record_shriek());
    assert!(!tracker.record_shriek());
    assert!(!tracker.record_shriek());
    assert!(tracker.record_shriek());
    assert_eq!(tracker.level, DEEP_WARDEN_MAX_WARNING_LEVEL);
    assert!(tracker.record_shriek());
    assert_eq!(tracker.level, DEEP_WARDEN_MAX_WARNING_LEVEL);

    tracker.advance_ticks(DEEP_WARDEN_WARNING_DECAY_TICKS - 1);
    assert_eq!(tracker.level, 4);
    tracker.advance_ticks(1);
    assert_eq!(tracker.level, 3);
    tracker.advance_ticks(DEEP_WARDEN_WARNING_DECAY_TICKS * 5);
    assert_eq!(tracker.level, 0);
}

#[test]
fn shriek_four_times_emerges_then_investigates_and_burrows() {
    let origin: [Coord; 3] = [100, -40, 200];
    let mut warden = DeepWardenState::new(origin);
    assert_eq!(warden.phase, DeepWardenPhase::Dormant);
    assert!(!warden.is_in_darkness_aura(origin));

    let shriek = vib(
        7,
        [102, -40, 200],
        DeepWardenVibrationKind::ShriekTrigger,
        false,
    );
    for _ in 0..3 {
        let ev = warden.record_shriek(shriek);
        assert!(ev.is_empty());
        assert_eq!(warden.phase, DeepWardenPhase::Dormant);
    }

    let ev = warden.record_shriek(shriek);
    assert_eq!(ev, vec![DeepWardenEvent::StartedEmerging]);
    assert!(matches!(
        warden.phase,
        DeepWardenPhase::Emerging {
            remaining_ticks: DEEP_WARDEN_EMERGE_TICKS
        }
    ));
    assert!(warden.is_in_darkness_aura([100 + Coord::from(DEEP_WARDEN_DARKNESS_RADIUS), -40, 200]));
    assert!(!warden.is_in_darkness_aura([
        100 + Coord::from(DEEP_WARDEN_DARKNESS_RADIUS) + 1,
        -40,
        200
    ]));

    let ev = warden.advance_ticks(u64::from(DEEP_WARDEN_EMERGE_TICKS));
    assert_eq!(ev, vec![DeepWardenEvent::FinishedEmerging]);
    assert!(matches!(
        warden.phase,
        DeepWardenPhase::Investigating { .. }
    ));

    // 等愤怒完全衰减且超过闲置时长，进入钻地并返回蛰伏。
    let ev = warden.advance_ticks(u64::from(DEEP_WARDEN_IDLE_BURROW_TICKS));
    assert_eq!(ev, vec![DeepWardenEvent::StartedBurrowing]);
    assert!(matches!(
        warden.phase,
        DeepWardenPhase::Burrowing {
            remaining_ticks: DEEP_WARDEN_BURROW_TICKS
        }
    ));
    assert!(!warden.is_in_darkness_aura(origin));

    let ev = warden.advance_ticks(u64::from(DEEP_WARDEN_BURROW_TICKS));
    assert_eq!(ev, vec![DeepWardenEvent::ReturnedDormant]);
    assert_eq!(warden.phase, DeepWardenPhase::Dormant);
    assert!(warden.anger_by_target.is_empty());
}

#[test]
fn anger_accumulates_clamps_decays_and_triggers_chase() {
    let origin: [Coord; 3] = [0, 0, 0];
    let mut warden = DeepWardenState::new(origin);
    warden.phase = DeepWardenPhase::Investigating {
        target_pos: origin,
        idle_remaining_ticks: DEEP_WARDEN_IDLE_BURROW_TICKS,
    };

    let blocked = vib(1, [2, 0, 0], DeepWardenVibrationKind::Projectile, true);
    assert!(warden.on_vibration(blocked).is_empty());
    assert_eq!(warden.anger_for(1), 0);

    let far = vib(
        1,
        [Coord::from(DEEP_WARDEN_LISTEN_RADIUS) + 1, 0, 0],
        DeepWardenVibrationKind::Projectile,
        false,
    );
    assert!(warden.on_vibration(far).is_empty());
    assert_eq!(warden.anger_for(1), 0);

    let sniff_ev = warden.sniff_target(1, [10, 0, 0]);
    assert!(sniff_ev.is_empty());
    assert_eq!(warden.anger_for(1), DEEP_WARDEN_SNIFF_ANGER);

    let hit_ev = warden.on_vibration(vib(
        1,
        [4, 0, 0],
        DeepWardenVibrationKind::Projectile,
        false,
    ));
    assert!(hit_ev.is_empty());
    assert_eq!(warden.anger_for(1), 70);

    let enraged_ev = warden.on_vibration(vib(1, [4, 0, 0], DeepWardenVibrationKind::Step, false));
    assert_eq!(
        enraged_ev,
        vec![DeepWardenEvent::EnteredChasing { target_id: 1 }]
    );
    assert_eq!(warden.phase, DeepWardenPhase::Chasing { target_id: 1 });
    assert_eq!(warden.anger_for(1), 85);

    // 多次刺激封顶 150。
    for _ in 0..4 {
        warden.on_vibration(vib(
            1,
            [4, 0, 0],
            DeepWardenVibrationKind::Projectile,
            false,
        ));
    }
    assert_eq!(warden.anger_for(1), DEEP_WARDEN_MAX_ANGER);

    // 衰减到阈值以下退回 Investigating。
    let drops = u64::from(DEEP_WARDEN_MAX_ANGER - DEEP_WARDEN_ENRAGED_THRESHOLD + 1);
    warden.advance_ticks(drops * DEEP_WARDEN_ANGER_DECAY_INTERVAL_TICKS);
    assert_eq!(warden.anger_for(1), DEEP_WARDEN_ENRAGED_THRESHOLD - 1);
    assert!(matches!(
        warden.phase,
        DeepWardenPhase::Investigating { .. }
    ));
}

#[test]
fn sonic_charge_and_through_wall_blast_with_extreme_coords() {
    let origin: [Coord; 3] = [Coord::MAX - 50, Coord::MIN + 50, 0];
    let target: [Coord; 3] = [origin[0] + 10, origin[1], origin[2]];

    // 极值跨越不溢出且返回 None。
    assert_eq!(
        spherical_distance_sq([Coord::MIN, 0, 0], [Coord::MAX, 0, 0], 100),
        None
    );

    let mut warden = DeepWardenState::new(origin);
    warden.phase = DeepWardenPhase::Chasing { target_id: 42 };
    warden.anger_by_target.insert(42, 120);

    let started = warden.try_start_sonic_charge(target);
    assert_eq!(
        started,
        Some(DeepWardenEvent::StartedSonicCharge { target_id: 42 })
    );
    assert!(matches!(
        warden.phase,
        DeepWardenPhase::SonicCharging {
            target_id: 42,
            charge_remaining_ticks: DEEP_WARDEN_SONIC_CHARGE_TICKS
        }
    ));

    let ev = warden.advance_ticks(u64::from(DEEP_WARDEN_SONIC_CHARGE_TICKS));
    assert_eq!(ev.len(), 1);
    match ev[0] {
        DeepWardenEvent::SonicBlastFired(hit) => {
            assert!(hit.ignores_walls);
            assert_eq!(hit.damage, DEEP_WARDEN_SONIC_DAMAGE);
            assert_eq!(hit.distance_sq, 100);
            assert_eq!(
                hit.knockback_bps[0],
                i64::from(DEEP_WARDEN_SONIC_KNOCKBACK_H_BPS)
            );
            assert_eq!(
                hit.knockback_bps[1],
                i64::from(DEEP_WARDEN_SONIC_KNOCKBACK_V_BPS)
            );
            assert_eq!(hit.knockback_bps[2], 0);
        }
        other => panic!("unexpected event: {other:?}"),
    }
    assert_eq!(
        warden.sonic_cooldown_ticks,
        DEEP_WARDEN_SONIC_COOLDOWN_TICKS
    );
    assert_eq!(warden.phase, DeepWardenPhase::Chasing { target_id: 42 });
    assert_eq!(warden.try_start_sonic_charge(target), None);

    // 零距离音爆只施加垂直击退且不除零。
    let zero_hit = compute_sonic_blast(
        origin,
        origin,
        DEEP_WARDEN_SONIC_RANGE,
        DEEP_WARDEN_SONIC_DAMAGE,
        DEEP_WARDEN_SONIC_KNOCKBACK_H_BPS,
        DEEP_WARDEN_SONIC_KNOCKBACK_V_BPS,
    )
    .expect("zero-distance hit");
    assert_eq!(
        zero_hit.knockback_bps,
        [0, i64::from(DEEP_WARDEN_SONIC_KNOCKBACK_V_BPS), 0]
    );
}

#[test]
fn defeat_locks_state_and_serde_roundtrip() {
    let origin: [Coord; 3] = [10, 20, 30];
    let mut warden = DeepWardenState::new(origin);
    warden.phase = DeepWardenPhase::Investigating {
        target_pos: origin,
        idle_remaining_ticks: DEEP_WARDEN_IDLE_BURROW_TICKS,
    };

    let ev = warden.apply_damage(100, Some((9, [12, 20, 30])));
    assert_eq!(ev, vec![DeepWardenEvent::EnteredChasing { target_id: 9 }]);
    assert_eq!(warden.health, 400);

    let json = serde_json::to_string(&warden).expect("serialize");
    let decoded: DeepWardenState = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(decoded, warden);

    let kill = warden.apply_damage(999, Some((9, [12, 20, 30])));
    assert_eq!(kill, vec![DeepWardenEvent::Defeated]);
    assert!(warden.is_defeated());
    assert!(warden.advance_ticks(100).is_empty());
    assert!(warden
        .on_vibration(vib(9, [12, 20, 30], DeepWardenVibrationKind::Step, false))
        .is_empty());
    assert!(warden.apply_damage(50, Some((9, [12, 20, 30]))).is_empty());
}
