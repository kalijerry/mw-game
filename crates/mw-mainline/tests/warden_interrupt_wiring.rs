//! `mw-mainline` 界核守卫蓄力打断、硬直恢复、破盾窗口、奖杯归属幂等与远坐标接线集成测试。
//! 聚焦打断与恢复周期、非玩家/玩家奖杯归属、异常状态拒收、步长无关确定性及 64 位 `Coord`。

use mw_coord::{Coord, HORIZONTAL_LIMIT};
use mw_mainline::{
    decode_ledger, encode_ledger, sanctum_bearing, shielded_damage, void_sanctum_crystal_positions,
    AttackStage, MainlineError, MainlineLedger, WardenPhase, WardenState, ALL_CRYSTALS_MASK,
    CRYSTAL_SWORD_DAMAGE, MS_RETURNED_VICTORY, MS_TROPHY_GRANTED, MS_WARDEN_DEFEATED,
    WARDEN_MAX_HP, WARDEN_P1_DAMAGE, WARDEN_P1_WINDUP_MS, WARDEN_P2_COOLDOWN_MS, WARDEN_P2_DAMAGE,
    WARDEN_P2_WINDUP_MS, WARDEN_REGEN_HP, WARDEN_REGEN_INTERVAL_MS,
};

fn break_all_crystals(boss: &mut WardenState) {
    for idx in 0..4 {
        boss.destroy_crystal(idx);
    }
}

fn windup(ends_ms: u64, damage: u32) -> AttackStage {
    AttackStage::WindingUp { ends_ms, damage }
}

fn cooldown(ends_ms: u64) -> AttackStage {
    AttackStage::Cooldown { ends_ms }
}

#[test]
fn charge_interrupt_and_recovery_to_phase2_cycle() {
    let t0 = 10_000u64;
    let windup_end = t0 + WARDEN_P1_WINDUP_MS;
    let recover_end = windup_end + WARDEN_P2_COOLDOWN_MS;
    let mut boss = WardenState::spawn(t0);
    assert_eq!(boss.advance(t0, true), Default::default());
    assert_eq!(boss.attack, windup(windup_end, WARDEN_P1_DAMAGE));

    // 前 3 根晶柱被毁时护盾仍在，不打断蓄力也不切阶段。
    for idx in 0..3 {
        let out = boss.destroy_crystal(idx);
        assert!(out.destroyed && !out.shield_broken && !out.entered_phase2);
        assert_eq!(out.remaining_crystals, (3 - idx) as u8);
        assert!(boss.shield_active());
        assert_eq!(boss.attack, windup(windup_end, WARDEN_P1_DAMAGE));
    }

    // 摧毁第 4 根晶柱：打断蓄力、破盾、进入二阶段并开启冷却硬直窗口。
    let broken = boss.destroy_crystal(3);
    assert!(broken.destroyed && broken.shield_broken && broken.entered_phase2);
    assert_eq!(
        (broken.remaining_crystals, boss.shield_active()),
        (0, false)
    );
    assert_eq!(
        (boss.phase, boss.movement_speed_mm_s()),
        (WardenPhase::Phase2, 3_400)
    );
    assert_eq!(boss.attack, cooldown(recover_end));

    // 硬直窗口内不释放原定伤害、不触发晶柱回血。
    boss.apply_hit(20);
    assert_eq!(boss.advance(windup_end, true), Default::default());
    assert_eq!(boss.advance(recover_end - 1, true), Default::default());
    assert_eq!(boss.hp, WARDEN_MAX_HP - 20);

    // 到达硬直结束时刻恢复至 Ready，随后发起二阶段强化前摇与命中。
    assert_eq!(boss.advance(recover_end, true), Default::default());
    assert_eq!(boss.attack, AttackStage::Ready);
    let p2_start = recover_end + 1;
    let p2_end = p2_start + WARDEN_P2_WINDUP_MS;
    assert_eq!(boss.advance(p2_start, true), Default::default());
    assert_eq!(boss.attack, windup(p2_end, WARDEN_P2_DAMAGE));
    assert_eq!(boss.advance(p2_end, true).attack_damage, WARDEN_P2_DAMAGE);
    assert_eq!(boss.attack, cooldown(p2_end + WARDEN_P2_COOLDOWN_MS));

    // Ready 状态下破盾仅切阶段，不强行插入冷却。
    let mut ready_boss = WardenState::spawn(0);
    break_all_crystals(&mut ready_boss);
    assert_eq!(ready_boss.phase, WardenPhase::Phase2);
    assert_eq!(ready_boss.attack, AttackStage::Ready);
}

