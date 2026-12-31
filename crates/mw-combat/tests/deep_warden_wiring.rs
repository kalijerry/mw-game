//! 深暗盲守、信标/潮涌核心与统一事件账本的跨模块接线集成测试。

use mw_combat::beacon_conduit::*;
use mw_combat::boss_event_ledger::*;
use mw_combat::deep_warden::*;
use mw_coord::Coord;

fn ox(b: [Coord; 3], dx: Coord) -> [Coord; 3] {
    [b[0] + dx, b[1], b[2]]
}

fn vib(id: u64, pos: [Coord; 3], kind: DeepWardenVibrationKind) -> VibrationEvent {
    let occluded = false;
    VibrationEvent {
        source_id: id,
        pos,
        kind,
        occluded,
    }
}

fn awaken(w: &mut DeepWardenState, id: u64, pos: [Coord; 3]) {
    let ev = vib(id, pos, DeepWardenVibrationKind::ShriekTrigger);
    for _ in 0..3 {
        assert!(w.record_shriek(ev).is_empty());
    }
    assert_eq!(w.record_shriek(ev), vec![DeepWardenEvent::StartedEmerging]);
}

fn haste_of(s: &AuraStackSummary) -> (u8, u16) {
    let e = s
        .effects
        .iter()
        .find(|e| e.effect == AuraEffectKind::Haste)
        .expect("haste");
    (e.level, e.source_count)
}

#[test]
fn warden_lifecycle_sonic_charge_lock_and_ledger_sync() {
    let origin: [Coord; 3] = [100, -32, 200];
    let mut w = DeepWardenState::new(origin);
    let mut ledger = BossEventLedger::new();
    let bar_id = BossBarId::new(BossEventKind::DeepWarden, 7);

    assert!(ledger.sync_deep_warden(7, &w).is_none());
    awaken(&mut w, 20, ox(origin, 4));
    let bar = ledger.sync_deep_warden(7, &w).expect("emerge bar");
    assert_eq!(
        (bar.id, bar.title_key.as_str(), bar.color, bar.progress_bps),
        (
            bar_id,
            TITLE_KEY_DEEP_WARDEN,
            BossBarColor::Blue,
            PROGRESS_BPS_SCALE
        )
    );
    assert_eq!(
        w.advance_ticks(u64::from(DEEP_WARDEN_EMERGE_TICKS)),
        vec![DeepWardenEvent::FinishedEmerging]
    );
    // 将目标 20 激怒至追击，再验证平手时优先较小 target_id (10 < 20)。
    let p = vib(20, ox(origin, 4), DeepWardenVibrationKind::Projectile);
    assert!(w.on_vibration(p).is_empty());
    assert_eq!(
        w.on_vibration(p),
        vec![DeepWardenEvent::EnteredChasing { target_id: 20 }]
    );
    let tie = w.anger_for(20);
    w.anger_by_target.insert(10, tie);
    let tpos: [Coord; 3] = [106, -32, 208]; // 水平 6, 8 => 距离 10
    assert_eq!(
        w.on_vibration(vib(10, tpos, DeepWardenVibrationKind::Step)),
        vec![DeepWardenEvent::EnteredChasing { target_id: 10 }]
    );

    // 音爆蓄力期间受击涨怒不得打断或切换当前蓄力目标。
    assert_eq!(
        w.try_start_sonic_charge(tpos),
        Some(DeepWardenEvent::StartedSonicCharge { target_id: 10 })
    );
    assert!(w.apply_damage(100, Some((99, ox(origin, 2)))).is_empty());
    assert!(matches!(
        w.phase,
        DeepWardenPhase::SonicCharging { target_id: 10, .. }
    ));
    assert_eq!(
        ledger.sync_deep_warden(7, &w).expect("active").progress_bps,
        ratio_bps(DEEP_WARDEN_MAX_HEALTH - 100, DEEP_WARDEN_MAX_HEALTH)
    );

    match w
        .advance_ticks(u64::from(DEEP_WARDEN_SONIC_CHARGE_TICKS))
        .as_slice()
    {
        [DeepWardenEvent::SonicBlastFired(hit)] => {
            assert!(hit.ignores_walls);
            assert_eq!(hit.damage, DEEP_WARDEN_SONIC_DAMAGE);
            assert_eq!(hit.distance_sq, 100);
            assert_eq!(hit.knockback_bps, [15_000, 5_000, 20_000]);
        }
        other => panic!("unexpected: {other:?}"),
    }
    assert_eq!(w.sonic_cooldown_ticks, DEEP_WARDEN_SONIC_COOLDOWN_TICKS);
    assert_eq!(w.phase, DeepWardenPhase::Chasing { target_id: 10 });

    // 击败后重复同步保持账本为空（幂等）。
    assert_eq!(
        w.apply_damage(DEEP_WARDEN_MAX_HEALTH, Some((99, ox(origin, 2)))),
        vec![DeepWardenEvent::Defeated]
    );
    assert!(ledger.sync_deep_warden(7, &w).is_none());
    assert!(ledger.sync_deep_warden(7, &w).is_none());
    assert_eq!(ledger.active_count(), 0);
}

