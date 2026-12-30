//! `mw-mainline` 界核守卫首领核心状态机、阶段/晶柱护盾、奖杯幂等与远坐标接线集成测试。
//! 聚焦异常状态拒收、打断窗口、重复结算隔离、步长无关确定性、编解码校验与 64 位 `Coord` 确定性。

use mw_coord::{Coord, HORIZONTAL_LIMIT};
use mw_mainline::{
    decode_ledger, encode_ledger, pedestal_positions, portal_pit_cells, sanctum_bearing,
    sanctum_chamber_bounds, shielded_damage, void_sanctum_crystal_positions, AttackStage,
    MainlineError, MainlineLedger, WardenPhase, WardenState, ALL_CRYSTALS_MASK,
    MAINLINE_SAVE_VERSION, MS_RETURNED_VICTORY, MS_TROPHY_GRANTED, MS_WARDEN_DEFEATED,
    WARDEN_MAX_HP, WARDEN_P1_DAMAGE, WARDEN_P1_WINDUP_MS, WARDEN_P2_COOLDOWN_MS, WARDEN_REGEN_HP,
    WARDEN_REGEN_INTERVAL_MS,
};

#[test]
fn warden_idle_defeated_and_crystal_edge_rejections() {
    let mut idle = WardenState::default();
    assert!(idle.is_valid() && !idle.is_active() && idle.phase == WardenPhase::Idle);
    assert_eq!(idle.movement_speed_mm_s(), 0);
    let idle_hit = idle.apply_hit(50);
    assert_eq!(idle_hit.applied_damage, 0);
    assert!(!idle_hit.defeated && !idle_hit.open_return_portal);
    assert_eq!(
        idle.advance(WARDEN_REGEN_INTERVAL_MS * 2, true),
        Default::default()
    );
    assert_eq!(idle.phase, WardenPhase::Idle);

    let mut boss = WardenState::spawn(1_000);
    assert!(boss.is_valid() && boss.is_active() && boss.crystals_alive() == 4);
    assert_eq!(boss.movement_speed_mm_s(), 2_800);

    // 越界晶柱编号与零伤害均不得改变掩码或触发阶段切换。
    for bad_idx in [4usize, 7, 99] {
        let out = boss.destroy_crystal(bad_idx);
        assert!(!out.destroyed && !out.shield_broken && !out.entered_phase2);
        assert_eq!(out.remaining_crystals, 4);
    }
    assert_eq!(boss.crystals_mask, ALL_CRYSTALS_MASK);
    let zero_hit = boss.apply_hit(0);
    assert_eq!(
        (zero_hit.applied_damage, zero_hit.remaining_hp),
        (0, WARDEN_MAX_HP)
    );
    assert!(!zero_hit.entered_phase2 && !zero_hit.defeated);

    // 一阶段蓄力期间摧毁最后晶柱：打断前摇并留下二阶段反击冷却窗口。
    boss.advance(1_000, true);
    let windup_end = 1_000 + WARDEN_P1_WINDUP_MS;
    assert_eq!(
        boss.attack,
        AttackStage::WindingUp {
            ends_ms: windup_end,
            damage: WARDEN_P1_DAMAGE
        }
    );
    for idx in 0..3 {
        let out = boss.destroy_crystal(idx);
        assert!(out.destroyed && !out.shield_broken && !out.entered_phase2);
        assert_eq!(out.remaining_crystals, (3 - idx) as u8);
    }
    let broken = boss.destroy_crystal(3);
    assert!(broken.destroyed && broken.shield_broken && broken.entered_phase2);
    assert_eq!(boss.phase, WardenPhase::Phase2);
    assert_eq!(boss.movement_speed_mm_s(), 3_400);
    assert_eq!(
        boss.attack,
        AttackStage::Cooldown {
            ends_ms: windup_end + WARDEN_P2_COOLDOWN_MS
        }
    );
    assert_eq!(boss.advance(windup_end, true).attack_damage, 0);

    // 重复摧毁任意晶柱全部幂等拒收。
    for idx in 0..4 {
        let again = boss.destroy_crystal(idx);
        assert!(!again.destroyed && !again.shield_broken && !again.entered_phase2);
        assert_eq!(again.remaining_crystals, 0);
    }

    // 击杀后进入 Defeated，后续伤害与推进均为空操作。
    let kill = boss.apply_hit(WARDEN_MAX_HP + 10);
    assert!(kill.defeated && kill.open_return_portal && kill.remaining_hp == 0);
    assert!(!boss.is_active());
    assert_eq!(boss.movement_speed_mm_s(), 0);
    assert_eq!(boss.attack, AttackStage::Ready);
    let after_kill = boss.apply_hit(99);
    assert_eq!(after_kill.applied_damage, 0);
    assert!(!after_kill.defeated && !after_kill.open_return_portal);
    assert_eq!(boss.advance(99_999, true), Default::default());
}

