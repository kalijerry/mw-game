use mw_ruins::{
    within_activation_radius, SpawnerConfig, SpawnerState, SpawnerTickOutcome, TrialKeyKind,
    TrialPhase, TrialSpawnerConfig, TrialSpawnerState, TrialTier, VaultKind, VaultLedger,
    VaultOpenError, SPAWNER_ACTIVATION_RADIUS,
};
use mw_world::{BlockPos, Coord};

#[test]
fn activation_radius_boundary_and_extreme_coords_do_not_overflow() {
    let origin = BlockPos::new(0, 64, 0);
    assert!(within_activation_radius(
        origin,
        BlockPos::new(16, 64, 0),
        SPAWNER_ACTIVATION_RADIUS
    ));
    assert!(!within_activation_radius(
        origin,
        BlockPos::new(17, 64, 0),
        SPAWNER_ACTIVATION_RADIUS
    ));
    // 9^2 + 9^2 + 9^2 = 243 <= 256
    assert!(within_activation_radius(
        origin,
        BlockPos::new(9, 73, 9),
        SPAWNER_ACTIVATION_RADIUS
    ));
    // 10^2 + 10^2 + 10^2 = 300 > 256
    assert!(!within_activation_radius(
        origin,
        BlockPos::new(10, 74, 10),
        SPAWNER_ACTIVATION_RADIUS
    ));
    assert!(!within_activation_radius(origin, origin, -1));

    // Extreme 64-bit coordinate bounds must never panic or wrap.
    let min_pos = BlockPos::new(Coord::MIN, Coord::MIN, Coord::MIN);
    let max_pos = BlockPos::new(Coord::MAX, Coord::MAX, Coord::MAX);
    assert!(!within_activation_radius(
        min_pos,
        max_pos,
        SPAWNER_ACTIVATION_RADIUS
    ));
    assert!(!within_activation_radius(min_pos, max_pos, Coord::MAX));
    assert!(within_activation_radius(
        min_pos,
        BlockPos::new(Coord::MIN + 16, Coord::MIN, Coord::MIN),
        SPAWNER_ACTIVATION_RADIUS
    ));
}

#[test]
fn generic_spawner_respects_light_cap_countdown_and_creative_switch() {
    let pos = BlockPos::new(1_000_000_000_000, 32, -1_000_000_000_000);
    let config = SpawnerConfig::new("base:cave_spider");
    assert!(!config.silk_touch_harvestable);

    let mut state = SpawnerState::new(pos, config, 42);
    assert!(!state.switch_entity("base:skeleton", false));
    assert_eq!(state.config.entity_kind, "base:cave_spider");
    assert!(state.switch_entity("base:skeleton", true));
    assert_eq!(state.config.entity_kind, "base:skeleton");

    let far_player = [BlockPos::new(pos.x + 20, pos.y, pos.z)];
    assert_eq!(
        state.tick(&far_player, 0, 0, 200),
        SpawnerTickOutcome::Inactive
    );

    let near_player = [BlockPos::new(pos.x + 8, pos.y, pos.z)];
    assert_eq!(
        state.tick(&near_player, 12, 0, 200),
        SpawnerTickOutcome::SuppressedByLight {
            light_level: 12,
            max_light_level: 7,
        }
    );
    assert_eq!(
        state.tick(&near_player, 0, 6, 200),
        SpawnerTickOutcome::SuppressedByCap {
            nearby_entities: 6,
            max_nearby_entities: 6,
        }
    );
    assert_eq!(
        state.tick(&near_player, 0, 4, 50),
        SpawnerTickOutcome::Waiting {
            remaining_ticks: 150,
        }
    );

    let spawned = state.tick(&near_player, 0, 4, 150);
    match &spawned {
        SpawnerTickOutcome::Spawned {
            entity_kind,
            count,
            next_delay_ticks,
        } => {
            assert_eq!(entity_kind, "base:skeleton");
            assert_eq!(*count, 2); // capped by max_nearby (6) - nearby (4)
            assert!((200..=800).contains(next_delay_ticks));
        }
        other => panic!("expected Spawned, got {other:?}"),
    }

    // Identical seed and inputs produce identical next delay.
    let mut replay = SpawnerState::new(pos, SpawnerConfig::new("base:skeleton"), 42);
    let replay_out = replay.tick(&near_player, 0, 4, 200);
    assert_eq!(spawned, replay_out);
}

