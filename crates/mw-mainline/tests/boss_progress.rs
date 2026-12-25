//! 界核守卫首领战、晶柱减伤/回血、四幕幂等账本与存档编解码测试。

use mw_coord::HORIZONTAL_LIMIT;
use mw_mainline::{
    decode_ledger, encode_ledger, melee_damage, sanctum_anchor, shielded_damage, AttackStage,
    MainlineAct, MainlineError, MainlineHudSnapshot, MainlineLedger, PedestalOutcome, WardenPhase,
    WardenState, ALL_CRYSTALS_MASK, CRYSTAL_SWORD_DAMAGE, FIST_MELEE_DAMAGE, MAINLINE_BLOCKS,
    MAINLINE_ENTITIES, MAINLINE_ITEMS, MS_ALL_PEDESTALS_LIT, MS_CRYSTAL_GEAR_CRAFTED,
    MS_DEEP_CRYSTAL_MINED, MS_ENTERED_CINDER_RIFT, MS_ENTERED_VOID_SANCTUM, MS_RETURNED_VICTORY,
    MS_RIFT_SENTINEL_DEFEATED, MS_SANCTUM_LOCATED, WARDEN_MAX_HP, WARDEN_P1_DAMAGE,
    WARDEN_P2_DAMAGE,
};
use std::collections::BTreeSet;

#[test]
fn frozen_id_lists_and_melee_damage_table() {
    assert_eq!(MAINLINE_BLOCKS.len(), 9);
    assert_eq!(
        MAINLINE_BLOCKS
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            .len(),
        9
    );
    assert_eq!(MAINLINE_ITEMS.len(), 14);
    assert_eq!(
        MAINLINE_ITEMS
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            .len(),
        14
    );
    assert_eq!(MAINLINE_ENTITIES.len(), 2);

    assert_eq!(melee_damage(Some("crystal_sword")), CRYSTAL_SWORD_DAMAGE);
    assert_eq!(
        melee_damage(Some("base:crystal_sword")),
        CRYSTAL_SWORD_DAMAGE
    );
    assert_eq!(melee_damage(Some("iron_sword")), 7);
    assert_eq!(melee_damage(Some("bronze_sword")), 6);
    assert_eq!(melee_damage(Some("copper_sword")), 6);
    assert_eq!(melee_damage(Some("stone_sword")), 5);
    assert_eq!(melee_damage(Some("crystal_pick")), 5);
    assert_eq!(melee_damage(Some("wooden_sword")), 4);
    assert_eq!(melee_damage(None), FIST_MELEE_DAMAGE);
    assert_eq!(melee_damage(Some("stick")), FIST_MELEE_DAMAGE);
}

#[test]
fn shield_damage_reduction_and_regen_are_step_invariant() {
    assert_eq!(shielded_damage(0, true), 0);
    assert_eq!(shielded_damage(1, true), 1);
    assert_eq!(shielded_damage(4, true), 1);
    assert_eq!(shielded_damage(5, true), 2);
    assert_eq!(shielded_damage(7, true), 2);
    assert_eq!(shielded_damage(10, true), 3);
    assert_eq!(shielded_damage(100, true), 25);
    assert_eq!(shielded_damage(200, true), 50);
    assert_eq!(shielded_damage(10, false), 10);

    let mut stepped = WardenState::spawn(1_000);
    let mut jumped = WardenState::spawn(1_000);
    assert_eq!(stepped.apply_hit(40).applied_damage, 10);
    assert_eq!(jumped.apply_hit(40).applied_damage, 10);
    assert_eq!(stepped.hp, WARDEN_MAX_HP - 10);

    let mut healed_step = 0;
    for t in (1_000..=6_000).step_by(250) {
        healed_step += stepped.advance(t, false).healed_hp;
    }
    let healed_jump = jumped.advance(6_000, false).healed_hp;
    assert_eq!(healed_step, 10);
    assert_eq!(healed_jump, 10);
    assert_eq!(stepped.hp, WARDEN_MAX_HP);
    assert_eq!(jumped.hp, WARDEN_MAX_HP);
    assert_eq!(stepped.next_regen_ms, jumped.next_regen_ms);
}

