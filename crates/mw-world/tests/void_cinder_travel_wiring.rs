//! 炽隙维度 1:8 门网、以物易物、浮翼孵化与终境虚空圣所及道具规则串联集成测试。

use mw_world::cinder_barter::*;
use mw_world::cinder_portal_net::*;
use mw_world::cinder_travel::*;
use mw_world::coords::{BlockPos, Coord, HORIZONTAL_LIMIT};
use mw_world::void_sanctum::*;
use mw_world::void_sanctum_flow::*;
use mw_world::void_sanctum_items::*;

fn frame(x: Coord, y: Coord, z: Coord, axis: PortalAxis) -> PortalFrame {
    PortalFrame {
        origin: BlockPos::new(x, y, z),
        axis,
        outer_width: 4,
        outer_height: 5,
    }
}

fn is_corner(f: PortalFrame, p: BlockPos) -> bool {
    let (u, v) = (f.outer_width - 1, f.outer_height - 1);
    [(0, 0), (u, 0), (0, v), (u, v)]
        .into_iter()
        .any(|(a, b)| f.checked_block_at(a, b) == Some(p))
}

#[test]
fn cinder_portal_net_scaling_invalidation_and_rebuild_large_negative_coords() {
    use PortalAxis::{X, Z};
    use PortalCoordError::{Overflow, UnsupportedDimension};
    use TravelDimension::{CinderRift as Cr, Other, Overworld as Ow};
    assert_eq!(CINDER_HORIZONTAL_SCALE, 8);
    assert_eq!(portal_search_radius(Ow), PORTAL_SEARCH_RADIUS_OVERWORLD);
    assert_eq!(portal_search_radius(Cr), PORTAL_SEARCH_RADIUS_CINDER);
    assert_eq!(
        scale_portal_horizontal(Ow, Cr, -1, -1_000_000_000_001),
        Ok((-1, -125_000_000_001))
    );
    assert_eq!(
        scale_portal_horizontal(Cr, Ow, Coord::MAX, 0),
        Err(Overflow)
    );
    assert_eq!(
        scale_portal_horizontal(Ow, Other(7), 16, 16),
        Err(UnsupportedDimension)
    );
    let edge = BlockPos::new(Coord::MIN, 64, Coord::MAX);
    let c = scale_portal_pos_saturating(Cr, Ow, edge).unwrap();
    assert_eq!((c.x, c.z), (-HORIZONTAL_LIMIT, HORIZONTAL_LIMIT));

    let ow_f = frame(-8_000_000_000_000, 70, 4_000_000_000_000, X);
    assert_eq!(
        validate_portal_frame(ow_f, |p| !is_corner(ow_f, p), |_| true),
        Ok(ow_f)
    );
    let blk = BlockPos::new(ow_f.origin.x + 1, ow_f.origin.y + 1, ow_f.origin.z);
    let err = validate_portal_frame(ow_f, |_| true, |p| p != blk);
    assert_eq!(err, Err(PortalFrameError::BlockedInterior(blk)));
    let ov_f = frame(Coord::MAX - 1, 64, 0, X);
    let ov_err = validate_portal_frame(ov_f, |_| true, |_| true);
    assert_eq!(ov_err, Err(PortalFrameError::CoordOverflow));

    let mut led = PortalLedger::new();
    let ow = led.register(Ow, ow_f).unwrap();
    let far = led
        .register(Cr, frame(-1_000_000_000_008, 70, 500_000_000_000, Z))
        .unwrap();
    assert_eq!(led.resolve_pair(ow, Cr), Ok(Some(far)));
    assert_eq!(led.get(far).and_then(|e| e.linked), Some(ow));
    assert_eq!(led.resolve_pair(ow, Cr), Ok(Some(far)));
    let near = led
        .register(Cr, frame(-1_000_000_000_000, 70, 500_000_000_000, X))
        .unwrap();
    assert_eq!(led.resolve_pair(ow, Cr), Ok(Some(far)));
    led.invalidate_link(ow);
    assert_eq!(led.rebuild_links(), 1);
    assert_eq!(led.get(ow).and_then(|e| e.linked), Some(near));
    assert_eq!(led.get(near).and_then(|e| e.linked), Some(ow));
    assert_eq!(led.get(far).and_then(|e| e.linked), None);
    assert!(led.remove(near).is_some());
    assert_eq!(led.get(ow).and_then(|e| e.linked), None);
    let (a, b) = (BlockPos::new(-100, 64, 0), BlockPos::new(100, 64, 0));
    assert_eq!(
        find_nearest_portal(BlockPos::new(0, 64, 0), &[b, a], 128),
        Some(a)
    );
}

