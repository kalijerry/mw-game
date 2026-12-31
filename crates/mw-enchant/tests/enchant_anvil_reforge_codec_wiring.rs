//! `mw-enchant` 跨模块接线集成测试：`anvil`、`reforge`/`reforge_pool`、
//! `resonance`、`loot_filter_codec` 与 `codec` 的规则守恒、坏数据拒收及确定性。

use mw_enchant::resonance::catalyst_entry;
use mw_enchant::*;
use std::collections::BTreeMap;

fn ench(imprints_used: u8, entries: &[(&str, u8)]) -> EnchantData {
    let entries = entries
        .iter()
        .map(|&(id, lv)| EnchantEntry::new(id, lv))
        .collect();
    let mut data = EnchantData {
        imprints_used,
        entries,
        ..EnchantData::default()
    };
    data.sort_entries();
    data
}

fn empty_rule(action: SortAction) -> FilterRule {
    FilterRule {
        category: None,
        min_rarity: None,
        max_rarity: None,
        min_enchants: None,
        max_enchants: None,
        min_durability_permille: None,
        max_durability_permille: None,
        action,
    }
}

#[test]
fn resonance_tier_and_preferred_lineage_wire_into_reforge_and_codec() {
    let world = BTreeMap::from([
        ([1, 0, 0], "base:signal_delay_4_on:east"),
        ([2, 0, 0], "base:signal_gate_xor_busy"),
        ([3, 0, 0], "base:signal_chip_lit"),
        ([-1, 0, 0], "base:campfire_tin"),
        ([-2, 0, 0], "base:archive_shelf_open"),
        ([0, 1, 0], "base:unknown_decorative_stone"),
    ]);
    let res = scan_resonance(|pos| world.get(&pos).copied());
    assert_eq!(res, scan_resonance(|pos| world.get(&pos).copied()));
    let blocks: Vec<&str> = res.catalysts.iter().map(|c| c.block).collect();
    assert!(blocks.windows(2).all(|w| w[0] < w[1]));
    assert!(!blocks.contains(&"unknown_decorative_stone"));
    assert_eq!(res.weights_permille.iter().sum::<u32>(), 1000);

    let preferred = Lineage::ALL
        .into_iter()
        .max_by_key(|l| res.weights_permille[l.index()])
        .expect("dominant lineage");
    let current = ench(1, &[("unbreaking", 2), ("quick_hand", 1)]);
    let req = ReforgeRequest {
        seed: 0x0102_0304_0506_0708,
        nonce: 7,
        target: TargetKind::Tool,
        current: &current,
        locked_ids: &["unbreaking", "quick_hand", "unbreaking"],
        preferred_lineage: Some(preferred),
        tier: res.tier,
        pity_count: 0,
        desired_slots: 4,
    };
    let preview = preview_reforge_pool(&req).expect("preview ok");
    assert_eq!(
        preview.locked_entries,
        vec![
            EnchantEntry::new("quick_hand", 1),
            EnchantEntry::new("unbreaking", 2),
        ]
    );
    let outcome = execute_reforge(&req, 500, 500).expect("reforge ok");
    assert_eq!(outcome.result.imprints_used, 1);
    assert!(validate_state(TargetKind::Tool, &outcome.result).is_ok());
    let encoded = encode_ench(&outcome.result).expect("encode reforged");
    let decoded = decode_ench(&encoded).expect("decode reforged");
    assert_eq!(decoded, outcome.result);
    assert_eq!(encode_ench(&decoded).expect("re-encode"), encoded);
}

#[test]
fn reforge_pity_progression_resets_only_on_max_level_and_survives_codec() {
    assert_eq!(max_level_chance_permille(0), 350);
    assert_eq!(max_level_chance_permille(1), 500);
    assert_eq!(max_level_chance_permille(2), 650);
    assert_eq!(max_level_chance_permille(3), 800);
    assert_eq!(max_level_chance_permille(REFORGE_PITY_THRESHOLD), 1000);
    assert_eq!(max_level_chance_permille(u8::MAX), 1000);
    assert_eq!(reforge_cost(2, 0), reforge_cost(2, 1));

    let mut current = ench(2, &[("quick_hand", 2)]);
    let mut pity = 0u8;
    let mut saw_reset = false;
    for nonce in 0..8u64 {
        let req = ReforgeRequest {
            seed: 0xABCD_1234_9876_5432,
            nonce,
            target: TargetKind::Tool,
            current: &current,
            locked_ids: &["quick_hand"],
            preferred_lineage: None,
            tier: 3,
            pity_count: pity,
            desired_slots: 3,
        };
        let out = execute_reforge(&req, 1000, 1000).expect("step reforge");
        assert_eq!(out.result.level_of("quick_hand"), Some(2));
        assert_eq!(out.result.imprints_used, 2);
        if out.hit_max_level {
            assert_eq!(out.next_pity_count, 0);
            saw_reset = true;
        } else {
            assert_eq!(out.next_pity_count, pity.saturating_add(1));
        }
        pity = out.next_pity_count;
        current = decode_ench(&encode_ench(&out.result).expect("encode")).expect("decode");
    }
    assert!(saw_reset, "expected pity reset within 8 rolls");
}

