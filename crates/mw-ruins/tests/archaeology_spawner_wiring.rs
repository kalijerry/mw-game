//! 跨模块集成测试：地下遗迹锚点 → 刷怪笼 / 试炼密室波次与宝库 → 考古刷掘与战利品提取。
//! 全部世界坐标使用 64 位 [`Coord`] / [`BlockPos`]，无墙钟、线程或文件 I/O。

use mw_ruins::underground_loot::{
    heavy_core_chance_bps, roll_site_loot, underground_loot_table, validate_underground_tables,
    HEAVY_CORE_ITEM,
};
use mw_ruins::underground_sites::{
    locate_nearest_underground_site, site_contains_pos, underground_anchors_in,
    underground_site_bbox, UndergroundSiteKind,
};
use mw_ruins::{
    roll_excavation_drop, within_activation_radius, ArchaeologySiteState, BreakCause, BrushOutcome,
    SeededRolls, SiteStatus, SpawnerConfig, SpawnerState, SpawnerTickOutcome, SuspiciousMaterial,
    TrialKeyKind, TrialPhase, TrialSpawnerConfig, TrialSpawnerState, TrialTier, VaultKind,
    VaultLedger, VaultOpenError, SPAWNER_ACTIVATION_RADIUS,
};
use mw_world::{BlockPos, Coord};

const SEED: i64 = 0x0000_6260_CAFE_BABE;
const FAR_POS_ORIGIN: [Coord; 2] = [2_500_000_000_000, -1_750_000_000_000];
const FAR_NEG_ORIGIN: [Coord; 2] = [-4_200_000_000_000, 3_100_000_000_000];

#[test]
fn dungeon_anchor_wires_spawner_lifecycle_and_chest_loot() {
    let anchor =
        locate_nearest_underground_site(UndergroundSiteKind::Dungeon, SEED, FAR_POS_ORIGIN, 1_200)
            .expect("far positive region should contain a dungeon anchor");
    let (min, max) = underground_site_bbox(&anchor);
    let spawner_pos = BlockPos::new(anchor.pos.x, anchor.pos.y + 1, anchor.pos.z);
    assert!(site_contains_pos(&anchor, spawner_pos));
    assert!(site_contains_pos(&anchor, min) && site_contains_pos(&anchor, max));

    let mut spawner = SpawnerState::new(spawner_pos, SpawnerConfig::new("base:skeleton"), SEED);
    assert!(!spawner.switch_entity("base:cave_spider", false));
    assert_eq!(spawner.config.entity_kind, "base:skeleton");

    let outside = BlockPos::new(
        spawner_pos.x + SPAWNER_ACTIVATION_RADIUS + 1,
        spawner_pos.y,
        spawner_pos.z,
    );
    let inside = BlockPos::new(spawner_pos.x + 6, spawner_pos.y, spawner_pos.z - 6);
    assert!(!within_activation_radius(
        spawner_pos,
        outside,
        SPAWNER_ACTIVATION_RADIUS
    ));
    assert!(within_activation_radius(
        spawner_pos,
        inside,
        SPAWNER_ACTIVATION_RADIUS
    ));

    assert_eq!(
        spawner.tick(&[outside], 0, 0, 200),
        SpawnerTickOutcome::Inactive
    );
    assert_eq!(
        spawner.tick(&[inside], 9, 0, 200),
        SpawnerTickOutcome::SuppressedByLight {
            light_level: 9,
            max_light_level: 7,
        }
    );
    assert_eq!(
        spawner.tick(&[inside], 0, 6, 200),
        SpawnerTickOutcome::SuppressedByCap {
            nearby_entities: 6,
            max_nearby_entities: 6,
        }
    );
    assert_eq!(
        spawner.tick(&[inside], 0, 3, 120),
        SpawnerTickOutcome::Waiting {
            remaining_ticks: 80,
        }
    );

    let first_spawn = spawner.tick(&[inside], 0, 3, 80);
    assert!(matches!(
        first_spawn,
        SpawnerTickOutcome::Spawned {
            count: 3,
            next_delay_ticks: 200..=800,
            ..
        }
    ));

    let mut replay = SpawnerState::new(spawner_pos, SpawnerConfig::new("base:skeleton"), SEED);
    assert_eq!(replay.tick(&[inside], 0, 3, 200), first_spawn);

    let rolls = SeededRolls { seed: SEED };
    let chest = roll_site_loot(&anchor, &rolls, 0, TrialTier::Standard);
    assert_eq!(
        chest,
        roll_site_loot(&anchor, &rolls, 0, TrialTier::Standard)
    );
    assert!(!chest.is_empty() && chest.iter().all(|s| s.count > 0));
}