#[test]
fn ledger_idempotency_and_step_granularity_replay_consistency() {
    let origin: [Coord; 3] = [0, -48, 0];
    let target = ox(origin, 8);
    let (mut coarse, mut fine) = (DeepWardenState::new(origin), DeepWardenState::new(origin));
    awaken(&mut coarse, 1, target);
    awaken(&mut fine, 1, target);

    let mut c_ev = coarse.advance_ticks(u64::from(DEEP_WARDEN_EMERGE_TICKS));
    let mut f_ev = Vec::new();
    for _ in 0..DEEP_WARDEN_EMERGE_TICKS {
        f_ev.extend(fine.advance_ticks(1));
    }
    assert_eq!((&c_ev, &coarse), (&f_ev, &fine));

    coarse.apply_damage(50, Some((1, target)));
    fine.apply_damage(50, Some((1, target)));
    assert_eq!(
        coarse.try_start_sonic_charge(target),
        fine.try_start_sonic_charge(target)
    );
    c_ev.extend(coarse.advance_ticks(u64::from(DEEP_WARDEN_SONIC_CHARGE_TICKS)));
    for _ in 0..DEEP_WARDEN_SONIC_CHARGE_TICKS {
        f_ev.extend(fine.advance_ticks(1));
    }
    assert_eq!((&c_ev, &coarse), (&f_ev, &fine));

    let mut ledger = BossEventLedger::new();
    let first = ledger.sync_deep_warden(3, &coarse);
    assert_eq!(first, ledger.sync_deep_warden(3, &fine));
    assert_eq!(ledger.active_count(), 1);
    assert!(ledger
        .remove(BossBarId::new(BossEventKind::DeepWarden, 3))
        .is_some());
    assert_eq!(ledger.sync_deep_warden(3, &coarse), first);
    ledger.clear();
    assert!(ledger.snapshot().is_empty());
}

#[test]
fn beacon_and_conduit_linkage_and_interruption_with_warden() {
    let arena: [Coord; 3] = [240, 20, -180];
    let wpos = ox(arena, 6);
    let mut w = DeepWardenState::new(wpos);
    let mut ledger = BossEventLedger::new();
    awaken(&mut w, 5, arena);
    w.advance_ticks(u64::from(DEEP_WARDEN_EMERGE_TICKS));
    assert!(ledger.sync_deep_warden(11, &w).is_some());

    let sel = Some(BeaconSelection {
        primary: BeaconPower::Haste,
        secondary: Some(BeaconPower::Haste),
    });
    let glass = [RgbColor::new(0, 120, 255)];
    let b_ok = BeaconState::evaluate(arena, [true; 4], true, &glass, sel);
    let c_ok = ConduitAuraSource {
        pos: arena,
        status: evaluate_conduit(true, 42),
    };
    let comb = summarize_aura_buffs(arena, &[b_ok], &[c_ok]);
    assert_eq!(
        (comb.active_beacon_sources, comb.active_conduit_sources),
        (1, 1)
    );
    assert_eq!(haste_of(&comb), (2, 2));
    assert!(conduit_can_attack_hostile(&c_ok.status, arena, wpos, true));

    // 潮涌核心电击联动扣血、涨怒并刷新账本。
    let prev = w.anger_for(900);
    assert_eq!(
        w.apply_damage(CONDUIT_ATTACK_DAMAGE, Some((900, arena))),
        vec![DeepWardenEvent::EnteredChasing { target_id: 900 }]
    );
    assert_eq!(
        w.anger_for(900),
        prev.saturating_add(DEEP_WARDEN_HURT_ANGER)
    );
    assert_eq!(
        ledger
            .sync_deep_warden(11, &w)
            .expect("active")
            .progress_bps,
        ratio_bps(
            DEEP_WARDEN_MAX_HEALTH - CONDUIT_ATTACK_DAMAGE,
            DEEP_WARDEN_MAX_HEALTH
        )
    );

    // 遮挡信标天空：仅信标中断，潮涌核心仍生效；潮涌失水则全部中断。
    let b_blk = BeaconState::evaluate(arena, [true; 4], false, &glass, sel);
    let mid = summarize_aura_buffs(arena, &[b_blk], &[c_ok]);
    assert_eq!(
        (mid.active_beacon_sources, mid.active_conduit_sources),
        (0, 1)
    );
    assert_eq!(haste_of(&mid), (1, 1));

    let c_dry = ConduitAuraSource {
        pos: arena,
        status: evaluate_conduit(false, 42),
    };
    assert!(!conduit_can_attack_hostile(
        &c_dry.status,
        arena,
        wpos,
        true
    ));
    let none = summarize_aura_buffs(arena, &[b_blk], &[c_dry]);
    assert_eq!(
        (none.active_beacon_sources, none.active_conduit_sources),
        (0, 0)
    );
    assert!(none.effects.is_empty());
}