#[test]
fn reforge_pool_respects_mutex_exclusion_and_clamps_roll_slots() {
    let current = ench(0, &[("auto_smelt", 1), ("vein_chain", 1)]);
    let req = ReforgeRequest {
        seed: 99,
        nonce: 1,
        target: TargetKind::Tool,
        current: &current,
        locked_ids: &["auto_smelt", "vein_chain"],
        preferred_lineage: Some(Lineage::Hearth),
        tier: 2,
        pity_count: 1,
        desired_slots: 1,
    };
    let preview = preview_reforge_pool(&req).expect("preview ok");
    assert_eq!(preview.roll_slots, 1);
    let excluded = ["auto_smelt", "vein_chain", "silk_shape", "area_work"];
    assert!(preview.pool.iter().all(|e| !excluded.contains(&e.id)));
    let out = execute_reforge(&req, 500, 500).expect("reforge ok");
    assert_eq!(out.rolled_entries.len(), 1);
    assert!(validate_state(TargetKind::Tool, &out.result).is_ok());
}

#[test]
fn anvil_repair_chain_and_name_validation_preserve_enchant_bytes() {
    assert_eq!(validate_custom_name("  星辉工镐  ").unwrap(), "星辉工镐");
    assert!(!AnvilError::EmptyName.to_string().is_empty());
    assert!(!AnvilError::ZeroMaxDurability.to_string().is_empty());

    let before = encode_ench(&ench(1, &[("quick_hand", 3), ("unbreaking", 2)])).unwrap();
    let s1 = material_repair(200, 100, 1, 0).expect("material repair");
    assert_eq!(s1.new_durability, 150);
    assert_eq!(s1.xp_cost, MATERIAL_REPAIR_BASE_XP + prior_work_penalty(0));
    assert_eq!(s1.new_prior_work, 1);
    assert_eq!(s1.penalty_delta, prior_work_penalty(1));

    let s2 = combine_repair(200, s1.new_durability, 30, s1.new_prior_work, 2).unwrap();
    let s2_rev = combine_repair(200, 30, s1.new_durability, 2, s1.new_prior_work).unwrap();
    assert_eq!(s2.new_durability, 200);
    assert_eq!(
        s2.xp_cost,
        COMBINE_BASE_XP + prior_work_penalty(1) + prior_work_penalty(2)
    );
    assert_eq!((s2.xp_cost, s2.new_prior_work), (s2_rev.xp_cost, 3));
    assert_eq!(s2.new_prior_work, s2_rev.new_prior_work);
    assert_eq!(encode_ench(&decode_ench(&before).unwrap()).unwrap(), before);
}

