//! `mw-player-store` 跨模块接线集成测试（纯内存、无文件系统与网络 I/O）。
//!
//! 覆盖背包/绑定箱线上编码、跨物品表重排确定性、扩容部件边界、
//! 护甲与合成格组合尾段、坏输入拒收，以及公开常量与错误展示接线。

use mw_coord::Coord;
use mw_items::armor::ARMOR_SLOTS;
use mw_items::expand::STRAP_SLOTS;
use mw_items::player::{GRID_SLOTS, HOTBAR};
use mw_items::player_trinkets::TRINKET_SLOTS;
use mw_items::{
    BoundChest, DataId, Inventory, ItemId, ItemRegistry, ItemStack, PlayerInv, PortableBoxPayload,
    BOUND_CHEST_SLOTS, PORTABLE_BOX_SLOTS,
};
use mw_player_store::{
    decode_bound_chest, decode_inv, encode_bound_chest, encode_inv, Mode, PlayerError, Respawn,
    BACKEND_DOMAIN, INDEX_DOMAIN, MAIN_DIMENSION, MAX_BOUND_BYTES, MAX_INV_BYTES, MAX_REMEMBERED,
};
use mw_save::{SaveError, Writer};
use mw_session::PlayerId;

fn registry(reverse: bool) -> ItemRegistry {
    let mut defs = [
        r#"{"key":"stone","name":"石","category":"material","max_stack":16}"#,
        r#"{"key":"dirt","name":"土","category":"block","max_stack":64}"#,
        r#"{"key":"helm","name":"铁盔","category":"tool","max_stack":1,"armor":{"slot":"head","defense":2,"toughness":1,"knockback_resistance_permille":50,"max_durability":40}}"#,
        r#"{"key":"chest","name":"铁甲","category":"tool","max_stack":1,"armor":{"slot":"chest","defense":5,"toughness":1,"knockback_resistance_permille":0,"max_durability":60}}"#,
        r#"{"key":"strap","name":"背带","category":"other","max_stack":1,"expand":{"kind":"strap","slots":3}}"#,
        r#"{"key":"core","name":"增容核","category":"other","max_stack":1,"expand":{"kind":"core","factor":2}}"#,
        r#"{"key":"bag","name":"收纳包","category":"other","max_stack":1,"expand":{"kind":"pack","slots":2}}"#,
        r#"{"key":"portable_box","name":"便携折叠箱","category":"block","max_stack":1}"#,
    ];
    if reverse {
        defs.reverse();
    }
    ItemRegistry::from_json(&format!(r#"{{"items":[{}]}}"#, defs.join(","))).unwrap()
}

fn stack(reg: &ItemRegistry, key: &str, count: u32) -> ItemStack {
    ItemStack::new(reg.id(key).unwrap(), count)
}

#[test]
fn inv_wire_grid_and_armor_tails_round_trip_across_reordered_registries() {
    let (a, b) = (registry(false), registry(true));
    let mut inv = PlayerInv::new();
    let helm = a.damage_armor(stack(&a, "helm", 1), 11).unwrap();
    let helm = a.with_entry(helm, "mark", Some(vec![7, 0, 255]));
    inv.armor.set(0, Some(helm));
    let armor_only = encode_inv(&a, &inv).unwrap();
    let back = decode_inv(&b, &armor_only).unwrap();
    assert_eq!(back.armor.len(), ARMOR_SLOTS);
    assert!(back.grid.slots().iter().all(Option::is_none));
    assert_eq!(
        b.armor_durability(back.armor.get(0).unwrap()),
        Some((29, 40))
    );
    assert_eq!(
        b.entry(back.armor.get(0).unwrap(), "mark"),
        Some(vec![7, 0, 255])
    );
    assert_eq!(encode_inv(&b, &back).unwrap(), armor_only);

    inv.inv.set(0, Some(stack(&a, "stone", 16)));
    inv.off.set(0, Some(stack(&a, "dirt", 5)));
    assert_eq!(inv.trinkets.len(), TRINKET_SLOTS);
    inv.trinkets.set(0, Some(stack(&a, "stone", 1)));
    inv.selected = HOTBAR - 1;
    inv.locked = vec![0, 5];
    inv.cursor.0 = Some(stack(&a, "dirt", 9));
    inv.grid.set(GRID_SLOTS - 1, Some(stack(&a, "stone", 4)));
    inv.armor.set(1, Some(stack(&a, "chest", 1)));

    let full = encode_inv(&a, &inv).unwrap();
    let d = decode_inv(&b, &full).unwrap();
    assert_eq!((d.selected, d.locked.as_slice()), (HOTBAR - 1, &[0, 5][..]));
    assert_eq!(d.inv.get(0), Some(stack(&b, "stone", 16)));
    assert_eq!(d.off.get(0), Some(stack(&b, "dirt", 5)));
    assert_eq!(d.trinkets.get(0), Some(stack(&b, "stone", 1)));
    assert_eq!(d.cursor.held(), Some(stack(&b, "dirt", 9)));
    assert_eq!(d.grid.get(GRID_SLOTS - 1), Some(stack(&b, "stone", 4)));
    assert_eq!(d.armor.get(1), Some(stack(&b, "chest", 1)));
    assert_eq!(encode_inv(&b, &d).unwrap(), full);
}

#[test]
fn inv_wire_rejects_bad_tail_tags_slot_counts_and_invalid_states() {
    let reg = registry(false);
    let plain = encode_inv(&reg, &PlayerInv::new()).unwrap();
    let len_tail = |tag: Option<u8>, len: u32| {
        let mut w = Writer::new();
        if let Some(t) = tag {
            w.u8(t);
        }
        w.u32(len);
        w.finish()
    };
    for tail in [
        vec![0x00],
        vec![0x55],
        vec![0xFF],
        vec![GRID_SLOTS as u8, 0, 0],
        len_tail(None, GRID_SLOTS as u32 + 1),
        vec![0xA0],
        len_tail(Some(0xA0), ARMOR_SLOTS as u32 - 1),
        len_tail(Some(0xA0), ARMOR_SLOTS as u32 + 1),
    ] {
        let mut buf = plain.clone();
        buf.extend_from_slice(&tail);
        assert!(decode_inv(&reg, &buf).is_err(), "tail={tail:?}");
    }

    let mut with_armor = PlayerInv::new();
    with_armor.armor.set(0, Some(stack(&reg, "helm", 1)));
    let bytes = encode_inv(&reg, &with_armor).unwrap();
    assert!(decode_inv(&reg, &bytes[..bytes.len() - 1]).is_err());
    let mut trailing = bytes;
    trailing.push(0);
    assert!(decode_inv(&reg, &trailing).is_err());
    assert!(decode_inv(&reg, &[]).is_err());
    assert!(decode_inv(&reg, &vec![0u8; MAX_INV_BYTES + 1]).is_err());

    let cases: [fn(&ItemRegistry, &mut PlayerInv); 6] = [
        |_, p| p.selected = HOTBAR,
        |_, p| p.locked = vec![2, 2],
        |_, p| p.locked = vec![p.inv.len()],
        |r, p| p.cursor.0 = Some(stack(r, "stone", 0)),
        |_, p| p.cursor.0 = Some(ItemStack::new(ItemId(u32::MAX), 1)),
        |r, p| {
            p.cursor.0 = Some(ItemStack {
                item: r.id("stone").unwrap(),
                count: 1,
                data: Some(DataId(u32::MAX)),
            })
        },
    ];
    for mutate in cases {
        let mut bad = PlayerInv::new();
        mutate(&reg, &mut bad);
        assert!(encode_inv(&reg, &bad).is_err());
    }
}

#[test]
fn inv_wire_metadata_order_is_canonical_and_unsorted_wire_is_rejected() {
    let reg = registry(false);
    let base = stack(&reg, "stone", 3);
    let s1 = reg.with_entry(
        reg.with_entry(base, "z", Some(vec![1, 2])),
        "a",
        Some(vec![3]),
    );
    let s2 = reg.with_entry(
        reg.with_entry(base, "a", Some(vec![3])),
        "z",
        Some(vec![1, 2]),
    );
    let (mut i1, mut i2) = (PlayerInv::new(), PlayerInv::new());
    i1.inv.set(0, Some(s1));
    i2.inv.set(0, Some(s2));
    assert_eq!(
        encode_inv(&reg, &i1).unwrap(),
        encode_inv(&reg, &i2).unwrap()
    );

    let mut w = Writer::new();
    w.u32(0).u32(0);
    for len in [i1.inv.len(), i1.upgrades.len(), 1, 0, 1, TRINKET_SLOTS] {
        w.u32(len as u32);
        for i in 0..len {
            if len == i1.inv.len() && i == 0 {
                w.str("stone")
                    .u32(1)
                    .u32(2)
                    .str("z")
                    .bytes(&[1])
                    .str("a")
                    .bytes(&[2]);
            } else {
                w.str("");
            }
        }
    }
    w.str("");
    assert!(decode_inv(&reg, &w.finish()).is_err());
}

#[test]
fn inv_wire_expansion_slots_and_core_factor_boundaries() {
    let reg = registry(false);
    let mut inv = PlayerInv::new();
    inv.upgrades.set(0, Some(stack(&reg, "strap", 1)));
    inv.upgrades.set(STRAP_SLOTS, Some(stack(&reg, "core", 1)));
    inv.back.set(0, Some(stack(&reg, "bag", 1)));
    inv.inv = Inventory::new(39);
    inv.pack = Inventory::new(2);
    inv.inv.set(38, Some(stack(&reg, "stone", 32)));
    inv.pack.set(1, Some(stack(&reg, "dirt", 128)));

    let bytes = encode_inv(&reg, &inv).unwrap();
    assert_eq!(reg.stack_factor(), 1);
    let d = decode_inv(&reg, &bytes).unwrap();
    assert_eq!((d.inv.len(), d.pack.len()), (39, 2));
    assert_eq!(d.inv.get(38), Some(stack(&reg, "stone", 32)));
    assert_eq!(d.pack.get(1), Some(stack(&reg, "dirt", 128)));

    let mut bad = inv.clone();
    bad.upgrades.set(0, Some(stack(&reg, "core", 1)));
    assert!(encode_inv(&reg, &bad).is_err());
    let mut bad = inv.clone();
    bad.back.set(0, Some(stack(&reg, "stone", 1)));
    assert!(encode_inv(&reg, &bad).is_err());
    inv.back.set(0, Some(stack(&reg, "bag", 2)));
    assert!(encode_inv(&reg, &inv).is_err());
}

#[test]
fn bound_chest_wire_round_trips_deterministically_and_enforces_limits() {
    let (a, b) = (registry(false), registry(true));
    let empty = BoundChest::new();
    let empty_bytes = encode_bound_chest(&a, &empty).unwrap();
    assert_eq!(empty_bytes.len(), 4 + BOUND_CHEST_SLOTS * 4);
    assert_eq!(decode_bound_chest(&b, &empty_bytes).unwrap(), empty);

    let mut chest = BoundChest::new();
    let mut inner = vec![None; PORTABLE_BOX_SLOTS];
    inner[0] = Some(stack(&a, "dirt", 12));
    let payload = PortableBoxPayload::from_slots(&a, &inner).unwrap().unwrap();
    let box_stack = a
        .with_portable_box_contents(stack(&a, "portable_box", 1), Some(&payload))
        .unwrap();
    let marked = a.with_entry(stack(&a, "stone", 16), "tag", Some(vec![42]));
    chest.inventory_mut().set(0, Some(marked));
    chest.inventory_mut().set(13, Some(stack(&a, "helm", 1)));
    chest
        .inventory_mut()
        .set(BOUND_CHEST_SLOTS - 1, Some(box_stack));

    let enc = encode_bound_chest(&a, &chest).unwrap();
    let dec = decode_bound_chest(&b, &enc).unwrap();
    assert_eq!(encode_bound_chest(&b, &dec).unwrap(), enc);
    assert_eq!(dec.slots()[0].map(|s| s.count), Some(16));
    assert_eq!(dec.slots()[13].map(|s| s.item), b.id("helm"));

    assert!(decode_bound_chest(&a, &[]).is_err());
    assert!(decode_bound_chest(&a, &enc[..enc.len() - 1]).is_err());
    let mut trailing = enc.clone();
    trailing.push(1);
    assert!(decode_bound_chest(&a, &trailing).is_err());
    assert!(decode_bound_chest(&a, &vec![0u8; MAX_BOUND_BYTES + 1]).is_err());
    assert!(decode_bound_chest(&ItemRegistry::default(), &enc).is_err());
    for bad_slots in [
        BOUND_CHEST_SLOTS - 1,
        BOUND_CHEST_SLOTS + 1,
        u32::MAX as usize,
    ] {
        let mut w = Writer::new();
        w.u32(bad_slots as u32);
        assert!(decode_bound_chest(&a, &w.finish()).is_err());
    }
    a.set_stack_factor(4);
    let mut over = BoundChest::new();
    over.inventory_mut().set(0, Some(stack(&a, "stone", 17)));
    assert!(encode_bound_chest(&a, &over).is_err());
}

#[test]
fn public_constants_error_display_and_coord_boundaries() {
    assert_eq!(
        (MAIN_DIMENSION, MAX_REMEMBERED, INDEX_DOMAIN, BACKEND_DOMAIN),
        ("base:overworld", 64, "authority-players", "player-backend")
    );
    assert_eq!((MAX_INV_BYTES, MAX_BOUND_BYTES), (1024 * 1024, 1024 * 1024));

    let save_err: PlayerError = SaveError::Corrupt("校验失败".into()).into();
    let invalid = PlayerError::Invalid("bad".into()).to_string();
    let conflict = PlayerError::Conflict(PlayerId(42)).to_string();
    assert!(!save_err.to_string().is_empty());
    assert!(invalid.contains("bad") && conflict.contains("42"));
    assert!(!PlayerError::WrongBatch.to_string().is_empty());

    let bed: [Coord; 3] = [Coord::MIN, 0, Coord::MAX];
    let respawn = Respawn {
        position: [0.0, 64.0, 0.0],
        bed: Some(bed),
    };
    assert_eq!(respawn.bed, Some([Coord::MIN, 0, Coord::MAX]));
    assert_ne!(Mode::Adventure, Mode::Spectator);
    assert_ne!(Mode::Survival, Mode::Creative);
}