#[test]
fn cinder_barter_neutrality_determinism_and_floatwing_slicing() {
    use FloatwingStage::{Damp, Dry, Hatched};
    use FloatwingStepOutcome::{AlreadyHatched, Hatched as Done, StageChanged};
    let bare = ArmorSlots::default();
    let boots = ArmorSlots {
        feet_gold: true,
        ..bare
    };
    assert!(!is_barter_clan_neutral(bare, false) && is_barter_clan_neutral(boots, false));
    assert!(!is_barter_clan_neutral(boots, true));
    assert_eq!(barter_total_weight(BARTER_TABLE), 120);
    assert_eq!(draw_from_table(&[], 42, 0), None);
    let z = [BarterEntry {
        item: BarterItem::ObsidianBlock,
        weight: 0,
        min_count: 1,
        max_count: 2,
    }];
    assert_eq!(draw_from_table(&z, 42, 0), None);

    let (mut pearl, mut obs) = (false, false);
    for roll in 0..256 {
        let r = draw_barter_reward(2026_6262, roll);
        assert_eq!(r, draw_barter_reward(2026_6262, roll));
        let e = BARTER_TABLE.iter().find(|e| e.item == r.item).unwrap();
        assert!((e.min_count..=e.max_count).contains(&r.count));
        pearl |= r.item == BarterItem::WarpPearl;
        obs |= r.item == BarterItem::ObsidianBlock;
    }
    assert!(pearl && obs);

    let (mut fine, mut coarse) = (FloatwingHatchState::new(), FloatwingHatchState::new());
    for _ in 0..(FLOATWING_TOTAL_HATCH_TICKS / 100) {
        fine.step(true, 100);
    }
    assert_eq!(coarse.step(true, FLOATWING_TOTAL_HATCH_TICKS), Done);
    assert_eq!(
        (fine.total_ticks(), fine.stage()),
        (coarse.total_ticks(), Hatched)
    );
    assert_eq!(fine.step(false, 500), AlreadyHatched);
    let mut dry = FloatwingHatchState::new();
    let d1 = dry.step(true, FLOATWING_STAGE_DURATION_TICKS);
    assert!(matches!(
        d1,
        StageChanged {
            from: Dry,
            to: Damp
        }
    ));
    assert!(matches!(
        dry.step(false, 1),
        StageChanged {
            from: Damp,
            to: Dry
        }
    ));
}

#[test]
fn void_sanctum_full_lifecycle_twenty_gates_and_idempotency() {
    use GateDirection::{ToMainIsland, ToOuterIsland};
    let center = BlockPos::new(-50_000_000_000, 72, 40_000_000_000);
    let mut flow = SanctumFlow::new(center);
    assert!(flow.is_warden_active() && flow.active_run_id() == Some(1));
    let first = flow.record_warden_defeat().unwrap();
    assert!(
        first.is_first_clear && first.unlocked_gate_index == Some(0) && first.total_clears == 1
    );
    assert_eq!(flow.ledger().first_clear_run_id(), Some(1));
    assert_eq!(
        flow.record_warden_defeat(),
        Err(SanctumFlowError::WardenNotActive)
    );

    let ok = resummon_pillar_positions(center);
    assert!(matches!(
        flow.try_resummon(&ok[..3]),
        Err(ResummonError::WrongPillarCount { .. })
    ));
    let mut dup = ok;
    dup[3] = dup[0];
    assert_eq!(
        flow.try_resummon(&dup),
        Err(ResummonError::DuplicatePillar(dup[0]))
    );
    let mut by = ok;
    by[1].y += 1;
    assert!(matches!(
        flow.try_resummon(&by),
        Err(ResummonError::WrongHeight { .. })
    ));
    let mut off = ok;
    off[2].x += 1;
    assert_eq!(
        flow.try_resummon(&off),
        Err(ResummonError::MisalignedPillar(off[2]))
    );

    let cap = SANCTUM_MAX_OUTER_GATES as u64;
    for run in 2..=(cap + 1) {
        assert_eq!(flow.try_resummon(&ok), Ok(run));
        assert_eq!(flow.try_resummon(&ok), Err(ResummonError::AlreadyActive));
        let rec = flow.record_warden_defeat().unwrap();
        assert!(!rec.is_first_clear && flow.ledger().first_clear_run_id() == Some(1));
        assert_eq!(rec.total_clears, run);
        assert_eq!(
            rec.unlocked_gate_index,
            (run <= cap).then_some(run as usize - 1)
        );
    }
    assert_eq!(
        unlocked_outer_gate_count(flow.ledger().total_clears()),
        SANCTUM_MAX_OUTER_GATES
    );

    for slot in 0..SANCTUM_MAX_OUTER_GATES {
        assert!(flow.is_gate_unlocked(slot));
        let go = flow.query_gate_transfer(slot, ToOuterIsland).unwrap();
        let back = flow.query_gate_transfer(slot, ToMainIsland).unwrap();
        assert_eq!((go.source, go.destination), (back.destination, back.source));
        assert!(is_pos_in_outer_island_zone(go.destination));
        assert_eq!(flow.gate_endpoints(slot), Ok((go.source, go.destination)));
    }
    let oor = flow.query_gate_transfer(SANCTUM_MAX_OUTER_GATES, ToOuterIsland);
    assert!(matches!(oor, Err(GateError::SlotOutOfRange { .. })));
    let mut bad = SanctumLayout::default_at(BlockPos::new(0, 64, 0));
    bad.outer_target_radius = SANCTUM_OUTER_ISLAND_MIN_RADIUS - 1;
    let mut bf = SanctumFlow::with_layout(bad, true);
    bf.record_warden_defeat().unwrap();
    assert_eq!(bf.gate_endpoints(0), Err(GateError::InvalidGeometry));
}