#[test]
fn ledger_trophy_portal_and_victory_settlement_idempotency() {
    let mut ledger = MainlineLedger::new();
    assert!(!ledger.record_return_victory(10_000));
    assert!(ledger.victory_summary().is_none());

    // 非法里程碑位拒收且不污染掩码。
    for bad in [1u32 << 31, 0xFFFF_0000] {
        assert!(matches!(
            ledger.mark_milestone(bad),
            Err(MainlineError::InvalidMilestone(_))
        ));
    }
    assert_eq!(ledger.milestones_mask, 0);

    ledger.warden_spawned = true;
    ledger.warden = Some(WardenState::spawn(5_000));
    ledger.record_death();

    // 非玩家击杀仅开归途星门、不消耗一次性奖杯资格。
    let non_player = ledger.record_warden_defeat_for(false);
    assert!(non_player.newly_defeated && non_player.open_return_portal);
    assert!(!non_player.grant_trophy);
    assert!(ledger.has_milestone(MS_WARDEN_DEFEATED));
    assert!(!ledger.has_milestone(MS_TROPHY_GRANTED));
    let w = ledger.warden.unwrap();
    assert_eq!((w.hp, w.phase), (0, WardenPhase::Defeated));

    // 首次玩家结算补发奖杯，但不重复开门。
    let player_claim = ledger.record_warden_defeat_for(true);
    assert!(!player_claim.newly_defeated && !player_claim.open_return_portal);
    assert!(player_claim.grant_trophy);
    assert!(ledger.has_milestone(MS_TROPHY_GRANTED));

    // 再次结算全部幂等返回 false。
    let repeat = ledger.record_warden_defeat();
    assert!(!repeat.newly_defeated && !repeat.open_return_portal && !repeat.grant_trophy);

    // 通关后死亡计数与首通耗时锁定不变。
    assert!(ledger.record_return_victory(42_000));
    assert!(ledger.has_milestone(MS_RETURNED_VICTORY));
    ledger.record_death();
    assert!(!ledger.record_return_victory(99_000));
    let summary = ledger.victory_summary().expect("应存在通关摘要");
    assert_eq!(
        (summary.clear_ms, summary.clear_count, summary.death_count),
        (42_000, 1, 1)
    );

    let snap = ledger.hud_snapshot(None);
    assert!(snap.victory && !snap.boss_active && snap.boss_hp == 0);
}