#[test]
fn trial_chamber_anchor_wires_waves_keys_vault_ledger_and_tier_loot() {
    assert!(validate_underground_tables().is_empty());
    let anchor = locate_nearest_underground_site(
        UndergroundSiteKind::TrialChamber,
        SEED,
        FAR_NEG_ORIGIN,
        2_000,
    )
    .expect("far negative region should contain a trial chamber anchor");
    let spawner_pos = BlockPos::new(anchor.pos.x, anchor.pos.y + 2, anchor.pos.z);
    let vault_pos = BlockPos::new(anchor.pos.x + 4, anchor.pos.y + 2, anchor.pos.z);
    assert!(site_contains_pos(&anchor, spawner_pos) && site_contains_pos(&anchor, vault_pos));

    let cfg = TrialSpawnerConfig {
        cooldown_ticks: 160,
        ..TrialSpawnerConfig::default()
    };
    let mut trial = TrialSpawnerState::new(spawner_pos, cfg);
    assert!(!trial.activate(&[], TrialTier::Standard));
    assert_eq!(trial.claim_reward_eject(), None);

    // Ominous trial with 2 distinct players (duplicate ID ignored).
    assert!(trial.activate(&[11, 22, 11], TrialTier::Ominous));
    assert!(!trial.activate(&[33], TrialTier::Standard));
    let waves = trial.scaled_waves(2, TrialTier::Ominous);
    let mobs = trial.scaled_mobs_per_wave(2, TrialTier::Ominous);
    assert_eq!((waves, mobs), (3, 5));

    for w in 1..=waves {
        let phase = trial.record_defeat(mobs);
        let expected = if w < waves {
            TrialPhase::Active {
                current_wave: w + 1,
                total_waves: waves,
                remaining_in_wave: mobs,
            }
        } else {
            TrialPhase::Rewarding {
                keys_to_eject: 2,
                key_kind: TrialKeyKind::OminousTrialKey,
            }
        };
        assert_eq!(phase, expected);
    }

    let (ejected_key, key_count) = trial.claim_reward_eject().expect("should eject keys");
    assert_eq!((ejected_key, key_count), (TrialKeyKind::OminousTrialKey, 2));
    assert_eq!(trial.claim_reward_eject(), None);

    let mut standard_vault = VaultLedger::new(vault_pos, VaultKind::Standard);
    let mut ominous_vault = VaultLedger::new(vault_pos, VaultKind::Ominous);
    assert_eq!(
        standard_vault.try_open(11, ejected_key),
        Err(VaultOpenError::WrongKey {
            expected: TrialKeyKind::TrialKey,
            provided: TrialKeyKind::OminousTrialKey,
        })
    );
    assert_eq!(ominous_vault.try_open(11, ejected_key), Ok(()));
    assert_eq!(ominous_vault.try_open(22, ejected_key), Ok(()));
    assert_eq!(
        ominous_vault.try_open(11, ejected_key),
        Err(VaultOpenError::AlreadyClaimed { player_id: 11 })
    );
    assert_eq!(ominous_vault.claimed_ids(), vec![11, 22]);

    let rolls = SeededRolls { seed: SEED };
    let std_table = underground_loot_table(UndergroundSiteKind::TrialChamber, TrialTier::Standard);
    let omn_table = underground_loot_table(UndergroundSiteKind::TrialChamber, TrialTier::Ominous);
    assert_eq!(heavy_core_chance_bps(std_table), 0);
    assert!(heavy_core_chance_bps(omn_table) > 0);

    let omn_loot = roll_site_loot(&anchor, &rolls, 0, TrialTier::Ominous);
    assert_eq!(
        omn_loot,
        roll_site_loot(&anchor, &rolls, 0, TrialTier::Ominous)
    );
    assert!(!omn_loot.is_empty());
    let std_loot = roll_site_loot(&anchor, &rolls, 0, TrialTier::Standard);
    assert!(!std_loot.iter().any(|s| s.item == HEAVY_CORE_ITEM));

    assert_eq!(
        trial.tick_cooldown(60),
        TrialPhase::Cooldown {
            remaining_ticks: 100,
        }
    );
    assert_eq!(trial.tick_cooldown(100), TrialPhase::WaitingForPlayers);
    assert!(trial.participants.is_empty());
}

