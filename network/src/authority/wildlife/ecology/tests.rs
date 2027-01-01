//! 纯底座生态单元与集成测试：覆盖光照 0 刷怪门控、24/32/128 格球、
//! 64 位 [`Coord`]、和平清场、繁殖/停长金花/命名牌/拴绳与存读回放一致性。

use super::super::base_ecology::{
    accepts_breed_item, can_spawn_mob_spec, can_spawn_night_mob, night_mob_spec,
    passive_animal_spec, roll_drops_deterministic, BreedPairState, NightMobAttack, CHANCE_BPS_FULL,
    NIGHT_MOBS, PASSIVE_ANIMALS,
};
use super::rules::{
    accepts_base_breed_item, all_kind_names, baby_spec, base_actor_spec, despawn_decision,
    should_soft_despawn, spawn_distance_ok, DespawnDecision, DESPAWN_HARD_DIST_MM,
    DESPAWN_SOFT_DIST_MM, SOFT_DESPAWN_IDLE_MS, SPAWN_MIN_DIST_MM,
};
use super::{BreedResult, LeashTarget, DOMAIN};
use crate::authority::wildlife::Wildlife;
use mw_coord::Coord;
use mw_runtime::{MemoryStore, Residency, StateStore};
use mw_world::ChunkPos;
use std::collections::BTreeSet;

#[test]
fn specs_cover_all_roles_and_lookups() {
    assert_eq!(NIGHT_MOBS.len(), 3);
    let stalker = night_mob_spec("base:night_stalker").unwrap();
    let archer = night_mob_spec("base:bone_archer").unwrap();
    let burst = night_mob_spec("base:spark_burst").unwrap();
    assert!(matches!(stalker.attack, NightMobAttack::Melee));
    assert!(matches!(archer.attack, NightMobAttack::Ranged { .. }));
    assert!(matches!(burst.attack, NightMobAttack::Burst { .. }));
    assert!(NIGHT_MOBS
        .iter()
        .all(|m| m.max_hp > 0 && !m.drops.is_empty()));
    assert_eq!(PASSIVE_ANIMALS.len(), 4);
    let cow = passive_animal_spec("base:meadow_cow").unwrap();
    assert!(accepts_base_breed_item(cow, "produce_wheat"));
    let sheep = passive_animal_spec("base:meadow_sheep").unwrap();
    assert!(accepts_breed_item(sheep, "base:wheat_bundle"));
    assert!(!accepts_breed_item(sheep, "base:grain_seed"));
    assert!(accepts_base_breed_item(sheep, "produce_wheat"));
    assert!(accepts_base_breed_item(
        passive_animal_spec("base:ridge_boar").unwrap(),
        "berry"
    ));
    assert!(PASSIVE_ANIMALS
        .iter()
        .all(|a| a.breed_cooldown_ms > 0 && !a.drops.is_empty()));
    for name in all_kind_names() {
        let adult = base_actor_spec(name).expect("spec registered");
        let baby = baby_spec(adult);
        assert!(baby.half_width_mm <= adult.half_width_mm);
        assert!(baby.height_mm <= adult.height_mm);
        assert!(baby.half_width_mm >= 150 && baby.height_mm >= 300);
    }
}

#[test]
fn spawn_light_zero_and_peaceful_gate() {
    assert!(can_spawn_night_mob(0, 0, false));
    assert!(!can_spawn_night_mob(1, 0, false));
    assert!(!can_spawn_night_mob(0, 1, false));
    assert!(!can_spawn_night_mob(7, 7, false));
    assert!(!can_spawn_night_mob(0, 0, true));
    let spec = night_mob_spec("base:spark_burst").unwrap();
    assert!(can_spawn_mob_spec(spec, 0, 0, false));
    assert!(!can_spawn_mob_spec(spec, 1, 0, false));
    assert!(!can_spawn_mob_spec(spec, 0, 1, false));
    assert!(!can_spawn_mob_spec(spec, 0, 0, true));
}

#[test]
fn drops_deterministic_and_coord_64() {
    let table = [
        super::super::base_ecology::DropRule {
            item: "base:guaranteed",
            min_count: 2,
            max_count: 4,
            chance_bps: CHANCE_BPS_FULL,
        },
        super::super::base_ecology::DropRule {
            item: "base:never",
            min_count: 1,
            max_count: 5,
            chance_bps: 0,
        },
    ];
    let far: [Coord; 3] = [1_000_000_000_000, 64, -9_000_000_000_000];
    let got = roll_drops_deterministic(42, far, &table);
    assert_eq!(got, roll_drops_deterministic(42, far, &table));
    assert!((2..=4).contains(
        &got.iter()
            .find(|r| r.item == "base:guaranteed")
            .unwrap()
            .count
    ));
    assert!(got.iter().all(|r| r.item != "base:never"));
}

#[test]
fn breed_pair_cooldown_and_maturity() {
    let fowl = passive_animal_spec("base:farm_fowl").unwrap();
    let mut p = BreedPairState::from_spec(fowl);
    assert!(!p.try_breed(1_000));
    assert!(p.feed_parent_a(1_000));
    assert!(!p.try_breed(1_100));
    assert!(p.feed_parent_b(1_200));
    assert!(p.try_breed(1_500));
    assert!(p.is_on_cooldown(1_500 + fowl.breed_cooldown_ms - 1));
    assert!(!p.feed_parent_a(2_000));
    assert!(!p.is_offspring_mature(1_500 + fowl.growth_ms - 1));
    assert!(p.is_offspring_mature(1_500 + fowl.growth_ms));
    assert!(p.consume_mature_offspring(1_500 + fowl.growth_ms));
    assert!(!p.consume_mature_offspring(1_500 + fowl.growth_ms + 1));
    let ready = 1_500 + fowl.breed_cooldown_ms;
    assert!(p.feed_parent_a(ready) && p.feed_parent_b(ready) && p.try_breed(ready));
}