#[test]
fn crystals_break_triggers_phase2_stops_regen_and_allows_kill() {
    let mut boss = WardenState::spawn(0);
    assert_eq!(boss.crystals_mask, ALL_CRYSTALS_MASK);

    // 一阶段攻击前摇 -> 释放 -> 冷却 -> 就绪。
    assert_eq!(boss.advance(0, true).attack_damage, 0);
    assert!(matches!(
        boss.attack,
        AttackStage::WindingUp {
            damage: WARDEN_P1_DAMAGE,
            ..
        }
    ));
    assert_eq!(boss.advance(600, true).attack_damage, WARDEN_P1_DAMAGE);
    assert!(matches!(boss.attack, AttackStage::Cooldown { .. }));
    assert_eq!(boss.advance(2_400, true).attack_damage, 0);
    assert_eq!(boss.attack, AttackStage::Ready);

    // 摧毁 3 根仍保有护盾；摧毁第 4 根破盾并进二阶段。
    for idx in 0..3 {
        let out = boss.destroy_crystal(idx);
        assert!(out.destroyed);
        assert!(!out.shield_broken);
        assert!(boss.shield_active());
    }
    assert!(!boss.destroy_crystal(0).destroyed);
    let broken = boss.destroy_crystal(3);
    assert!(broken.destroyed && broken.shield_broken && broken.entered_phase2);
    assert_eq!(boss.phase, WardenPhase::Phase2);

    // 破盾后全额伤害且不再回血。
    let hit = boss.apply_hit(50);
    assert!(!hit.shielded);
    assert_eq!(hit.applied_damage, 50);
    assert_eq!(boss.advance(5_000, true).healed_hp, 0);
    assert!(matches!(
        boss.attack,
        AttackStage::WindingUp {
            damage: WARDEN_P2_DAMAGE,
            ..
        }
    ));
    assert_eq!(boss.advance(5_400, true).attack_damage, WARDEN_P2_DAMAGE);

    let kill = boss.apply_hit(200);
    assert!(kill.defeated && kill.open_return_portal && kill.remaining_hp == 0);
    assert_eq!(boss.phase, WardenPhase::Defeated);
    assert_eq!(boss.apply_hit(100).applied_damage, 0);
}

#[test]
fn half_hp_triggers_phase2_even_with_crystals_alive() {
    let mut boss = WardenState::spawn(0);
    let hit = boss.apply_hit(400);
    assert!(hit.shielded);
    assert_eq!(hit.applied_damage, 100);
    assert_eq!(boss.hp, 100);
    assert!(hit.entered_phase2);
    assert_eq!(boss.phase, WardenPhase::Phase2);
}