#[test]
fn ancient_road_anchor_wires_archaeology_brush_exhaustion_and_shatter() {
    let anchor = locate_nearest_underground_site(
        UndergroundSiteKind::AncientRoadRuins,
        SEED,
        FAR_POS_ORIGIN,
        1_800,
    )
    .expect("far positive region should contain an ancient road ruins anchor");
    let (min, max) = underground_site_bbox(&anchor);
    let sand_pos = BlockPos::new(min.x + 2, anchor.pos.y + 1, min.z + 2);
    let gravel_pos = BlockPos::new(max.x - 2, anchor.pos.y + 1, max.z - 2);
    assert!(site_contains_pos(&anchor, sand_pos) && site_contains_pos(&anchor, gravel_pos));

    let mut sand = ArchaeologySiteState::new(sand_pos, SuspiciousMaterial::SuspiciousSand, SEED);
    assert_eq!(
        sand.brush_tick(24),
        BrushOutcome::InProgress {
            progress_ticks: 24,
            required_ticks: 96,
            stage: 1,
        }
    );
    assert_eq!(
        sand.release_tick(4),
        BrushOutcome::InProgress {
            progress_ticks: 16,
            required_ticks: 96,
            stage: 0,
        }
    );
    sand.reset_progress();
    assert_eq!(sand.progress_ticks, 0);

    let expected = roll_excavation_drop(SEED, sand_pos, SuspiciousMaterial::SuspiciousSand);
    assert_eq!(sand.brush_tick(96), BrushOutcome::Unearthed(expected));
    assert_eq!(sand.status, SiteStatus::Unearthed);
    assert_eq!(sand.brush_tick(12), BrushOutcome::AlreadyEmpty);
    assert_eq!(sand.release_tick(10), BrushOutcome::AlreadyEmpty);
    assert_eq!(
        sand.break_or_drop(BreakCause::FluidWash),
        BrushOutcome::AlreadyEmpty
    );

    let mut gravel =
        ArchaeologySiteState::new(gravel_pos, SuspiciousMaterial::SuspiciousGravel, SEED)
            .with_required_ticks(0);
    assert_eq!(gravel.required_ticks, 1);
    assert_eq!(
        gravel.break_or_drop(BreakCause::FallImpact),
        BrushOutcome::Shattered
    );
    assert_eq!(gravel.status, SiteStatus::Shattered);
    assert_eq!(gravel.brush_tick(10), BrushOutcome::Shattered);
    assert_eq!(gravel.release_tick(5), BrushOutcome::Shattered);

    let rolls = SeededRolls { seed: SEED };
    let cache = roll_site_loot(&anchor, &rolls, 0, TrialTier::Standard);
    assert_eq!(
        cache,
        roll_site_loot(&anchor, &rolls, 0, TrialTier::Standard)
    );
    assert!(!cache.is_empty());
}

#[test]
fn extreme_64bit_coord_and_invalid_query_boundaries_reject_safely() {
    let min_pair = [Coord::MIN, Coord::MIN];
    let max_pair = [Coord::MAX, Coord::MAX];
    assert!(
        underground_anchors_in(UndergroundSiteKind::Dungeon, SEED, min_pair, max_pair).is_empty()
    );
    assert!(underground_anchors_in(
        UndergroundSiteKind::TrialChamber,
        SEED,
        [100, 100],
        [-100, -100],
    )
    .is_empty());
    assert_eq!(
        locate_nearest_underground_site(UndergroundSiteKind::AncientRoadRuins, SEED, [0, 0], -5),
        None
    );

    let min_pos = BlockPos::new(Coord::MIN, Coord::MIN, Coord::MIN);
    let max_pos = BlockPos::new(Coord::MAX, Coord::MAX, Coord::MAX);
    assert!(!within_activation_radius(
        min_pos,
        max_pos,
        SPAWNER_ACTIVATION_RADIUS
    ));
    let neg_arch_pos = BlockPos::new(Coord::MIN + 7, -32, Coord::MIN + 13);
    let mut neg_arch =
        ArchaeologySiteState::new(neg_arch_pos, SuspiciousMaterial::SuspiciousGravel, SEED);
    let expected = roll_excavation_drop(SEED, neg_arch_pos, SuspiciousMaterial::SuspiciousGravel);
    assert_eq!(neg_arch.brush_tick(96), BrushOutcome::Unearthed(expected));
    assert_eq!(neg_arch.brush_tick(1), BrushOutcome::AlreadyEmpty);
}