#[test]
fn trial_spawner_scales_waves_and_completes_cooldown_cycle() {
    let pos = BlockPos::new(500, 12, -300);
    let cfg = TrialSpawnerConfig {
        cooldown_ticks: 100,
        ..TrialSpawnerConfig::default()
    };
    let mut trial = TrialSpawnerState::new(pos, cfg);

    assert_eq!(trial.scaled_waves(1, TrialTier::Standard), 2);
    assert_eq!(trial.scaled_mobs_per_wave(1, TrialTier::Standard), 2);
    assert_eq!(trial.scaled_total_mobs(1, TrialTier::Standard), 4);

    // 3 players add an extra wave and scale mobs per wave.
    assert_eq!(trial.scaled_waves(3, TrialTier::Standard), 3);
    assert_eq!(trial.scaled_mobs_per_wave(3, TrialTier::Standard), 4);
    assert_eq!(trial.scaled_total_mobs(3, TrialTier::Standard), 12);

    // Ominous adds another wave and 1.5x mobs per wave.
    assert_eq!(trial.scaled_waves(3, TrialTier::Ominous), 4);
    assert_eq!(trial.scaled_mobs_per_wave(3, TrialTier::Ominous), 6);
    assert_eq!(trial.scaled_total_mobs(3, TrialTier::Ominous), 24);

    assert!(trial.activate(&[101, 202, 202], TrialTier::Ominous));
    assert!(!trial.activate(&[303], TrialTier::Standard));
    assert_eq!(
        trial.phase,
        TrialPhase::Active {
            current_wave: 1,
            total_waves: 3,
            remaining_in_wave: 5, // (2 + 1) * 1.5 = 4.5 -> ceil 5
        }
    );

    assert_eq!(
        trial.record_defeat(5),
        TrialPhase::Active {
            current_wave: 2,
            total_waves: 3,
            remaining_in_wave: 5,
        }
    );
    assert_eq!(
        trial.record_defeat(5),
        TrialPhase::Active {
            current_wave: 3,
            total_waves: 3,
            remaining_in_wave: 5,
        }
    );
    assert_eq!(
        trial.record_defeat(5),
        TrialPhase::Rewarding {
            keys_to_eject: 2,
            key_kind: TrialKeyKind::OminousTrialKey,
        }
    );
    assert_eq!(
        trial.claim_reward_eject(),
        Some((TrialKeyKind::OminousTrialKey, 2))
    );
    assert_eq!(trial.claim_reward_eject(), None);
    assert_eq!(
        trial.tick_cooldown(40),
        TrialPhase::Cooldown {
            remaining_ticks: 60,
        }
    );
    assert_eq!(trial.tick_cooldown(60), TrialPhase::WaitingForPlayers);
    assert!(trial.participants.is_empty());
}

#[test]
fn vault_ledger_enforces_key_match_and_once_per_player() {
    let pos = BlockPos::new(-80, 10, 80);
    let mut standard = VaultLedger::new(pos, VaultKind::Standard);
    let mut ominous = VaultLedger::new(pos, VaultKind::Ominous);

    assert_eq!(
        standard.try_open(1, TrialKeyKind::OminousTrialKey),
        Err(VaultOpenError::WrongKey {
            expected: TrialKeyKind::TrialKey,
            provided: TrialKeyKind::OminousTrialKey,
        })
    );
    assert_eq!(standard.try_open(1, TrialKeyKind::TrialKey), Ok(()));
    assert_eq!(
        standard.try_open(1, TrialKeyKind::TrialKey),
        Err(VaultOpenError::AlreadyClaimed { player_id: 1 })
    );
    assert_eq!(standard.try_open(2, TrialKeyKind::TrialKey), Ok(()));
    assert!(standard.has_claimed(1));
    assert!(standard.has_claimed(2));
    assert!(!standard.has_claimed(3));
    assert_eq!(standard.claimed_count(), 2);
    assert_eq!(standard.claimed_ids(), vec![1, 2]);

    assert_eq!(
        ominous.try_open(1, TrialKeyKind::TrialKey),
        Err(VaultOpenError::WrongKey {
            expected: TrialKeyKind::OminousTrialKey,
            provided: TrialKeyKind::TrialKey,
        })
    );
    assert_eq!(ominous.try_open(1, TrialKeyKind::OminousTrialKey), Ok(()));
}
