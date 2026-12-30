//! `salvage_sort_codec` 确定性编解码与边界校验集成测试。

use mw_enchant::{
    decode_filter_policy, decode_salvage_table, encode_filter_policy, encode_salvage_table,
    plan_batch_salvage, EnchantData, FilterRule, LootCategory, LootFilterPolicy, Rarity,
    SalvageRecycleRule, SalvageRecycleTable, SortAction, LOOT_FILTER_MAGIC, MAX_FILTER_RULES,
    MAX_SALVAGE_MATERIAL_PERMILLE, SALVAGE_MATERIAL_RATE_PERMILLE, SALVAGE_TABLE_MAGIC,
};

#[test]
fn balanced_default_policy_roundtrip() {
    let policy = LootFilterPolicy::balanced_default();
    let encoded = encode_filter_policy(&policy).expect("encode balanced default");
    assert_eq!(&encoded[0..4], &LOOT_FILTER_MAGIC);
    let decoded = decode_filter_policy(&encoded).expect("decode balanced default");
    assert_eq!(decoded, policy);
    assert_eq!(encode_filter_policy(&decoded).unwrap(), encoded);
}

#[test]
fn filter_policy_all_fields_roundtrip() {
    let policy = LootFilterPolicy {
        protect_locked: false,
        rules: vec![FilterRule {
            category: Some(LootCategory::Armor),
            min_rarity: Some(Rarity::Uncommon),
            max_rarity: Some(Rarity::Epic),
            min_enchants: Some(1),
            max_enchants: Some(3),
            min_durability_permille: Some(250),
            max_durability_permille: Some(900),
            action: SortAction::Salvage,
        }],
        default_action: SortAction::Destroy,
    };
    let bytes = encode_filter_policy(&policy).expect("encode full rule");
    let back = decode_filter_policy(&bytes).expect("decode full rule");
    assert_eq!(back, policy);
}

#[test]
fn filter_policy_rejects_invalid_ranges_and_limits() {
    let inverted_rarity = LootFilterPolicy {
        protect_locked: true,
        rules: vec![FilterRule {
            category: None,
            min_rarity: Some(Rarity::Epic),
            max_rarity: Some(Rarity::Rare),
            min_enchants: None,
            max_enchants: None,
            min_durability_permille: None,
            max_durability_permille: None,
            action: SortAction::Keep,
        }],
        default_action: SortAction::Keep,
    };
    assert!(encode_filter_policy(&inverted_rarity).is_err());

    let over_durability = LootFilterPolicy {
        protect_locked: true,
        rules: vec![FilterRule {
            category: None,
            min_rarity: None,
            max_rarity: None,
            min_enchants: None,
            max_enchants: None,
            min_durability_permille: Some(1001),
            max_durability_permille: None,
            action: SortAction::Salvage,
        }],
        default_action: SortAction::Keep,
    };
    assert!(encode_filter_policy(&over_durability).is_err());

    let too_many_rules = LootFilterPolicy {
        protect_locked: true,
        rules: vec![
            FilterRule {
                category: Some(LootCategory::Junk),
                min_rarity: None,
                max_rarity: None,
                min_enchants: None,
                max_enchants: None,
                min_durability_permille: None,
                max_durability_permille: None,
                action: SortAction::Destroy,
            };
            MAX_FILTER_RULES + 1
        ],
        default_action: SortAction::Keep,
    };
    assert!(encode_filter_policy(&too_many_rules).is_err());
}

#[test]
fn filter_policy_rejects_corrupted_bytes() {
    let mut bytes = encode_filter_policy(&LootFilterPolicy::balanced_default()).unwrap();
    bytes[0] = b'X';
    assert!(decode_filter_policy(&bytes).is_err());

    let mut bad_flag = encode_filter_policy(&LootFilterPolicy::balanced_default()).unwrap();
    bad_flag[5] = 0x02;
    assert!(decode_filter_policy(&bad_flag).is_err());

    let mut trailing = encode_filter_policy(&LootFilterPolicy::balanced_default()).unwrap();
    trailing.push(0);
    assert!(decode_filter_policy(&trailing).is_err());

    let mut nonzero_unused = encode_filter_policy(&LootFilterPolicy {
        protect_locked: true,
        rules: vec![FilterRule {
            category: None,
            min_rarity: None,
            max_rarity: None,
            min_enchants: None,
            max_enchants: None,
            min_durability_permille: None,
            max_durability_permille: None,
            action: SortAction::Keep,
        }],
        default_action: SortAction::Keep,
    })
    .unwrap();
    // 规则起始偏移为 8，字节 +2 为未启用的 category。
    nonzero_unused[10] = 1;
    assert!(decode_filter_policy(&nonzero_unused).is_err());
}