#[test]
fn shield_window_damage_and_half_hp_phase_transition() {
    assert_eq!(shielded_damage(0, true), 0);
    assert_eq!(shielded_damage(1, true), 1);
    assert_eq!(shielded_damage(CRYSTAL_SWORD_DAMAGE, true), 3);
    assert_eq!(shielded_damage(100, true), 25);
    assert_eq!(shielded_damage(100, false), 100);

    let mut boss = WardenState::spawn(5_000);
    let shielded_hit = boss.apply_hit(CRYSTAL_SWORD_DAMAGE);
    assert!(shielded_hit.shielded && !shielded_hit.entered_phase2);
    assert_eq!(shielded_hit.applied_damage, 3);

    // 护盾仍在时打至半血：触发二阶段，但护盾与减伤仍保持生效。
    let to_p2 = boss.apply_hit((WARDEN_MAX_HP / 2) * 4);
    assert!(to_p2.shielded && to_p2.entered_phase2 && !to_p2.defeated);
    assert!(boss.phase == WardenPhase::Phase2 && boss.shield_active());

    // 已在二阶段时起手蓄力后破盾：仍打断蓄力进入冷却，但 entered_phase2 为 false。
    boss.advance(5_100, true);
    let p2_end = 5_100 + WARDEN_P2_WINDUP_MS;
    assert_eq!(boss.attack, windup(p2_end, WARDEN_P2_DAMAGE));
    for idx in 0..3 {
        boss.destroy_crystal(idx);
    }
    let late = boss.destroy_crystal(3);
    assert!(late.destroyed && late.shield_broken && !late.entered_phase2);
    assert_eq!(boss.attack, cooldown(p2_end + WARDEN_P2_COOLDOWN_MS));

    // 破盾窗口内伤害全额结算且无回血。
    let before_hp = boss.hp;
    let open_hit = boss.apply_hit(CRYSTAL_SWORD_DAMAGE);
    assert!(!open_hit.shielded && open_hit.applied_damage == CRYSTAL_SWORD_DAMAGE);
    assert_eq!(boss.hp, before_hp - CRYSTAL_SWORD_DAMAGE);
    assert_eq!(boss.advance(20_000, false).healed_hp, 0);
}

#[test]
fn trophy_ownership_and_repeat_settlement_idempotency() {
    let mut ledger = MainlineLedger::new();
    ledger.warden_spawned = true;
    ledger.warden = Some(WardenState::spawn(20_000));
    assert!(!ledger.record_return_victory(25_000));

    // 非玩家击杀：仅首开归途星门并置 Defeated，不消耗奖杯资格。
    let np = ledger.record_warden_defeat_for(false);
    assert!(np.newly_defeated && np.open_return_portal && !np.grant_trophy);
    assert!(ledger.has_milestone(MS_WARDEN_DEFEATED));
    assert!(!ledger.has_milestone(MS_TROPHY_GRANTED));
    let w = ledger.warden.unwrap();
    assert_eq!((w.phase, w.hp), (WardenPhase::Defeated, 0));

    // 首次玩家结算补发奖杯，不重复开门。
    let claim = ledger.record_warden_defeat_for(true);
    assert!(!claim.newly_defeated && !claim.open_return_portal && claim.grant_trophy);
    assert!(ledger.trophy_granted && ledger.has_milestone(MS_TROPHY_GRANTED));

    // 重复结算与通关均严格幂等。
    for allow in [false, true] {
        let again = ledger.record_warden_defeat_for(allow);
        assert!(!again.newly_defeated && !again.open_return_portal && !again.grant_trophy);
    }
    assert!(ledger.record_return_victory(30_000));
    assert!(ledger.has_milestone(MS_RETURNED_VICTORY));
    assert!(!ledger.record_return_victory(45_000));
    let back = decode_ledger(&encode_ledger(&ledger).unwrap()).unwrap();
    assert_eq!(back, ledger);
    let snap = back.hud_snapshot(None);
    assert!(snap.victory && !snap.boss_active && snap.boss_hp == 0);

    // 玩家直接首杀时同时首开星门并发放奖杯，二次结算全 false。
    let mut direct = MainlineLedger::new();
    direct.warden_spawned = true;
    direct.warden = Some(WardenState::spawn(1_000));
    let first = direct.record_warden_defeat_for(true);
    assert!(first.newly_defeated && first.open_return_portal && first.grant_trophy);
    let second = direct.record_warden_defeat();
    assert!(!second.newly_defeated && !second.open_return_portal && !second.grant_trophy);
}

