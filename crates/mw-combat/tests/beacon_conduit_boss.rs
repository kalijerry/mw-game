use mw_combat::{
    beacon_range_for_layers, conduit_affects_pos, conduit_can_attack_hostile, evaluate_conduit,
    mix_beam_color, pyramid_required_blocks, pyramid_valid_layers, validate_wither_summon,
    wither_summon_offsets, within_sphere_coord, BeaconPower, BeaconSelection, BeaconState,
    RgbColor, SummonMaterial, SummonOrientation, WitherBossState, WitherDamageKind, WitherPhase,
    WitherProjectileKind, WitherStepEvent, WitherSummonPattern, CONDUIT_ATTACK_DAMAGE,
    CONDUIT_ATTACK_RANGE, WITHER_ARMORED_THRESHOLD, WITHER_CHARGED_SHOT_PERIOD,
    WITHER_DECAY_EFFECT_LEVEL, WITHER_MAX_HEALTH, WITHER_PRIMARY_COOLDOWN_TICKS,
    WITHER_SIDE_COOLDOWN_TICKS, WITHER_SPAWN_EXPLOSION_POWER, WITHER_SPAWN_EXPLOSION_RADIUS,
    WITHER_STAR_CORE_DROP_COUNT,
};
use mw_coord::Coord;

fn valid_pattern(base_pos: [Coord; 3], orientation: SummonOrientation) -> WitherSummonPattern {
    WitherSummonPattern {
        base_pos,
        orientation,
        stem_bottom: SummonMaterial::SoulSoil,
        stem_top: SummonMaterial::SoulSoil,
        arm_left: SummonMaterial::SoulSoil,
        arm_right: SummonMaterial::SoulSoil,
        skull_left: SummonMaterial::ScorchedSkull,
        skull_center: SummonMaterial::ScorchedSkull,
        skull_right: SummonMaterial::ScorchedSkull,
        wing_air_left: SummonMaterial::Empty,
        wing_air_right: SummonMaterial::Empty,
    }
}

#[test]
fn wither_summon_validation_and_offsets() {
    let base = [10, 64, -20];
    let offsets = wither_summon_offsets(SummonOrientation::AlongX);
    assert_eq!(offsets.soul_soil.len(), 4);
    assert_eq!(offsets.skulls.len(), 3);
    assert_eq!(offsets.required_empty.len(), 2);

    assert_eq!(
        validate_wither_summon(valid_pattern(base, SummonOrientation::AlongX)),
        Some([10, 65, -20])
    );
    assert_eq!(
        validate_wither_summon(valid_pattern(base, SummonOrientation::AlongZ)),
        Some([10, 65, -20])
    );

    let mut blocked_wing = valid_pattern(base, SummonOrientation::AlongX);
    blocked_wing.wing_air_left = SummonMaterial::Other;
    assert_eq!(validate_wither_summon(blocked_wing), None);

    let mut missing_skull = valid_pattern(base, SummonOrientation::AlongX);
    missing_skull.skull_right = SummonMaterial::Empty;
    assert_eq!(validate_wither_summon(missing_skull), None);

    let mut wrong_stem = valid_pattern(base, SummonOrientation::AlongX);
    wrong_stem.stem_bottom = SummonMaterial::Other;
    assert_eq!(validate_wither_summon(wrong_stem), None);

    // Coord::MAX 上溢保护
    let max_base = [0, Coord::MAX, 0];
    assert_eq!(
        validate_wither_summon(valid_pattern(max_base, SummonOrientation::AlongX)),
        None
    );
}