#[test]
fn four_act_ledger_idempotent_victory_and_hud_snapshot() {
    let mut ledger = MainlineLedger::new();
    let anchor = sanctum_anchor(7);
    ledger.sanctum_anchor = Some(anchor);
    assert_eq!(ledger.current_act(), MainlineAct::Act1CrystalGear);
    assert!(!ledger.record_return_victory(10_000));

    assert!(ledger.mark_milestone(MS_DEEP_CRYSTAL_MINED).unwrap());
    assert!(!ledger.mark_milestone(MS_DEEP_CRYSTAL_MINED).unwrap());
    assert!(ledger
        .mark_milestone(MS_CRYSTAL_GEAR_CRAFTED | MS_ENTERED_CINDER_RIFT)
        .unwrap());
    assert_eq!(ledger.current_act(), MainlineAct::Act2CinderRift);

    ledger
        .mark_milestone(MS_RIFT_SENTINEL_DEFEATED | MS_SANCTUM_LOCATED)
        .unwrap();
    assert_eq!(ledger.current_act(), MainlineAct::Act3SanctumGate);
    let snap3 = ledger.hud_snapshot(Some([0, 64, 0]));
    assert_eq!(snap3.act, 3);
    assert!(!snap3.sanctum_hint.is_empty());

    for idx in 0..3 {
        assert!(matches!(
            ledger.light_pedestal(idx),
            PedestalOutcome::Lit { .. }
        ));
    }
    assert!(matches!(
        ledger.light_pedestal(3),
        PedestalOutcome::PortalOpened { lit_count: 4 }
    ));
    assert!(ledger.has_milestone(MS_ALL_PEDESTALS_LIT));
    assert_eq!(ledger.current_act(), MainlineAct::Act4VoidSanctum);

    ledger.mark_milestone(MS_ENTERED_VOID_SANCTUM).unwrap();
    ledger.warden_spawned = true;
    ledger.warden = Some(WardenState::spawn(50_000));
    ledger.record_death();
    let snap4 = ledger.hud_snapshot(Some(anchor));
    assert_eq!(
        snap4,
        MainlineHudSnapshot {
            act: 4,
            sanctum_hint: "已抵达圣所".to_string(),
            pedestals_lit: 4,
            boss_active: true,
            boss_hp: WARDEN_MAX_HP,
            boss_max_hp: WARDEN_MAX_HP,
            crystals_alive: 4,
            victory: false,
        }
    );

    let first_defeat = ledger.record_warden_defeat();
    assert!(
        first_defeat.newly_defeated && first_defeat.grant_trophy && first_defeat.open_return_portal
    );
    let second_defeat = ledger.record_warden_defeat();
    assert!(
        !second_defeat.newly_defeated
            && !second_defeat.grant_trophy
            && !second_defeat.open_return_portal
    );

    assert!(ledger.record_return_victory(123_456));
    assert!(!ledger.record_return_victory(999_999));
    assert!(ledger.has_milestone(MS_RETURNED_VICTORY));
    let summary = ledger.victory_summary().unwrap();
    assert_eq!(summary.clear_ms, 123_456);
    assert_eq!(summary.clear_count, 1);
    assert_eq!(summary.death_count, 1);
}

#[test]
fn codec_round_trips_and_rejects_corrupt_or_unknown_versions() {
    let mut ledger = MainlineLedger::new();
    ledger.sanctum_anchor = Some([-HORIZONTAL_LIMIT + 50, 24, HORIZONTAL_LIMIT - 50]);
    ledger.warden_spawned = true;
    ledger.warden = Some(WardenState::spawn(4_000));
    ledger
        .mark_milestone(MS_DEEP_CRYSTAL_MINED | MS_SANCTUM_LOCATED)
        .unwrap();
    ledger.light_pedestal(1);
    ledger.record_death();

    let bytes = encode_ledger(&ledger).unwrap();
    let decoded = decode_ledger(&bytes).unwrap();
    assert_eq!(decoded, ledger);

    assert!(matches!(
        decode_ledger(b""),
        Err(MainlineError::CorruptData(_))
    ));
    assert!(matches!(
        decode_ledger(&bytes[..bytes.len() / 2]),
        Err(MainlineError::CorruptData(_))
    ));
    let bad_ver = br#"{"version":2}"#;
    assert_eq!(
        decode_ledger(bad_ver),
        Err(MainlineError::UnsupportedVersion(2))
    );

    let mut val: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    val["unexpected_field"] = serde_json::json!(true);
    assert!(matches!(
        decode_ledger(&serde_json::to_vec(&val).unwrap()),
        Err(MainlineError::CorruptData(_))
    ));

    let mut bad_ms = ledger.clone();
    bad_ms.milestones_mask |= 1 << 30;
    assert!(matches!(
        encode_ledger(&bad_ms),
        Err(MainlineError::InvalidMilestone(_))
    ));

    let mut bad_ped = ledger.clone();
    bad_ped.pedestals.lit_mask = 0b10_0000;
    assert!(matches!(
        encode_ledger(&bad_ped),
        Err(MainlineError::CorruptData(_))
    ));

    let mut bad_clear = ledger.clone();
    bad_clear.cleared = true;
    bad_clear.clear_ms = None;
    assert!(matches!(
        encode_ledger(&bad_clear),
        Err(MainlineError::CorruptData(_))
    ));

    let mut bad_boss = ledger;
    bad_boss.warden.as_mut().unwrap().hp = WARDEN_MAX_HP + 1;
    assert!(matches!(
        encode_ledger(&bad_boss),
        Err(MainlineError::CorruptData(_))
    ));
}