#[test]
fn invalid_states_zero_damage_and_boundary_rejections() {
    let mut idle = WardenState::default();
    assert_eq!(idle.apply_hit(50).applied_damage, 0);
    assert_eq!(idle.advance(10_000, true), Default::default());
    assert_eq!(idle.movement_speed_mm_s(), 0);

    let mut boss = WardenState::spawn(1_000);
    assert_eq!(boss.advance(1_000, false), Default::default());
    assert_eq!(boss.attack, AttackStage::Ready);
    assert_eq!(boss.apply_hit(0).applied_damage, 0);
    for bad in [4usize, 8, usize::MAX] {
        let out = boss.destroy_crystal(bad);
        assert!(!out.destroyed && !out.shield_broken && !out.entered_phase2);
    }
    assert_eq!(boss.crystals_mask, ALL_CRYSTALS_MASK);

    // 极端大时钟下蓄力打断的饱和加法不溢出且保持有效。
    let mut sat = WardenState::spawn(u64::MAX - 10);
    sat.advance(u64::MAX - 10, true);
    break_all_crystals(&mut sat);
    assert_eq!(sat.attack, cooldown(u64::MAX));
    assert!(sat.is_valid());

    // 非法结构不变量全部被 is_valid 与编解码拒收。
    let bad_states = [
        WardenState { max_hp: 0, ..boss },
        WardenState {
            hp: WARDEN_MAX_HP + 1,
            ..boss
        },
        WardenState {
            crystals_mask: ALL_CRYSTALS_MASK | 0b10_0000,
            ..boss
        },
        WardenState {
            phase: WardenPhase::Defeated,
            hp: 1,
            ..boss
        },
    ];
    for bw in bad_states {
        assert!(!bw.is_valid());
        let mut bad_ledger = MainlineLedger::new();
        bad_ledger.warden = Some(bw);
        assert!(matches!(
            encode_ledger(&bad_ledger),
            Err(MainlineError::CorruptData(_))
        ));
    }

    // 击败态零伤拒收与推进空操作。
    let kill = boss.apply_hit(WARDEN_MAX_HP * 4);
    assert!(kill.defeated && kill.open_return_portal);
    assert_eq!(boss.apply_hit(100).applied_damage, 0);
    assert_eq!(boss.advance(99_999, true), Default::default());
}

#[test]
fn interrupt_recovery_step_size_determinism() {
    let simulate = |step_ms: u64, end_ms: u64| -> (WardenState, u32, u32) {
        let mut boss = WardenState::spawn(1_000);
        boss.apply_hit(40);
        boss.advance(1_000, true);
        let (mut healed, mut dmg, mut t, mut broken) = (0u32, 0u32, 1_000u64, false);
        while t < end_ms {
            t = (t + step_ms).min(end_ms);
            let act = boss.advance(t, true);
            healed += act.healed_hp;
            dmg += act.attack_damage;
            if !broken && t == 1_400 {
                break_all_crystals(&mut boss);
                broken = true;
            }
        }
        (boss, healed, dmg)
    };
    let recover_end = 1_000 + WARDEN_P1_WINDUP_MS + WARDEN_P2_COOLDOWN_MS;
    let (fine, h1, d1) = simulate(50, recover_end);
    let (mid, h2, d2) = simulate(100, recover_end);
    let (coarse, h3, d3) = simulate(200, recover_end);
    assert_eq!((h1, d1), (0, 0));
    assert_eq!((h1, d1), (h2, d2));
    assert_eq!((h1, d1), (h3, d3));
    assert_eq!((fine, mid), (mid, coarse));
    assert_eq!(fine.attack, AttackStage::Ready);

    // 对比护盾未破时的步长与单次跳转回血一致。
    let (mut stepped, mut jumped) = (WardenState::spawn(0), WardenState::spawn(0));
    stepped.apply_hit(80);
    jumped.apply_hit(80);
    let span = WARDEN_REGEN_INTERVAL_MS * 3;
    let hs: u32 = (100..=span)
        .step_by(100)
        .map(|t| stepped.advance(t, false).healed_hp)
        .sum();
    let hj = jumped.advance(span, false).healed_hp;
    assert_eq!((hs, hj), (WARDEN_REGEN_HP * 3, WARDEN_REGEN_HP * 3));
    assert_eq!(stepped, jumped);
}

#[test]
fn far_coord_interrupt_ledger_and_arena_determinism() {
    let origin: [Coord; 3] = [0, 64, 0];
    let origin_crystals = void_sanctum_crystal_positions(origin);
    let off: [Coord; 3] = [2_048, -8, -1_536];
    let add = |a: [Coord; 3], b: [Coord; 3]| [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
    let origin_bearing = sanctum_bearing(origin, add(origin, off));
    let anchors: [[Coord; 3]; 3] = [
        [1_500_000_000, 64, -1_500_000_000],
        [HORIZONTAL_LIMIT - 128, 64, -HORIZONTAL_LIMIT + 128],
        [-HORIZONTAL_LIMIT + 128, 64, HORIZONTAL_LIMIT - 128],
    ];
    for anchor in anchors {
        for (a, b) in void_sanctum_crystal_positions(anchor)
            .into_iter()
            .zip(origin_crystals)
        {
            assert_eq!(
                [a[0] - anchor[0], a[1] - anchor[1], a[2] - anchor[2]],
                [b[0] - origin[0], b[1] - origin[1], b[2] - origin[2]]
            );
        }
        assert_eq!(sanctum_bearing(anchor, add(anchor, off)), origin_bearing);

        let mut boss = WardenState::spawn(5_000);
        boss.advance(5_000, true);
        break_all_crystals(&mut boss);
        let mut ledger = MainlineLedger::new();
        ledger.sanctum_anchor = Some(anchor);
        ledger.warden_spawned = true;
        ledger.warden = Some(boss);
        let back = decode_ledger(&encode_ledger(&ledger).unwrap()).unwrap();
        assert_eq!(back, ledger);
        let snap = back.hud_snapshot(Some(anchor));
        assert!(snap.boss_active && snap.crystals_alive == 0);
    }
}