#[test]
fn wither_charge_explosion_projectiles_armored_and_defeat() {
    let mut boss =
        WitherBossState::try_summon(valid_pattern([0, 64, 0], SummonOrientation::AlongX))
            .expect("valid summon")
            .with_charge_ticks(20);

    assert!(boss.is_invulnerable());
    assert_eq!(boss.decay_effect_level(), 0);
    assert_eq!(boss.health_permille(), 1_000);
    // 蓄力期无敌
    assert_eq!(
        boss.apply_damage(100, WitherDamageKind::Melee),
        WitherStepEvent::None
    );
    assert_eq!(boss.health, WITHER_MAX_HEALTH);

    // 未结束蓄力
    assert!(boss.advance_ticks(10, true).is_empty());
    // 蓄力完成触发大爆炸并进入浮空阶段
    let exploded = boss.advance_ticks(10, true);
    assert_eq!(
        exploded,
        vec![WitherStepEvent::SpawnExplosionTriggered {
            center: [0, 65, 0],
            radius: WITHER_SPAWN_EXPLOSION_RADIUS,
            power: WITHER_SPAWN_EXPLOSION_POWER,
        }]
    );
    assert_eq!(boss.phase, WitherPhase::Airborne);
    assert_eq!(boss.decay_effect_level(), WITHER_DECAY_EFFECT_LEVEL);

    // 按固定刻推进验证第 4 发主弹为破坏强化弹
    let mut charged_count = 0usize;
    let mut decay_count = 0usize;
    for _ in 0..WITHER_CHARGED_SHOT_PERIOD {
        let events = boss.advance_ticks(u64::from(WITHER_PRIMARY_COOLDOWN_TICKS), true);
        for ev in events {
            if let WitherStepEvent::FiredProjectile { kind } = ev {
                match kind {
                    WitherProjectileKind::ChargedDestructive { decay_level, .. } => {
                        assert_eq!(decay_level, WITHER_DECAY_EFFECT_LEVEL);
                        charged_count += 1;
                    }
                    WitherProjectileKind::DecayBolt { decay_level, .. } => {
                        assert_eq!(decay_level, WITHER_DECAY_EFFECT_LEVEL);
                        decay_count += 1;
                    }
                }
            }
        }
    }
    assert_eq!(charged_count, 1);
    assert!(decay_count >= 3);

    // 侧头颅无目标不发射
    let no_target_events = boss.advance_ticks(u64::from(WITHER_SIDE_COOLDOWN_TICKS), false);
    assert!(no_target_events.is_empty());

    // 半血触发防箭护盾
    let enter = boss.apply_damage(
        WITHER_MAX_HEALTH - WITHER_ARMORED_THRESHOLD,
        WitherDamageKind::Melee,
    );
    assert_eq!(enter, WitherStepEvent::EnteredArmoredCharge);
    assert!(boss.is_arrow_shielded());
    assert_eq!(boss.health_permille(), 500);
    // 弓箭被免疫
    assert_eq!(
        boss.apply_damage(80, WitherDamageKind::Arrow),
        WitherStepEvent::None
    );
    assert_eq!(boss.health, WITHER_ARMORED_THRESHOLD);

    // 近战击杀掉落星辰核心且不重复掉落
    let defeat = boss.apply_damage(WITHER_ARMORED_THRESHOLD, WitherDamageKind::Melee);
    assert_eq!(
        defeat,
        WitherStepEvent::Defeated {
            star_core_drops: WITHER_STAR_CORE_DROP_COUNT
        }
    );
    assert!(boss.is_defeated());
    assert_eq!(
        boss.apply_damage(50, WitherDamageKind::Melee),
        WitherStepEvent::None
    );
    assert!(boss.advance_ticks(100, true).is_empty());
}