#[test]
fn codec_rejects_abnormal_warden_and_ledger_states() {
    let mut base = MainlineLedger::new();
    base.warden_spawned = true;
    let mut w = WardenState::spawn(2_000);
    w.advance(2_000, true);
    w.apply_hit(40);
    base.warden = Some(w);

    let bytes = encode_ledger(&base).unwrap();
    assert_eq!(decode_ledger(&bytes).unwrap(), base);

    // 四类非法首领不变量一律拒收。
    fn corrupt<T>(r: Result<T, MainlineError>) -> bool {
        matches!(r, Err(MainlineError::CorruptData(_)))
    }
    let bad_wardens = [
        WardenState { max_hp: 0, ..w },
        WardenState {
            hp: WARDEN_MAX_HP + 1,
            ..w
        },
        WardenState {
            crystals_mask: ALL_CRYSTALS_MASK | 0b1_0000,
            ..w
        },
        WardenState {
            phase: WardenPhase::Defeated,
            hp: 1,
            ..w
        },
    ];
    for bw in bad_wardens {
        assert!(!bw.is_valid());
        let mut bad = base.clone();
        bad.warden = Some(bw);
        assert!(corrupt(encode_ledger(&bad)));
    }
    // 异常版本、缺失/溢出 version、截断与脏字段拒收。
    let wrong_ver = format!(r#"{{"version":{}}}"#, MAINLINE_SAVE_VERSION + 1);
    assert_eq!(
        decode_ledger(wrong_ver.as_bytes()),
        Err(MainlineError::UnsupportedVersion(MAINLINE_SAVE_VERSION + 1))
    );
    assert_eq!(
        decode_ledger(br#"{"version":0}"#),
        Err(MainlineError::UnsupportedVersion(0))
    );
    assert!(corrupt(decode_ledger(
        br#"{"version":18446744073709551615}"#
    )));
    assert!(corrupt(decode_ledger(br#"{"milestones_mask":0}"#)));
    assert!(corrupt(decode_ledger(&bytes[..bytes.len() - 4])));
    let mut bad_clear = base.clone();
    bad_clear.cleared = true;
    bad_clear.clear_ms = Some(1_000);
    bad_clear.clear_count = 0;
    assert!(corrupt(encode_ledger(&bad_clear)));
}

#[test]
fn warden_advance_and_regen_step_size_determinism() {
    let run = |step_ms: u64| -> (WardenState, u32, u32, u32) {
        let mut boss = WardenState::spawn(1_000);
        assert_eq!(boss.apply_hit(80).applied_damage, shielded_damage(80, true));
        let (mut healed, mut dmg, mut hits, mut t) = (0u32, 0u32, 0u32, 1_000u64);
        while t < 9_000 {
            t = (t + step_ms).min(9_000);
            let act = boss.advance(t, true);
            healed += act.healed_hp;
            if act.attack_damage > 0 {
                dmg += act.attack_damage;
                hits += 1;
            }
        }
        (boss, healed, dmg, hits)
    };

    // 晶柱回血对任意步长与单次大跨度跳转完全无关。
    let (mut jumped, mut regen_step) = (WardenState::spawn(1_000), WardenState::spawn(1_000));
    jumped.apply_hit(80);
    regen_step.apply_hit(80);
    let h_step: u32 = (1_050..=9_000)
        .step_by(50)
        .map(|t| regen_step.advance(t, false).healed_hp)
        .sum();
    let h_jump = jumped.advance(9_000, false).healed_hp;
    assert_eq!((h_step, h_jump), (WARDEN_REGEN_HP * 8, WARDEN_REGEN_HP * 8));
    let j_state = (jumped.hp, jumped.next_regen_ms);
    assert_eq!((regen_step.hp, regen_step.next_regen_ms), j_state);

    // 攻击前摇与冷却在对齐边界的切片下保持完全一致（每次 advance 至多推进一段状态）。
    let (fine, h1, d1, c1) = run(100);
    let (mid, h2, d2, c2) = run(200);
    let (coarse, h3, d3, c3) = run(600);
    assert_eq!((h1, d1, c1), (h2, d2, c2));
    assert_eq!((h1, d1, c1), (h3, d3, c3));
    assert_eq!((fine.hp, fine.phase), (mid.hp, WardenPhase::Phase1));
    assert_eq!(fine.hp, coarse.hp);
    assert_eq!(fine.next_regen_ms, coarse.next_regen_ms);

    // 极端大游戏时钟下饱和推进不溢出。
    let mut sat = WardenState::spawn(u64::MAX - 5);
    assert_eq!(sat.advance(u64::MAX, true).attack_damage, 0);
    assert!(sat.is_valid());
}

fn assert_rel_eq(a: [Coord; 3], base_a: [Coord; 3], b: [Coord; 3], base_b: [Coord; 3]) {
    assert_eq!(
        [a[0] - base_a[0], a[1] - base_a[1], a[2] - base_a[2]],
        [b[0] - base_b[0], b[1] - base_b[1], b[2] - base_b[2]]
    );
}

#[test]
fn far_coord_sanctum_and_arena_determinism() {
    let origin: [Coord; 3] = [0, 64, 0];
    let (o_peds, o_pit) = (pedestal_positions(origin), portal_pit_cells(origin));
    let (o_min, o_max) = sanctum_chamber_bounds(origin);
    let o_crystals = void_sanctum_crystal_positions(origin);
    let probe_off: [Coord; 3] = [1_200, 12, -900];
    let add = |a: [Coord; 3], b: [Coord; 3]| [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
    let o_bearing = sanctum_bearing(origin, add(origin, probe_off));
    let far_anchors: [[Coord; 3]; 3] = [
        [1_000_000_000, 64, -1_000_000_000],
        [-HORIZONTAL_LIMIT + 64, 64, HORIZONTAL_LIMIT - 64],
        [HORIZONTAL_LIMIT - 64, 64, -HORIZONTAL_LIMIT + 64],
    ];
    for anchor in far_anchors {
        for (a, b) in pedestal_positions(anchor).into_iter().zip(o_peds) {
            assert_rel_eq(a, anchor, b, origin);
        }
        for (a, b) in portal_pit_cells(anchor).into_iter().zip(o_pit) {
            assert_rel_eq(a, anchor, b, origin);
        }
        let (bmin, bmax) = sanctum_chamber_bounds(anchor);
        assert_rel_eq(bmin, anchor, o_min, origin);
        assert_rel_eq(bmax, anchor, o_max, origin);
        for (a, b) in void_sanctum_crystal_positions(anchor)
            .into_iter()
            .zip(o_crystals)
        {
            assert_rel_eq(a, anchor, b, origin);
        }
        assert_eq!(sanctum_bearing(anchor, add(anchor, probe_off)), o_bearing);

        // 远坐标账本编解码往返一致。
        let mut ledger = MainlineLedger::new();
        ledger.sanctum_anchor = Some(anchor);
        ledger.warden = Some(WardenState::spawn(12_345));
        let back = decode_ledger(&encode_ledger(&ledger).unwrap()).unwrap();
        assert_eq!(back.sanctum_anchor, Some(anchor));
    }
}