#[test]
fn end_to_end_cinder_supply_to_void_sanctum_and_items() {
    use GateDirection::ToMainIsland;
    use ProjectileKind::{Other, ShellTurretBolt as Bolt};
    use TravelDimension::{CinderRift as Cr, Overworld as Ow};
    use TurretSplitOutcome::*;
    let mut led = PortalLedger::new();
    let ow = led
        .register(Ow, frame(800, 64, -800, PortalAxis::X))
        .unwrap();
    let cr = led
        .register(Cr, frame(100, 64, -100, PortalAxis::X))
        .unwrap();
    assert_eq!(led.resolve_pair(ow, Cr), Ok(Some(cr)));
    let head = ArmorSlots {
        head_gold: true,
        ..Default::default()
    };
    assert!(is_barter_clan_neutral(head, false));
    let _reward = draw_barter_reward(99_001, 0);

    let mut flow = SanctumFlow::new(BlockPos::new(0, 64, 0));
    flow.record_warden_defeat().unwrap();
    let (main_g, outer_i) = flow.gate_endpoints(0).unwrap();
    assert!(is_pos_in_outer_island_zone(outer_i));

    let oa = warp_fruit_candidate_offsets(777, 120, WARP_FRUIT_MAX_ATTEMPTS + 8);
    let ob = warp_fruit_candidate_offsets(777, 120, WARP_FRUIT_MAX_ATTEMPTS);
    assert!(oa == ob && oa.len() == WARP_FRUIT_MAX_ATTEMPTS && oa.iter().all(|o| *o != [0, 0, 0]));
    let corner = BlockPos::new(HORIZONTAL_LIMIT, 80, -HORIZONTAL_LIMIT);
    let ts = warp_fruit_target_positions(corner, 777, 120, 8);
    assert!(ts
        .iter()
        .all(|p| p.x.abs() <= HORIZONTAL_LIMIT && p.z.abs() <= HORIZONTAL_LIMIT));

    let f_hit = shell_turret_float_ticks_on_hit;
    assert_eq!(
        (f_hit(Bolt, false), f_hit(Bolt, true), f_hit(Other, false)),
        (SHELL_TURRET_FLOAT_TICKS, 0, 0)
    );
    let (max_hp, cd) = (SHELL_TURRET_MAX_HEALTH, SHELL_TURRET_SPLIT_COOLDOWN_TICKS);
    let mut t = ShellTurretState {
        hp: max_hp,
        max_hp,
        shell_open: true,
        split_cooldown_ticks: 0,
        nearby_same_kind: SHELL_TURRET_MAX_DENSITY_NEARBY - 1,
    };
    assert_eq!(evaluate_shell_turret_split(Other, &t), WrongProjectile);
    t.shell_open = false;
    assert_eq!(evaluate_shell_turret_split(Bolt, &t), TargetClosed);
    (t.shell_open, t.split_cooldown_ticks) = (true, cd);
    assert_eq!(evaluate_shell_turret_split(Bolt, &t), OnCooldown);
    step_shell_turret_cooldown(&mut t, cd);
    t.nearby_same_kind = SHELL_TURRET_MAX_DENSITY_NEARBY;
    assert_eq!(evaluate_shell_turret_split(Bolt, &t), DensityCapReached);
    (t.nearby_same_kind, t.hp) = (1, max_hp / 2 - 1);
    assert_eq!(evaluate_shell_turret_split(Bolt, &t), HealthTooLow);
    t.hp = max_hp;
    let want = Split {
        child_hp: max_hp,
        cooldown_ticks: cd,
    };
    assert_eq!(evaluate_shell_turret_split(Bolt, &t), want);
    let back = flow.query_gate_transfer(0, ToMainIsland).unwrap();
    assert_eq!((back.source, back.destination), (outer_i, main_g));
}