#[test]
fn spawn_and_despawn_spheres_use_64_bit_coords() {
    let origin: [Coord; 3] = [1_000_000_000_000, 64_000, -2_000_000_000_000];
    let too_close = [origin[0] + SPAWN_MIN_DIST_MM - 1, origin[1], origin[2]];
    let ok_inner = [origin[0] + SPAWN_MIN_DIST_MM, origin[1], origin[2]];
    let ok_soft = [origin[0] + DESPAWN_SOFT_DIST_MM + 1, origin[1], origin[2]];
    let too_far = [origin[0] + DESPAWN_HARD_DIST_MM + 1, origin[1], origin[2]];
    assert!(!spawn_distance_ok(too_close, &[origin]));
    assert!(spawn_distance_ok(ok_inner, &[origin]));
    assert!(!spawn_distance_ok(too_far, &[origin]));

    assert_eq!(
        despawn_decision(ok_inner, &[origin], false),
        DespawnDecision::Keep
    );
    assert_eq!(
        despawn_decision(ok_soft, &[origin], false),
        DespawnDecision::SoftRoll
    );
    assert_eq!(
        despawn_decision(too_far, &[origin], false),
        DespawnDecision::HardDespawn
    );
    assert_eq!(
        despawn_decision(too_far, &[origin], true),
        DespawnDecision::Keep
    );
    assert!(!should_soft_despawn(7, 1, 50_000, SOFT_DESPAWN_IDLE_MS - 1));
    let fired = (0..100).any(|i| should_soft_despawn(7, 1, i * 5_000, SOFT_DESPAWN_IDLE_MS));
    assert!(fired, "软退场哈希在 30 秒空闲后应最终触发");
}

#[test]
fn stasis_bloom_name_tag_leash_and_persistence_round_trip() {
    let chunk = ChunkPos::new(0, 0, 0);
    let mut store = MemoryStore::default();
    let mut w = Wildlife::open(
        &mut store,
        42,
        0,
        &BTreeSet::from([chunk]),
        Default::default(),
    )
    .unwrap();
    // 空白世界不写出额外生态存档域。
    w.save(&mut store).unwrap();
    assert!(store.read_state(DOMAIN).unwrap().is_none());

    let parent_a = w
        .spawn_with(
            "base:meadow_sheep",
            [2_000, 1_000, 2_000],
            Residency::Persistent,
        )
        .unwrap();
    let parent_b = w
        .spawn_with(
            "base:meadow_sheep",
            [4_000, 1_000, 2_000],
            Residency::Persistent,
        )
        .unwrap();
    w.ecology_mut().adopt(parent_a, "base:meadow_sheep", 1_000);
    w.ecology_mut().adopt(parent_b, "base:meadow_sheep", 1_000);
    let mates = w.active_actors_all();
    assert_eq!(
        w.ecology_mut()
            .try_feed_and_breed(parent_a, [2_000, 1_000, 2_000], &mates, 1_000),
        BreedResult::Fed
    );
    assert_eq!(
        w.ecology_mut()
            .try_feed_and_breed(parent_b, [4_000, 1_000, 2_000], &mates, 2_000),
        BreedResult::Bred { partner: parent_a }
    );
    let baby = w
        .spawn_with(
            "base:meadow_sheep",
            [3_000, 1_000, 2_000],
            Residency::Persistent,
        )
        .unwrap();
    w.ecology_mut().adopt(baby, "base:meadow_sheep", 2_000);
    w.ecology_mut().mark_baby(baby, 2_000);
    assert!(w.ecology().is_baby(baby, 2_000));
    assert!(w.ecology_mut().freeze_growth(baby, 3_000));
    assert!(!w.ecology_mut().freeze_growth(baby, 4_000));
    assert!(w.ecology_mut().set_name_tag(baby, "  小绵羊  "));
    assert!(w
        .ecology_mut()
        .set_leash(baby, Some(LeashTarget::Holder(7))));
    assert_eq!(w.ecology_mut().tie_leashed_to_fence(7, [5, 1, 5]), 1);
    assert!(w.ecology().is_protected(baby));

    let far_time = 2_000 + passive_animal_spec("base:meadow_sheep").unwrap().growth_ms * 10;
    assert!(w.ecology_mut().advance_growth(far_time).is_empty());
    assert!(w.ecology().is_baby(baby, far_time));

    w.save(&mut store).unwrap();
    assert!(store.read_state(DOMAIN).unwrap().is_some());
    let reopened = Wildlife::open(
        &mut store,
        42,
        far_time,
        &BTreeSet::from([chunk]),
        Default::default(),
    )
    .unwrap();
    let rec = reopened.ecology().records.get(&baby).unwrap();
    assert!(rec.growth_frozen);
    assert_eq!(rec.name_tag.as_deref(), Some("小绵羊"));
    assert_eq!(rec.leash, Some(LeashTarget::Fence([5, 1, 5])));
    assert!(reopened.ecology().is_baby(baby, far_time));
}