#[test]
fn extreme_far_coord_boundaries_and_dormant_damage_handoff() {
    let base: [Coord; 3] = [Coord::MAX - 100, Coord::MIN + 100, Coord::MAX - 100];
    let mut w = DeepWardenState::new(base);
    let mut ledger = BossEventLedger::new();

    // 蛰伏期受击暂不激活进度条；唤醒后直接追击并保留已扣血量。
    assert!(w.apply_damage(120, Some((42, ox(base, 5)))).is_empty());
    assert!(!project_deep_warden_bar(1, &w).active);
    assert_eq!(w.anger_for(42), DEEP_WARDEN_HURT_ANGER);
    awaken(&mut w, 42, ox(base, 5));
    assert_eq!(
        w.advance_ticks(u64::from(DEEP_WARDEN_EMERGE_TICKS)),
        vec![
            DeepWardenEvent::FinishedEmerging,
            DeepWardenEvent::EnteredChasing { target_id: 42 }
        ]
    );
    assert_eq!(
        ledger.sync_deep_warden(1, &w).expect("active").progress_bps,
        ratio_bps(DEEP_WARDEN_MAX_HEALTH - 120, DEEP_WARDEN_MAX_HEALTH)
    );

    // 64 位远坐标下各半径边界与跨极值防溢出。
    let dr = Coord::from(DEEP_WARDEN_DARKNESS_RADIUS);
    let lr = Coord::from(DEEP_WARDEN_LISTEN_RADIUS) + 1;
    let sr = Coord::from(DEEP_WARDEN_SNIFF_RADIUS) + 1;
    assert!(w.is_in_darkness_aura(ox(base, dr)) && !w.is_in_darkness_aura(ox(base, dr + 1)));
    let v = vib(88, ox(base, lr), DeepWardenVibrationKind::Projectile);
    assert!(w.on_vibration(v).is_empty() && w.sniff_target(89, ox(base, sr)).is_empty());
    assert_eq!(w.anger_for(88) + w.anger_for(89), 0);
    let sonic_out = ox(base, Coord::from(DEEP_WARDEN_SONIC_RANGE) + 1);
    assert_eq!(w.try_start_sonic_charge(sonic_out), None);

    let (far_b, far_c) = (
        BeaconState::evaluate(base, [true; 4], true, &[], None),
        evaluate_conduit(true, 42),
    );
    let opp: [Coord; 3] = [Coord::MIN + 10, 0, Coord::MIN + 10];
    assert!(!far_b.affects_pos(opp) && !conduit_affects_pos(&far_c, base, opp));
    let cr = CONDUIT_ATTACK_RANGE as Coord;
    assert!(conduit_affects_pos(&far_c, base, ox(base, cr)));

    // 闲置钻地立即移除账本条目；钻地期击杀仍保持账本干净。
    let idle = DEEP_WARDEN_IDLE_BURROW_TICKS;
    w.phase = DeepWardenPhase::Investigating {
        target_pos: base,
        idle_remaining_ticks: idle,
    };
    w.anger_by_target.clear();
    assert_eq!(
        w.advance_ticks(u64::from(idle)),
        vec![DeepWardenEvent::StartedBurrowing]
    );
    assert!(ledger.sync_deep_warden(1, &w).is_none());
    let burrow = DeepWardenPhase::Burrowing {
        remaining_ticks: DEEP_WARDEN_BURROW_TICKS,
    };
    assert_eq!(w.phase, burrow);
    let defeat = w.apply_damage(DEEP_WARDEN_MAX_HEALTH, None);
    assert_eq!(defeat, vec![DeepWardenEvent::Defeated]);
    assert!(ledger.sync_deep_warden(1, &w).is_none() && ledger.active_count() == 0);
}