#[test]
fn beacon_pyramid_layers_ranges_buffs_and_beam_color_mixing() {
    let req: Vec<_> = (0..=5).map(pyramid_required_blocks).collect();
    assert_eq!(req, vec![None, Some(9), Some(25), Some(49), Some(81), None]);
    assert_eq!(pyramid_valid_layers([false, true, true, true]), 0);
    assert_eq!(pyramid_valid_layers([true, true, false, true]), 2);
    assert_eq!(pyramid_valid_layers([true; 4]), 4);
    let ranges: Vec<_> = (0..=4).map(beacon_range_for_layers).collect();
    assert_eq!(ranges, vec![None, Some(20), Some(30), Some(40), Some(50)]);

    // 光柱混色：空切片为纯白，首层直接赋值，后续层整数均值
    let red = RgbColor::new(255, 0, 0);
    let green = RgbColor::new(0, 255, 0);
    let blue = RgbColor::new(0, 0, 255);
    assert_eq!(mix_beam_color(&[]), RgbColor::WHITE);
    assert_eq!(mix_beam_color(&[red]), red);
    assert_eq!(mix_beam_color(&[red, blue]), RgbColor::new(127, 0, 127));
    assert_eq!(
        mix_beam_color(&[red, blue, green]),
        RgbColor::new(63, 127, 63)
    );

    let sel = |primary, secondary| Some(BeaconSelection { primary, secondary });
    let eval = |layers, sky, glass, selection| {
        BeaconState::evaluate([0, 64, 0], layers, sky, glass, selection)
    };

    // 4 层露天信标选择急迫 II
    let glass = [red, blue];
    let beacon = eval(
        [true; 4],
        true,
        &glass,
        sel(BeaconPower::Haste, Some(BeaconPower::Haste)),
    );
    assert!(beacon.is_active() && beacon.active_range() == Some(50));
    assert_eq!(beacon.beam_color, RgbColor::new(127, 0, 127));
    assert!(beacon.affects_pos([50, 64, 0]) && !beacon.affects_pos([51, 64, 0]));
    let (p, s) = beacon.active_buffs();
    assert_eq!(
        (p.expect("p").power, p.expect("p").level),
        (BeaconPower::Haste, 2)
    );
    assert!(s.is_none());

    // 4 层副选再生
    let regen = eval(
        [true; 4],
        true,
        &[],
        sel(BeaconPower::Strength, Some(BeaconPower::Regeneration)),
    );
    let (p, s) = regen.active_buffs();
    assert_eq!(
        (p.expect("p").power, p.expect("p").level),
        (BeaconPower::Strength, 1)
    );
    assert_eq!(s.expect("s").power, BeaconPower::Regeneration);

    // 层数不足或非露天时不生效
    let str_sel = sel(BeaconPower::Strength, None);
    let low = eval([true, false, false, false], true, &[], str_sel);
    assert_eq!(low.active_buffs(), (None, None));
    let blocked = eval([true; 4], false, &[], sel(BeaconPower::Speed, None));
    assert!(!blocked.is_active() && blocked.active_buffs() == (None, None));
}

#[test]
fn conduit_tiers_and_extreme_coord_overflow_safety() {
    assert!(!evaluate_conduit(false, 42).active && !evaluate_conduit(true, 15).active);
    let c16 = evaluate_conduit(true, 16);
    assert!(c16.active && c16.radius == 32 && !c16.can_attack_hostiles);
    assert!(c16.grants_water_breathing && c16.grants_night_vision && c16.grants_haste);
    assert_eq!(evaluate_conduit(true, 21).radius, 48);
    assert_eq!(evaluate_conduit(true, 28).radius, 64);
    assert_eq!(evaluate_conduit(true, 35).radius, 80);

    let c42 = evaluate_conduit(true, 42);
    assert_eq!(c42.radius, 96);
    assert!(c42.can_attack_hostiles);
    assert_eq!(c42.attack_range, CONDUIT_ATTACK_RANGE);
    assert_eq!(c42.attack_damage, CONDUIT_ATTACK_DAMAGE);
    assert!(conduit_affects_pos(&c42, [0, 40, 0], [96, 40, 0]));
    assert!(!conduit_affects_pos(&c42, [0, 40, 0], [97, 40, 0]));
    assert!(conduit_can_attack_hostile(
        &c42,
        [0, 40, 0],
        [8, 40, 0],
        true
    ));
    assert!(!conduit_can_attack_hostile(
        &c42,
        [0, 40, 0],
        [8, 40, 0],
        false
    ));
    assert!(!conduit_can_attack_hostile(
        &c42,
        [0, 40, 0],
        [9, 40, 0],
        true
    ));
    assert_eq!(evaluate_conduit(true, 100).frame_blocks, 42);

    // 极端 Coord::MIN / Coord::MAX 跨界 i128 防溢出
    let min_pos = [Coord::MIN; 3];
    let max_pos = [Coord::MAX; 3];
    assert!(within_sphere_coord(min_pos, min_pos, 0));
    assert!(!within_sphere_coord(min_pos, max_pos, 50));
    assert!(!within_sphere_coord(min_pos, max_pos, u64::MAX));
    let near = [Coord::MIN.saturating_add(50), 0, 0];
    let far = [Coord::MIN.saturating_add(51), 0, 0];
    assert!(within_sphere_coord([Coord::MIN, 0, 0], near, 50));
    assert!(!within_sphere_coord([Coord::MIN, 0, 0], far, 50));
}
