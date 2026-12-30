use mw_world::void_sanctum::{
    is_in_outer_island_zone, is_pos_in_outer_island_zone, outer_gate_angle_rad,
    outer_gate_ring_pos, outer_island_target_pos, resummon_pillar_positions,
    unlocked_outer_gate_count, validate_resummon_pillars, ResummonError, SanctumClearLedger,
    SANCTUM_MAX_OUTER_GATES, SANCTUM_OUTER_GATE_RING_RADIUS, SANCTUM_OUTER_ISLAND_MIN_RADIUS,
    SANCTUM_OUTER_TARGET_DEFAULT_RADIUS, SANCTUM_OUTER_TARGET_DEFAULT_Y,
};
use mw_world::void_sanctum_items::{
    evaluate_shell_turret_split, shell_turret_float_ticks_on_hit, step_shell_turret_cooldown,
    warp_fruit_candidate_offsets, warp_fruit_target_positions, ProjectileKind, ShellTurretState,
    TurretSplitOutcome, SHELL_TURRET_FLOAT_TICKS, SHELL_TURRET_MAX_DENSITY_NEARBY,
    SHELL_TURRET_MAX_HEALTH, SHELL_TURRET_SPLIT_COOLDOWN_TICKS, WARP_FRUIT_MAX_ATTEMPTS,
    WARP_FRUIT_MAX_HORIZONTAL_RANGE, WARP_FRUIT_MAX_VERTICAL_RANGE,
};
use mw_world::{BlockPos, Coord, HORIZONTAL_LIMIT};

#[test]
fn resummon_pillars_accept_exact_ring_and_reject_invalid_layouts() {
    let center = BlockPos::new(0, 64, 0);
    let ring = resummon_pillar_positions(center);
    assert_eq!(ring.len(), 4);
    assert_eq!(validate_resummon_pillars(center, &ring, false), Ok(()));

    let reversed = [ring[3], ring[2], ring[1], ring[0]];
    assert_eq!(validate_resummon_pillars(center, &reversed, false), Ok(()));

    assert_eq!(
        validate_resummon_pillars(center, &ring, true),
        Err(ResummonError::AlreadyActive)
    );
    assert_eq!(
        validate_resummon_pillars(center, &ring[..3], false),
        Err(ResummonError::WrongPillarCount {
            expected: 4,
            got: 3
        })
    );

    let dup = [ring[0], ring[1], ring[2], ring[0]];
    assert_eq!(
        validate_resummon_pillars(center, &dup, false),
        Err(ResummonError::DuplicatePillar(ring[0]))
    );

    let wrong_y = BlockPos::new(ring[3].x, ring[3].y + 1, ring[3].z);
    let bad_h = [ring[0], ring[1], ring[2], wrong_y];
    assert_eq!(
        validate_resummon_pillars(center, &bad_h, false),
        Err(ResummonError::WrongHeight {
            expected: center.y,
            got: wrong_y.y
        })
    );

    let off = BlockPos::new(ring[3].x + 2, ring[3].y, ring[3].z);
    let bad_pos = [ring[0], ring[1], ring[2], off];
    assert_eq!(
        validate_resummon_pillars(center, &bad_pos, false),
        Err(ResummonError::MisalignedPillar(off))
    );
}

#[test]
fn clear_ledger_is_idempotent_and_caps_outer_gates_at_twenty() {
    let mut ledger = SanctumClearLedger::new();
    assert!(!ledger.first_clear_done());
    assert_eq!(ledger.first_clear_run_id(), None);
    assert_eq!(ledger.unlocked_gates(), 0);

    let first = ledger.record_defeat(101);
    assert!(first.is_first_clear);
    assert_eq!(first.unlocked_gate_index, Some(0));
    assert_eq!(first.total_clears, 1);
    assert_eq!(first.unlocked_gates, 1);
    assert_eq!(ledger.first_clear_run_id(), Some(101));

    for run in 2..=20u64 {
        let rec = ledger.record_defeat(100 + run);
        assert!(!rec.is_first_clear);
        assert_eq!(rec.unlocked_gate_index, Some((run - 1) as usize));
        assert_eq!(rec.total_clears, run);
        assert_eq!(rec.unlocked_gates, run as usize);
        assert_eq!(ledger.first_clear_run_id(), Some(101));
    }

    let overflow = ledger.record_defeat(999);
    assert!(!overflow.is_first_clear);
    assert_eq!(overflow.unlocked_gate_index, None);
    assert_eq!(overflow.total_clears, 21);
    assert_eq!(overflow.unlocked_gates, SANCTUM_MAX_OUTER_GATES);
    assert_eq!(unlocked_outer_gate_count(0), 0);
    assert_eq!(unlocked_outer_gate_count(7), 7);
    assert_eq!(unlocked_outer_gate_count(999), SANCTUM_MAX_OUTER_GATES);
}

