//! `life_env` 定时状态效果修正辅助的单元测试。

use super::hazard::apply_effect_tick_hp;
use crate::authority::life_env::{adjusted_fall_damage, adjusted_fire_damage, should_drown};
use mw_mod_vitals::{StatusEffects, StatusKind};

#[test]
fn fire_resist_negates_fire_and_lava_damage() {
    let mut fx = StatusEffects::new();
    assert_eq!(adjusted_fire_damage(0, &fx), 0);
    assert_eq!(adjusted_fire_damage(6, &fx), 6);

    fx.apply(StatusKind::FireResist, 0, 5_000);
    assert_eq!(adjusted_fire_damage(6, &fx), 0);
    assert_eq!(adjusted_fire_damage(u32::MAX, &fx), 0);

    // 到期后恢复正常伤害
    fx.tick(5_000);
    assert_eq!(adjusted_fire_damage(6, &fx), 6);
}

#[test]
fn slow_falling_negates_fall_damage() {
    let mut fx = StatusEffects::new();
    assert_eq!(adjusted_fall_damage(0, &fx), 0);
    assert_eq!(adjusted_fall_damage(9, &fx), 9);

    fx.apply(StatusKind::SlowFalling, 0, 3_000);
    assert_eq!(adjusted_fall_damage(9, &fx), 0);
    assert_eq!(adjusted_fall_damage(u32::MAX, &fx), 0);

    fx.tick(3_000);
    assert_eq!(adjusted_fall_damage(9, &fx), 9);
}

#[test]
fn water_breathing_prevents_drowning_only_while_active() {
    let mut fx = StatusEffects::new();
    assert!(!should_drown(1, &fx));
    assert!(!should_drown(15_000, &fx));
    assert!(should_drown(0, &fx));

    fx.apply(StatusKind::WaterBreathing, 0, 4_000);
    assert!(!should_drown(0, &fx));
    assert!(!should_drown(100, &fx));

    fx.tick(3_999);
    assert!(!should_drown(0, &fx));

    fx.tick(1);
    assert!(should_drown(0, &fx));
}

#[test]
fn regeneration_heals_and_caps_at_max_hp() {
    let mut fx = StatusEffects::new();
    // 一级再生每 2500ms 回复 1 HP，推进 10_000ms 产生 4 点回复。
    fx.apply(StatusKind::Regeneration, 0, 10_000);
    let (hp, delta) = apply_effect_tick_hp(18, 20, 10_000, &mut fx);
    assert_eq!((hp, delta), (20, 2));
    assert!(fx.is_empty());

    // 满血时回复被封顶，净变化为 0。
    fx.apply(StatusKind::Regeneration, 0, 5_000);
    let (hp, delta) = apply_effect_tick_hp(20, 20, 5_000, &mut fx);
    assert_eq!((hp, delta), (20, 0));

    // 已高于上限时不压低现有生命值。
    fx.apply(StatusKind::Regeneration, 0, 5_000);
    let (hp, delta) = apply_effect_tick_hp(24, 20, 5_000, &mut fx);
    assert_eq!((hp, delta), (24, 0));
}

#[test]
fn poison_stops_at_one_hp_and_does_not_affect_dead() {
    let mut fx = StatusEffects::new();
    // 一级中毒每 1250ms 扣 1 HP，推进 10_000ms 产生 8 点伤害。
    fx.apply(StatusKind::Poison, 0, 10_000);
    let (hp, delta) = apply_effect_tick_hp(5, 20, 10_000, &mut fx);
    assert_eq!((hp, delta), (1, -4));

    // 已在 1 HP 时继续中毒仍保留 1 HP。
    fx.apply(StatusKind::Poison, 0, 2_500);
    let (hp, delta) = apply_effect_tick_hp(1, 20, 2_500, &mut fx);
    assert_eq!((hp, delta), (1, 0));

    // 死亡状态下仍推进效果计时，但不修改 HP。
    fx.apply(StatusKind::Regeneration, 0, 5_000);
    let (hp, delta) = apply_effect_tick_hp(0, 20, 5_000, &mut fx);
    assert_eq!((hp, delta), (0, 0));
    assert!(fx.is_empty());
}

#[test]
fn combined_regeneration_and_poison_is_deterministic_across_splits() {
    let mut whole = StatusEffects::new();
    whole.apply(StatusKind::Regeneration, 0, 5_000);
    whole.apply(StatusKind::Poison, 0, 5_000);
    let (hp_whole, delta_whole) = apply_effect_tick_hp(10, 20, 5_000, &mut whole);
    // 5000ms 内：再生 +2，中毒 -4 => 净变化 -2。
    assert_eq!((hp_whole, delta_whole), (8, -2));

    let mut stepped = StatusEffects::new();
    stepped.apply(StatusKind::Regeneration, 0, 5_000);
    stepped.apply(StatusKind::Poison, 0, 5_000);
    let mut hp_step = 10;
    let mut total_delta = 0i64;
    for _ in 0..10 {
        let (next, d) = apply_effect_tick_hp(hp_step, 20, 500, &mut stepped);
        hp_step = next;
        total_delta += d;
    }
    assert_eq!((hp_step, total_delta), (hp_whole, delta_whole));
}

