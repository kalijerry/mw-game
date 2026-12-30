//! 分片版本 8 单背包编码往返、错误拒绝与旧版 v7 双背包迁移测试。

use crate::codec::{decode, encode, CURRENT_VERSION};
use crate::{armor_wire, grid_wire, inventory, Mode, PlayerState};
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_save::Writer;
use mw_session::PlayerId;

fn items() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[
            {"key":"stone","name":"石","category":"material","max_stack":16},
            {"key":"dirt","name":"土","category":"block","max_stack":64},
            {"key":"iron_helmet","name":"铁头盔","category":"tool","max_stack":1,
             "armor":{"slot":"head","defense":2,"toughness":1,"knockback_resistance_permille":50,"max_durability":20}},
            {"key":"iron_pick","name":"铁镐","category":"tool","max_stack":1,
             "tool":{"kind":"pickaxe","tier":2,"speed_pct":400,"max_durability":250}}
        ]}"#,
    )
    .unwrap()
}

fn state() -> PlayerState {
    PlayerState {
        player: PlayerId(7),
        revision: 2,
        position: [1.0, 2.0, 3.0],
        yaw: 0.0,
        pitch: 0.0,
        respawn: None,
        mode: Mode::Survival,
        inv: PlayerInv::new(),
        health: 20,
        air_ms: 0,
        diet: Vec::new(),
        dimension: crate::MAIN_DIMENSION.to_owned(),
        at: Vec::new(),
        progress: mw_items::PlayerProgress::default(),
        bound_chest: mw_items::BoundChest::default(),
        stats: Vec::new(),
        advancements: Vec::new(),
        journal_rev: None,
    }
}