#[test]
fn outer_gate_angles_ring_positions_and_island_zone_are_deterministic() {
    let origin = BlockPos::new(0, 64, 0);
    assert!(outer_gate_angle_rad(SANCTUM_MAX_OUTER_GATES).is_none());
    assert!(outer_gate_ring_pos(SANCTUM_MAX_OUTER_GATES, origin, 64).is_none());
    assert!(outer_gate_ring_pos(0, origin, 0).is_none());
    assert!(outer_island_target_pos(0, SANCTUM_OUTER_ISLAND_MIN_RADIUS - 1, 64).is_none());

    let mut seen_gates = Vec::with_capacity(SANCTUM_MAX_OUTER_GATES);
    for slot in 0..SANCTUM_MAX_OUTER_GATES {
        let angle = outer_gate_angle_rad(slot).expect("valid angle");
        assert!((0.0..std::f64::consts::TAU).contains(&angle));

        let gate_pos = outer_gate_ring_pos(slot, origin, SANCTUM_OUTER_GATE_RING_RADIUS)
            .expect("valid ring gate pos");
        assert!(!seen_gates.contains(&gate_pos));
        seen_gates.push(gate_pos);

        let target = outer_island_target_pos(
            slot,
            SANCTUM_OUTER_TARGET_DEFAULT_RADIUS,
            SANCTUM_OUTER_TARGET_DEFAULT_Y,
        )
        .expect("valid outer island target");
        assert!(is_pos_in_outer_island_zone(target));
        assert_eq!(target.y, SANCTUM_OUTER_TARGET_DEFAULT_Y);
    }

    assert!(!is_in_outer_island_zone(0, 0));
    assert!(!is_in_outer_island_zone(999, 0));
    assert!(is_in_outer_island_zone(1000, 0));
    assert!(is_in_outer_island_zone(-1000, 0));
    assert!(is_in_outer_island_zone(708, 708));
    assert!(is_in_outer_island_zone(Coord::MAX, 0));
    assert!(is_in_outer_island_zone(Coord::MIN, 0));
}

#[test]
fn warp_fruit_offsets_are_deterministic_bounded_and_clamped() {
    let a = warp_fruit_candidate_offsets(42, 100, WARP_FRUIT_MAX_ATTEMPTS + 8);
    let b = warp_fruit_candidate_offsets(42, 100, WARP_FRUIT_MAX_ATTEMPTS);
    assert_eq!(a, b);
    assert_eq!(a.len(), WARP_FRUIT_MAX_ATTEMPTS);

    for [dx, dy, dz] in &a {
        assert!(dx.abs() <= WARP_FRUIT_MAX_HORIZONTAL_RANGE);
        assert!(dy.abs() <= WARP_FRUIT_MAX_VERTICAL_RANGE);
        assert!(dz.abs() <= WARP_FRUIT_MAX_HORIZONTAL_RANGE);
        assert!(!(*dx == 0 && *dy == 0 && *dz == 0));
    }

    let c = warp_fruit_candidate_offsets(42, 101, WARP_FRUIT_MAX_ATTEMPTS);
    assert_ne!(a, c);

    let edge = BlockPos::new(HORIZONTAL_LIMIT, 64, -HORIZONTAL_LIMIT);
    for pos in warp_fruit_target_positions(edge, 99, 7, 8) {
        assert!(pos.x >= -HORIZONTAL_LIMIT && pos.x <= HORIZONTAL_LIMIT);
        assert!(pos.z >= -HORIZONTAL_LIMIT && pos.z <= HORIZONTAL_LIMIT);
    }
}

#[test]
fn shell_turret_float_ticks_and_split_proliferation_rules() {
    assert_eq!(
        shell_turret_float_ticks_on_hit(ProjectileKind::ShellTurretBolt, false),
        SHELL_TURRET_FLOAT_TICKS
    );
    assert_eq!(
        shell_turret_float_ticks_on_hit(ProjectileKind::ShellTurretBolt, true),
        0
    );
    assert_eq!(
        shell_turret_float_ticks_on_hit(ProjectileKind::Other, false),
        0
    );

    let mut state = ShellTurretState {
        hp: SHELL_TURRET_MAX_HEALTH,
        max_hp: SHELL_TURRET_MAX_HEALTH,
        shell_open: true,
        split_cooldown_ticks: 0,
        nearby_same_kind: 1,
    };
    assert_eq!(
        evaluate_shell_turret_split(ProjectileKind::ShellTurretBolt, &state),
        TurretSplitOutcome::Split {
            child_hp: SHELL_TURRET_MAX_HEALTH,
            cooldown_ticks: SHELL_TURRET_SPLIT_COOLDOWN_TICKS
        }
    );
    assert_eq!(
        evaluate_shell_turret_split(ProjectileKind::Other, &state),
        TurretSplitOutcome::WrongProjectile
    );

    state.shell_open = false;
    assert_eq!(
        evaluate_shell_turret_split(ProjectileKind::ShellTurretBolt, &state),
        TurretSplitOutcome::TargetClosed
    );
    state.shell_open = true;

    state.split_cooldown_ticks = 5;
    assert_eq!(
        evaluate_shell_turret_split(ProjectileKind::ShellTurretBolt, &state),
        TurretSplitOutcome::OnCooldown
    );
    step_shell_turret_cooldown(&mut state, 10);
    assert_eq!(state.split_cooldown_ticks, 0);

    state.nearby_same_kind = SHELL_TURRET_MAX_DENSITY_NEARBY;
    assert_eq!(
        evaluate_shell_turret_split(ProjectileKind::ShellTurretBolt, &state),
        TurretSplitOutcome::DensityCapReached
    );
    state.nearby_same_kind = 1;

    state.hp = SHELL_TURRET_MAX_HEALTH / 2 - 1;
    assert_eq!(
        evaluate_shell_turret_split(ProjectileKind::ShellTurretBolt, &state),
        TurretSplitOutcome::HealthTooLow
    );
}
