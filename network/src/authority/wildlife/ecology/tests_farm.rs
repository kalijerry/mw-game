//! 纯底座牧业与生态扩展测试：牛挤奶、羊剪毛/16色毛/吃草再生、鸡定时下蛋、栅栏拴绳、雪球/鸡蛋投掷孵化与元数据同步。

use super::rules::{
    cloth_item_for_wool, egg_lay_interval_ms, spawn_wool_color, EGG_LAY_MIN_MS, EGG_LAY_SPAN_MS,
    SHEEP_REGROW_MS,
};
use super::throw::egg_should_hatch;
use super::wire::{decode_ecology, encode_ecology, EcoActorMeta, EcoLeash};
use super::LeashTarget;
use crate::authority::wildlife::Wildlife;
use mw_coord::Coord;
use mw_runtime::{MemoryStore, Residency};
use mw_world::ChunkPos;
use std::collections::BTreeSet;

fn open_wildlife(seed: i64, chunk: ChunkPos) -> Wildlife {
    let mut store = MemoryStore::default();
    Wildlife::open(
        &mut store,
        seed,
        0,
        &BTreeSet::from([chunk]),
        Default::default(),
    )
    .unwrap()
}

#[test]
fn wool_color_mapping_spawn_distribution_and_inheritance() {
    assert_eq!(cloth_item_for_wool(0), "cloth_white");
    assert_eq!(cloth_item_for_wool(15), "cloth_pink");
    assert_eq!(cloth_item_for_wool(99), "cloth_white");
    for id in 0..64u64 {
        assert!(spawn_wool_color(42, id) < 16);
    }
    let chunk = ChunkPos::new(0, 0, 0);
    let mut w = open_wildlife(42, chunk);
    let a = w
        .spawn_with(
            "base:meadow_sheep",
            [1_000, 1_000, 1_000],
            Residency::Persistent,
        )
        .unwrap();
    let b = w
        .spawn_with(
            "base:meadow_sheep",
            [2_000, 1_000, 1_000],
            Residency::Persistent,
        )
        .unwrap();
    let eco = w.ecology_mut();
    eco.adopt(a, "base:meadow_sheep", 0);
    eco.adopt(b, "base:meadow_sheep", 0);
    assert!(eco.set_wool_color(a, 5)); // red
    assert!(eco.set_wool_color(b, 12)); // blue
    let child = eco.inherit_wool_color(77, 100, a, b);
    assert!(child == 5 || child == 12);
    assert_eq!(eco.inherit_wool_color(77, 100, a, b), child);
}

#[test]
fn fowl_egg_interval_is_bounded_and_deterministic() {
    for seq in 0..64u64 {
        let dt = egg_lay_interval_ms(99, 7, seq);
        assert!((EGG_LAY_MIN_MS..EGG_LAY_MIN_MS + EGG_LAY_SPAN_MS).contains(&dt));
        assert_eq!(dt, egg_lay_interval_ms(99, 7, seq));
    }
}