#[test]
fn v8_single_inventory_round_trips_all_sections() {
    let reg = items();
    let mut s = state();
    let stone = reg.id("stone").unwrap();
    let helm = reg
        .damage_armor(ItemStack::new(reg.id("iron_helmet").unwrap(), 1), 6)
        .unwrap();
    let ench = mw_items::enchant::EnchantData {
        imprints_used: 1,
        entries: vec![
            mw_items::enchant::EnchantEntry::new("quick_hand", 3),
            mw_items::enchant::EnchantEntry::new("unbreaking", 2),
        ],
        ..mw_items::enchant::EnchantData::default()
    };
    let pick = reg
        .with_enchant(ItemStack::new(reg.id("iron_pick").unwrap(), 1), Some(&ench))
        .unwrap();
    s.inv.inv.set(0, Some(pick));
    s.inv.grid.set(8, Some(ItemStack::new(stone, 16)));
    s.inv.armor.set(0, Some(helm));
    s.progress = mw_items::PlayerProgress {
        xp: 42,
        total_xp_earned: 130,
        ench_nonce: 7,
    };
    s.stats = b"MWST\x01\x00\x00\x00{}".to_vec();
    s.advancements = b"MWAV\x01\x00\x00\x00{}".to_vec();
    s.journal_rev = Some(1);

    let bytes = encode(&reg, 1, &s).unwrap();
    assert_eq!(&bytes[..8], &[4, 0, 0, 0, b'M', b'W', b'P', b'L']);
    assert_eq!(
        u32::from_le_bytes(bytes[8..12].try_into().unwrap()),
        CURRENT_VERSION
    );
    let back = decode(&reg, 1, &bytes).unwrap();
    assert_eq!(back, s);
    assert_eq!(
        reg.enchant_data(back.inv.inv.get(0).unwrap()).unwrap(),
        Some(ench)
    );
    // 截断与多余字节均被拒绝。
    assert!(decode(&reg, 1, &bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(decode(&reg, 1, &extra).is_err());
    // 超过堆叠上限被拒绝。
    s.inv.grid.set(8, Some(ItemStack::new(stone, 17)));
    assert!(encode(&reg, 1, &s).is_err());
}

#[test]
fn v8_bounds_journal_rev_and_ledger_sizes() {
    let reg = items();
    let mut s = state();
    s.journal_rev = Some(99);
    s.revision = 2;
    let raw_bad = encode(&reg, 1, &s).unwrap();
    assert!(decode(&reg, 1, &raw_bad).is_err());
    s.journal_rev = None;

    s.stats = vec![0u8; 512 * 1024 + 1];
    assert!(encode(&reg, 1, &s).is_err());
    s.stats.clear();
    s.advancements = vec![0u8; 256 * 1024 + 1];
    assert!(encode(&reg, 1, &s).is_err());
}

#[test]
fn legacy_v7_dual_bag_migrates_with_survival_authoritative() {
    let reg = items();
    let stone = reg.id("stone").unwrap();
    let dirt = reg.id("dirt").unwrap();
    let mut survival = PlayerInv::new();
    survival.inv.set(0, Some(ItemStack::new(stone, 3)));
    survival.selected = 2;
    let mut creative = PlayerInv::new();
    creative.inv.set(0, Some(ItemStack::new(dirt, 12)));
    creative.selected = 7;
    creative.grid.set(0, Some(ItemStack::new(stone, 5)));
    creative
        .armor
        .set(0, Some(ItemStack::new(reg.id("iron_helmet").unwrap(), 1)));

    let mut w = Writer::new();
    w.str("MWPL").u32(7).u64(1).u64(7).u64(2);
    for v in [1.0f64, 2.0, 3.0] {
        w.u64(v.to_bits());
    }
    w.u32(0f32.to_bits())
        .u32(0f32.to_bits())
        .u8(0)
        .u32(20)
        .u32(0)
        .bytes(&[])
        .u8(1); // Creative
    let mut rem = crate::codec::MAX_BYTES;
    inventory::write(&mut w, &reg, &survival, &mut rem).unwrap();
    inventory::write(&mut w, &reg, &creative, &mut rem).unwrap();
    w.str(crate::MAIN_DIMENSION).u32(0);
    grid_wire::write(&mut w, &reg, &survival, &mut rem).unwrap();
    grid_wire::write(&mut w, &reg, &creative, &mut rem).unwrap();
    armor_wire::write(&mut w, &reg, &survival, &mut rem).unwrap();
    armor_wire::write(&mut w, &reg, &creative, &mut rem).unwrap();
    w.u64(0).u64(0).u64(0).u64(2).bytes(&[]).bytes(&[]);

    let back = decode(&reg, 1, &w.finish()).unwrap();
    assert_eq!(back.mode, Mode::Creative);
    assert_eq!(back.inv.selected, 2, "以生存的选中格为准");
    assert_eq!(back.inv.inv.get(0), Some(ItemStack::new(stone, 8)));
    assert_eq!(back.inv.inv.count(dirt), 12);
    assert_eq!(back.inv.inv.count(reg.id("iron_helmet").unwrap()), 1);
}

#[test]
fn bound_chest_shard_and_wire_round_trip() {
    let reg = ItemRegistry::from_json(
        r#"{"items":[
            {"key":"stone","name":"石头","category":"block","max_stack":64},
            {"key":"portable_box","name":"便携折叠储物箱","category":"block","max_stack":1}
        ]}"#,
    )
    .unwrap();
    let mut s = state();
    let empty = encode(&reg, 1, &s).unwrap();
    assert!(decode(&reg, 1, &empty).unwrap().bound_chest.is_empty());

    let stone = ItemStack::new(reg.id("stone").unwrap(), 32);
    let mut inner = vec![None; mw_items::PORTABLE_BOX_SLOTS];
    inner[0] = Some(ItemStack::new(reg.id("stone").unwrap(), 7));
    let payload = mw_items::PortableBoxPayload::from_slots(&reg, &inner)
        .unwrap()
        .unwrap();
    let packed = reg
        .with_portable_box_contents(
            ItemStack::new(reg.id("portable_box").unwrap(), 1),
            Some(&payload),
        )
        .unwrap();
    s.bound_chest.inventory_mut().set(0, Some(stone));
    s.bound_chest.inventory_mut().set(26, Some(packed));

    let full = encode(&reg, 1, &s).unwrap();
    let back = decode(&reg, 1, &full).unwrap();
    assert_eq!(back, s);
    let wire = crate::encode_bound_chest(&reg, &s.bound_chest).unwrap();
    assert_eq!(
        crate::decode_bound_chest(&reg, &wire).unwrap(),
        s.bound_chest
    );
    assert!(crate::decode_bound_chest(&reg, &wire[..wire.len() - 1]).is_err());
    // 超出基础堆叠上限时拒绝写入个人绑定箱分片。
    reg.set_stack_factor(2);
    s.bound_chest
        .inventory_mut()
        .set(1, Some(ItemStack::new(reg.id("stone").unwrap(), 65)));
    assert!(encode(&reg, 1, &s).is_err());
}