#[test]
fn ench_codec_rejects_malformed_unsorted_duplicate_and_limit_payloads() {
    let mut bad_ver = ench(0, &[]);
    bad_ver.version = 0;
    assert!(encode_ench(&bad_ver).is_err());
    assert!(decode_ench(&[0, 0, 0, 0]).is_err());
    assert_eq!(
        encode_ench(&ench(MAX_IMPRINTS + 1, &[])),
        Err(EnchantError::ImprintLimitReached)
    );
    assert_eq!(
        decode_ench(&[1, MAX_IMPRINTS + 1, 0, 0]),
        Err(EnchantError::ImprintLimitReached)
    );
    let dup = EnchantData {
        entries: vec![
            EnchantEntry::new("quick_hand", 1),
            EnchantEntry::new("quick_hand", 2),
        ],
        ..EnchantData::default()
    };
    assert!(matches!(
        encode_ench(&dup),
        Err(EnchantError::DuplicateEntry(_))
    ));
    assert!(encode_ench(&ench(0, &[("", 1)])).is_err());
    let too_many = EnchantData {
        entries: (0..65)
            .map(|i| EnchantEntry::new(format!("e{i:02}"), 1))
            .collect(),
        ..EnchantData::default()
    };
    assert!(encode_ench(&too_many).is_err());
    for bad in [
        &[1, 0, 65, 0][..],
        &[1, 0, 2, 0, 2, 0, b'z', b'z', 1, 2, 0, b'a', b'a', 1],
        &[1, 0, 1, 0, 2, 0, 0xFF, 0xFE, 1],
        &[1],
        &[1, 0, 0],
        &[1, 0, 1, 0, 0, 0, 1],
        &[1, 0, 0, 0, 0xAA],
    ] {
        assert!(decode_ench(bad).is_err(), "bad={bad:?}");
    }
    assert!(decode_ench(&vec![1; 4097]).is_err());
    let huge_future = EnchantData {
        version: 2,
        trailing: vec![0; 4095],
        ..EnchantData::default()
    };
    assert!(encode_ench(&huge_future).is_err());
}

#[test]
fn loot_filter_codec_rejects_bad_wire_cases_and_preserves_partition() {
    let mut bad_e = empty_rule(SortAction::Keep);
    (bad_e.min_enchants, bad_e.max_enchants) = (Some(3), Some(1));
    assert!(validate_filter_rule(&bad_e).is_err());

    let mut bad_d = empty_rule(SortAction::Salvage);
    (bad_d.min_durability_permille, bad_d.max_durability_permille) = (Some(600), Some(200));
    assert!(validate_filter_rule(&bad_d).is_err());

    let policy = LootFilterPolicy {
        protect_locked: false,
        rules: vec![FilterRule {
            category: Some(LootCategory::Junk),
            ..empty_rule(SortAction::Destroy)
        }],
        default_action: SortAction::Keep,
    };
    let wire = encode_filter_policy(&policy).expect("encode policy");
    assert_eq!(&wire[0..4], &LOOT_FILTER_MAGIC);
    assert_eq!(wire[4], LOOT_FILTER_CODEC_VERSION);
    let back = decode_filter_policy(&wire).expect("decode policy");
    let items = [LootCandidate {
        category: LootCategory::Junk,
        rarity: Rarity::Common,
        enchant_count: 0,
        durability_permille: None,
        count: 1,
        locked: true,
    }];
    assert_eq!(partition_loot(&back, &items).destroy, vec![0]);

    for (idx, val) in [(4, 99), (6, 9), (8, 0x80), (9, 9), (10, 9), (15, 1)] {
        let mut bad = wire.clone();
        bad[idx] = val;
        assert!(decode_filter_policy(&bad).is_err(), "idx={idx} val={val}");
    }
    assert!(decode_filter_policy(&wire[..4]).is_err());
    assert!(decode_filter_policy(&wire[..wire.len() - 1]).is_err());
    assert!(decode_filter_policy(&vec![0; MAX_POLICY_BYTES + 1]).is_err());
    let mut over_count = [0u8; 8];
    over_count[0..4].copy_from_slice(&LOOT_FILTER_MAGIC);
    over_count[4] = LOOT_FILTER_CODEC_VERSION;
    over_count[7] = (MAX_FILTER_RULES + 1) as u8;
    assert!(decode_filter_policy(&over_count).is_err());
}

#[test]
fn resonance_normalization_and_empty_catalyst_world_are_deterministic() {
    for (raw, expected) in [
        ("base:signal_delay_2:west", "signal_delay"),
        ("base:signal_delay_2_on:west", "signal_delay_2"),
        ("signal_compare_subtract", "signal_compare"),
        ("base:campfire_nickel", "campfire"),
    ] {
        assert_eq!(normalize_block_base(raw), expected, "raw={raw}");
    }
    assert_eq!(
        catalyst_entry("base:archive_shelf_open").map(|(_, l, p)| (l, p)),
        catalyst_info("archive_shelf")
    );
    assert_eq!(catalyst_info("base:nonexistent_block"), None);
    let world = BTreeMap::from([([1, 0, 0], "base:nonexistent_block")]);
    let s = scan_resonance(|pos| world.get(&pos).copied());
    assert_eq!((s.total_power, s.tier, s.forbidden_unlocked), (0, 1, false));
    assert!(s.catalysts.is_empty());
    assert_eq!(s.weights_permille.iter().sum::<u32>(), 1000);
}