#[test]
fn fence_tie_retie_untie_and_persistence_round_trip() {
    let chunk = ChunkPos::new(0, 0, 0);
    let mut store = MemoryStore::default();
    let mut w = Wildlife::open(
        &mut store,
        11,
        0,
        &BTreeSet::from([chunk]),
        Default::default(),
    )
    .unwrap();
    let sheep = w
        .spawn_with(
            "base:meadow_sheep",
            [2_000, 1_000, 2_000],
            Residency::Persistent,
        )
        .unwrap();
    let fence: [Coord; 3] = [1_000_000_000_005, 64, -9_000_000_000_005];
    let eco = w.ecology_mut();
    eco.adopt(sheep, "base:meadow_sheep", 1_000);
    eco.set_wool_color(sheep, 14);
    assert!(eco.set_leash(sheep, Some(LeashTarget::Holder(3))));
    assert_eq!(eco.tie_leashed_to_fence(3, fence), 1);
    assert_eq!(
        eco.records.get(&sheep).and_then(|r| r.leash),
        Some(LeashTarget::Fence(fence))
    );
    // 剪毛状态与毛色一并落盘。
    if let Some(rec) = eco.records.get_mut(&sheep) {
        rec.sheared = true;
        rec.regrow_at_ms = Some(1_000 + SHEEP_REGROW_MS);
    }
    w.save(&mut store).unwrap();

    let mut reopened = Wildlife::open(
        &mut store,
        11,
        1_000,
        &BTreeSet::from([chunk]),
        Default::default(),
    )
    .unwrap();
    let rec = reopened.ecology().records.get(&sheep).unwrap();
    assert!(rec.sheared);
    assert_eq!(rec.wool_color, 14);
    assert_eq!(rec.leash, Some(LeashTarget::Fence(fence)));
    assert_eq!(
        reopened
            .ecology_mut()
            .untie_fence(fence, Some(LeashTarget::Holder(9))),
        vec![sheep]
    );
    assert_eq!(
        reopened.ecology().records.get(&sheep).and_then(|r| r.leash),
        Some(LeashTarget::Holder(9))
    );
    assert!(reopened.ecology_mut().untie_fence(fence, None).is_empty());
}

#[test]
fn egg_hatch_is_deterministic_with_64_bit_coords() {
    let far: [Coord; 3] = [1_000_000_000_000, 70, -2_000_000_000_000];
    let first = egg_should_hatch(42, 7, 0, far);
    assert_eq!(first, egg_should_hatch(42, 7, 0, far));
    let hatched = (0..128u64)
        .filter(|&seq| egg_should_hatch(42, 7, seq, far))
        .count();
    assert!(
        hatched > 0 && hatched < 128,
        "孵化率应位于合理区间：{hatched}"
    );
}

#[test]
fn ecology_wire_frame_round_trips_64_bit_coords_and_rejects_bad_bytes() {
    let fence: [Coord; 3] = [9_000_000_000_001, 128, -8_000_000_000_002];
    let items = vec![
        EcoActorMeta {
            id: 10,
            is_baby: true,
            growth_frozen: true,
            sheared: false,
            wool_color: 15,
            name_tag: Some("小粉羊".to_owned()),
            leash: Some(EcoLeash::Fence(fence)),
        },
        EcoActorMeta {
            id: 20,
            is_baby: false,
            growth_frozen: false,
            sheared: true,
            wool_color: 3,
            name_tag: None,
            leash: Some(EcoLeash::Holder(4)),
        },
    ];
    let raw = encode_ecology(&items).unwrap();
    let decoded = decode_ecology(&raw).unwrap();
    assert_eq!(decoded, items);
    assert!(decode_ecology(&raw[..3]).is_err());
    assert!(decode_ecology(&raw[..raw.len() - 1]).is_err());
    let mut bad_color = raw.clone();
    bad_color[13] = 25;
    assert!(decode_ecology(&bad_color).is_err());
}

#[test]
fn all_base_ecology_drop_keys_exist_in_mw_sandbox() {
    use super::super::base_ecology::{NIGHT_MOBS, PASSIVE_ANIMALS};
    let (items, _) = mw_sandbox::builtin().unwrap();
    for mob in NIGHT_MOBS {
        for drop in mob.drops {
            let bare = drop.item.strip_prefix("base:").unwrap_or(drop.item);
            assert!(
                items.id(bare).is_some(),
                "敌怪 {} 掉落键 {} 未在 mw-sandbox 登记",
                mob.kind,
                drop.item
            );
        }
    }
    for animal in PASSIVE_ANIMALS {
        for drop in animal.drops {
            let bare = drop.item.strip_prefix("base:").unwrap_or(drop.item);
            assert!(
                items.id(bare).is_some(),
                "动物 {} 掉落键 {} 未在 mw-sandbox 登记",
                animal.kind,
                drop.item
            );
        }
    }
}