#[test]
fn salvage_table_is_order_independent_and_roundtrips() {
    let table_a = SalvageRecycleTable {
        entries: vec![
            SalvageRecycleRule {
                item_id: "iron_sword".to_owned(),
                material_id: "iron_ingot".to_owned(),
                craft_material_cost: 2,
                recycle_rate_permille: SALVAGE_MATERIAL_RATE_PERMILLE,
            },
            SalvageRecycleRule {
                item_id: "copper_pickaxe".to_owned(),
                material_id: "copper_ingot".to_owned(),
                craft_material_cost: 3,
                recycle_rate_permille: MAX_SALVAGE_MATERIAL_PERMILLE,
            },
        ],
    };
    let table_b = SalvageRecycleTable {
        entries: table_a.entries.iter().rev().cloned().collect(),
    };
    let bytes_a = encode_salvage_table(&table_a).expect("encode table_a");
    let bytes_b = encode_salvage_table(&table_b).expect("encode table_b");
    assert_eq!(&bytes_a[0..4], &SALVAGE_TABLE_MAGIC);
    assert_eq!(bytes_a, bytes_b);

    let decoded = decode_salvage_table(&bytes_a).expect("decode salvage table");
    let rule = decoded.lookup("iron_sword").expect("lookup iron_sword");
    let ench = EnchantData::default();
    let summary = plan_batch_salvage(&[rule.to_spec(1000, Rarity::Common, &ench, 2)]);
    assert_eq!(summary.items_salvaged, 2);
    assert_eq!(summary.material_amount("iron_ingot"), 2);
}

#[test]
fn salvage_table_rejects_excessive_rate_and_duplicates() {
    let dup = SalvageRecycleTable {
        entries: vec![
            SalvageRecycleRule {
                item_id: "iron_axe".to_owned(),
                material_id: "iron_ingot".to_owned(),
                craft_material_cost: 3,
                recycle_rate_permille: 500,
            },
            SalvageRecycleRule {
                item_id: "iron_axe".to_owned(),
                material_id: "iron_ingot".to_owned(),
                craft_material_cost: 3,
                recycle_rate_permille: 500,
            },
        ],
    };
    assert!(encode_salvage_table(&dup).is_err());

    let over_rate = SalvageRecycleTable {
        entries: vec![SalvageRecycleRule {
            item_id: "iron_axe".to_owned(),
            material_id: "iron_ingot".to_owned(),
            craft_material_cost: 3,
            recycle_rate_permille: MAX_SALVAGE_MATERIAL_PERMILLE + 1,
        }],
    };
    assert!(encode_salvage_table(&over_rate).is_err());
}

#[test]
fn salvage_table_rejects_unsorted_wire_payload() {
    let mut raw = Vec::new();
    // 构造 2 条降序条目："zeta" 在前，"alpha" 在后。
    raw.extend_from_slice(&SALVAGE_TABLE_MAGIC);
    raw.push(1);
    raw.extend_from_slice(&2u16.to_le_bytes());
    for item_id in ["zeta", "alpha"] {
        raw.extend_from_slice(&(item_id.len() as u16).to_le_bytes());
        raw.extend_from_slice(item_id.as_bytes());
        let mat = "iron_ingot";
        raw.extend_from_slice(&(mat.len() as u16).to_le_bytes());
        raw.extend_from_slice(mat.as_bytes());
        raw.extend_from_slice(&2u32.to_le_bytes());
        raw.extend_from_slice(&500u16.to_le_bytes());
    }
    assert!(decode_salvage_table(&raw).is_err());
}