fn effect_test_host(feet: [f64; 3], health: u32) -> super::super::state::AuthorityState {
    use super::super::state::AuthorityState;
    use super::super::terrain::TerrainModule;
    use mw_mod_diet::{Intensity, PlayerDiet};
    use mw_mod_vitals::VitalsRec;
    use mw_runtime::{ModuleSet, WorldConfig};
    use mw_session::PlayerId;
    use mw_world::{Chunk, ChunkPos, LocalPos, NameTable};
    use std::sync::Arc;

    let names = Arc::new(NameTable::from_names(
        ["air", "stone", "lava", "water", "chest"]
            .map(|n| format!("base:{n}"))
            .into(),
    ));
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), mw_world::BlockId(1));
        }
    }
    for y in [1, 2] {
        chunk.set(LocalPos::new(3, y, 3), mw_world::BlockId(2));
        chunk.set(LocalPos::new(5, y, 3), mw_world::BlockId(3));
    }
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    let p = PlayerId(1);
    st.admit_player(p, None, feet, 0);
    st.grants
        .grant(
            super::super::grants::hash_ticket(&[p.0 as u8; 32]),
            p,
            1,
            ChunkPos::new(0, 0, 0),
        )
        .unwrap();
    st.stand_for_test(p, feet);
    st.life
        .diets
        .state
        .insert(p.0, PlayerDiet::new(Intensity::Standard));
    let cfg = st.life.vitals.state.config().clone();
    let mut rec = VitalsRec::fresh(&cfg);
    rec.snap.health = health;
    st.life.vitals.state.insert(p.0, rec, 0);
    st.online.active_players.insert(p, 0);
    st
}

#[test]
fn host_fire_resist_negates_lava_and_fire_damage() {
    use mw_mod_vitals::DamageSource;
    use mw_session::PlayerId;

    let p = PlayerId(1);
    let mut st = effect_test_host([3.5, 1.0, 3.5], 20);
    assert_eq!(st.surroundings(p).fire_resist, 0);

    assert!(st.apply_status_effect(p, StatusKind::FireResist, 0, 5_000));
    assert_eq!(st.surroundings(p).fire_resist, 100);
    assert!(!st.plan_hurt(p, 6, DamageSource::Fire).unwrap().hit_landed);
    assert!(!st.plan_hurt(p, 4, DamageSource::Lava).unwrap().hit_landed);

    st.tick_status_effects(p, 5_000, 5_000).unwrap();
    assert!(st.status_effects(p).is_none());
    assert_eq!(st.surroundings(p).fire_resist, 0);
    assert!(st.plan_hurt(p, 6, DamageSource::Fire).unwrap().hit_landed);
}

#[test]
fn host_slow_falling_negates_fall_damage() {
    use mw_mod_vitals::DamageSource;
    use mw_session::PlayerId;

    let p = PlayerId(1);
    let mut st = effect_test_host([1.5, 1.0, 1.5], 20);
    assert!(st.plan_hurt(p, 8, DamageSource::Fall).unwrap().hit_landed);

    assert!(st.apply_status_effect(p, StatusKind::SlowFalling, 0, 3_000));
    assert!(!st.plan_hurt(p, 8, DamageSource::Fall).unwrap().hit_landed);

    st.tick_status_effects(p, 3_000, 3_000).unwrap();
    assert!(st.plan_hurt(p, 8, DamageSource::Fall).unwrap().hit_landed);
}

#[test]
fn host_water_breathing_prevents_drowning() {
    use mw_mod_vitals::DamageSource;
    use mw_session::PlayerId;

    let p = PlayerId(1);
    let mut st = effect_test_host([5.5, 1.0, 3.5], 20);
    assert!(st.surroundings(p).head_in_water);
    assert!(
        st.plan_hurt(p, 2, DamageSource::Drowning)
            .unwrap()
            .hit_landed
    );

    st.apply_status_effect(p, StatusKind::WaterBreathing, 0, 4_000);
    assert!(!st.surroundings(p).head_in_water);
    assert!(
        !st.plan_hurt(p, 2, DamageSource::Drowning)
            .unwrap()
            .hit_landed
    );

    st.tick_status_effects(p, 4_000, 4_000).unwrap();
    assert!(st.surroundings(p).head_in_water);
    assert!(
        st.plan_hurt(p, 2, DamageSource::Drowning)
            .unwrap()
            .hit_landed
    );
}

#[test]
fn host_regeneration_heals_via_tick_and_caps_at_max() {
    use mw_session::PlayerId;

    let p = PlayerId(1);
    let mut st = effect_test_host([1.5, 1.0, 1.5], 18);
    st.apply_status_effect(p, StatusKind::Regeneration, 0, 10_000);
    st.tick_status_effects(p, 10_000, 10_000).unwrap();
    assert_eq!(st.life.vitals.rec(p.0).unwrap().health(), 20);
    assert!(st.status_effects(p).is_none());
}

#[test]
fn host_poison_damages_via_tick_and_leaves_one_hp() {
    use mw_session::PlayerId;

    let p = PlayerId(1);
    let mut st = effect_test_host([1.5, 1.0, 1.5], 5);
    st.apply_status_effect(p, StatusKind::Poison, 0, 10_000);
    st.tick_status_effects(p, 10_000, 10_000).unwrap();
    assert_eq!(st.life.vitals.rec(p.0).unwrap().health(), 1);
    assert!(!st.life.vitals.rec(p.0).unwrap().is_dead());
    assert!(st.status_effects(p).is_none());
}
