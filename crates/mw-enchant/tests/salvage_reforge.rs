//! 掉落分拣、批量拆解守恒与固定种子词条重铸循环的单元与集成测试。

use mw_enchant::{
    base_xp_value, classify_loot, execute_reforge, partition_loot, plan_batch_salvage,
    preview_reforge_pool, reforge_cost, salvaged_essence_per_unit, salvaged_material_per_unit,
    salvaged_xp_per_unit, validate_state, EnchantData, EnchantEntry, FilterRule, Lineage,
    LootCandidate, LootCategory, LootFilterPolicy, Rarity, ReforgeError, ReforgeRequest,
    SalvageSpec, SortAction, TargetKind, MAX_LOCKED_ENTRIES, MAX_SALVAGE_MATERIAL_PERMILLE,
    PREFERRED_LINEAGE_WEIGHT, REFORGE_PITY_THRESHOLD,
};

fn ench_with(entries: &[(&str, u8)]) -> EnchantData {
    let mut data = EnchantData {
        entries: entries
            .iter()
            .map(|(id, lv)| EnchantEntry::new(*id, *lv))
            .collect(),
        ..EnchantData::default()
    };
    data.sort_entries();
    data
}

#[test]
fn loot_filter_balanced_default_and_locked_protection() {
    let policy = LootFilterPolicy::balanced_default();
    let items = [
        // 0: 普通杂物 -> 销毁
        LootCandidate {
            category: LootCategory::Junk,
            rarity: Rarity::Common,
            enchant_count: 0,
            durability_permille: None,
            count: 5,
            locked: false,
        },
        // 1: 锁定杂物 -> 强制保留
        LootCandidate {
            category: LootCategory::Junk,
            rarity: Rarity::Common,
            enchant_count: 0,
            durability_permille: None,
            count: 1,
            locked: true,
        },
        // 2: 无词条精良工具 -> 拆解
        LootCandidate {
            category: LootCategory::Tool,
            rarity: Rarity::Uncommon,
            enchant_count: 0,
            durability_permille: Some(800),
            count: 1,
            locked: false,
        },
        // 3: 低耐久带词条普通武器 -> 拆解
        LootCandidate {
            category: LootCategory::Weapon,
            rarity: Rarity::Common,
            enchant_count: 1,
            durability_permille: Some(150),
            count: 1,
            locked: false,
        },
        // 4: 稀有满耐久护甲 -> 保留
        LootCandidate {
            category: LootCategory::Armor,
            rarity: Rarity::Rare,
            enchant_count: 2,
            durability_permille: Some(1000),
            count: 1,
            locked: false,
        },
    ];

    let part = partition_loot(&policy, &items);
    assert_eq!(part.destroy, vec![0]);
    assert_eq!(part.keep, vec![1, 4]);
    assert_eq!(part.salvage, vec![2, 3]);
    assert_eq!(
        part.keep.len() + part.salvage.len() + part.destroy.len(),
        items.len()
    );
}

#[test]
fn custom_durability_rule_ignores_items_without_durability() {
    let policy = LootFilterPolicy {
        protect_locked: true,
        rules: vec![FilterRule {
            category: None,
            min_rarity: None,
            max_rarity: Some(Rarity::Rare),
            min_enchants: Some(0),
            max_enchants: Some(1),
            min_durability_permille: Some(100),
            max_durability_permille: Some(500),
            action: SortAction::Salvage,
        }],
        default_action: SortAction::Keep,
    };

    let material = LootCandidate {
        category: LootCategory::Material,
        rarity: Rarity::Common,
        enchant_count: 0,
        durability_permille: None,
        count: 10,
        locked: false,
    };
    let worn_tool = LootCandidate {
        category: LootCategory::Tool,
        rarity: Rarity::Rare,
        enchant_count: 1,
        durability_permille: Some(400),
        count: 1,
        locked: false,
    };
    assert_eq!(classify_loot(&policy, &material), SortAction::Keep);
    assert_eq!(classify_loot(&policy, &worn_tool), SortAction::Salvage);
}

#[test]
fn salvage_conservation_and_anti_exploit_invariants() {
    // 即使调用方传入超上限回收率与超 1000‰ 耐久，也不能超过 750‰，且严格小于合成消耗。
    for cost in [1u32, 2, 3, 5, 12, 100] {
        let got = salvaged_material_per_unit(cost, 1500, 1000);
        let cap = (cost as u64) * (MAX_SALVAGE_MATERIAL_PERMILLE as u64) / 1000;
        assert!(got <= cap);
        assert!(got < cost as u64, "cost={cost} got={got}");
    }

    // 禁忌刻痕不产历练与额外精华，防止上诅咒刷资源。
    let plain = EnchantData::default();
    let cursed = ench_with(&[("curse_overheat", 1)]);
    assert_eq!(salvaged_xp_per_unit(&cursed), 0);
    assert_eq!(
        salvaged_essence_per_unit(Rarity::Common, 1000, &cursed),
        salvaged_essence_per_unit(Rarity::Common, 1000, &plain)
    );

    // 常规词条历练回收严格等于 base_xp_value / 2（500‰ 向下取整）。
    let enchanted = ench_with(&[("quick_hand", 2), ("unbreaking", 3)]);
    let expected_xp = base_xp_value(2) / 2 + base_xp_value(3) / 2;
    assert_eq!(salvaged_xp_per_unit(&enchanted), expected_xp);
    assert!(expected_xp < base_xp_value(2) + base_xp_value(3));
}

#[test]
fn batch_salvage_matches_repeated_single_salvage() {
    let e1 = ench_with(&[("quick_hand", 1)]);
    let single = SalvageSpec::single("iron_ingot", 5, 800, Rarity::Uncommon, &e1);
    let one = plan_batch_salvage(std::slice::from_ref(&single));
    let mut batch = single;
    batch.quantity = 7;
    let many = plan_batch_salvage(&[batch]);

    assert_eq!(many.items_salvaged, 7);
    assert_eq!(
        many.material_amount("iron_ingot"),
        one.material_amount("iron_ingot") * 7
    );
    assert_eq!(many.essence, one.essence * 7);
    assert_eq!(many.xp, one.xp * 7);
}

#[test]
fn reforge_pool_intervals_sum_to_1000_and_prefer_lineage() {
    let current = ench_with(&[("quick_hand", 2)]);
    let req = ReforgeRequest {
        seed: 0x1234_5678,
        nonce: 0,
        target: TargetKind::Tool,
        current: &current,
        locked_ids: &["quick_hand"],
        preferred_lineage: Some(Lineage::Crystal),
        tier: 2,
        pity_count: 0,
        desired_slots: 3,
    };

    let preview = preview_reforge_pool(&req).expect("preview ok");
    assert_eq!(
        preview.locked_entries,
        vec![EnchantEntry::new("quick_hand", 2)]
    );
    assert_eq!(preview.roll_slots, 2);

    let mut expected_start = 0u16;
    let mut total_prob = 0u32;
    for entry in &preview.pool {
        assert_eq!(entry.range_start_permille, expected_start);
        assert_eq!(
            entry.range_end_permille,
            entry.range_start_permille + entry.prob_permille
        );
        expected_start = entry.range_end_permille;
        total_prob += entry.prob_permille as u32;
        if entry.lineage == Lineage::Crystal {
            assert_eq!(entry.weight, PREFERRED_LINEAGE_WEIGHT);
        }
    }
    assert_eq!(total_prob, 1000);
    assert_eq!(expected_start, 1000);
}

#[test]
fn reforge_is_deterministic_preserves_locks_and_triggers_pity() {
    let current = ench_with(&[("quick_hand", 2)]);
    let req = ReforgeRequest {
        seed: 0xDEAD_BEEF_CAFE_0001,
        nonce: 42,
        target: TargetKind::Tool,
        current: &current,
        locked_ids: &["quick_hand"],
        preferred_lineage: Some(Lineage::Crystal),
        tier: 3,
        pity_count: REFORGE_PITY_THRESHOLD,
        desired_slots: 3,
    };

    let r1 = execute_reforge(&req, 500, 500).expect("first reforge");
    let r2 = execute_reforge(&req, 500, 500).expect("second reforge");
    assert_eq!(r1, r2);
    assert_eq!(r1.result.level_of("quick_hand"), Some(2));
    assert!(validate_state(TargetKind::Tool, &r1.result).is_ok());
    assert!(r1.hit_max_level);
    assert_eq!(r1.next_pity_count, 0);
}

#[test]
fn reforge_error_checks_and_end_to_end_loop() {
    let current = ench_with(&[("quick_hand", 2), ("unbreaking", 1), ("dig_mend", 1)]);
    let missing_lock = ReforgeRequest {
        seed: 1,
        nonce: 0,
        target: TargetKind::Tool,
        current: &current,
        locked_ids: &["echo_strike"],
        preferred_lineage: None,
        tier: 2,
        pity_count: 0,
        desired_slots: 3,
    };
    assert!(matches!(
        preview_reforge_pool(&missing_lock),
        Err(ReforgeError::LockedEntryMissing(_))
    ));

    let too_many = ReforgeRequest {
        locked_ids: &["a", "b", "c", "d"],
        ..missing_lock.clone()
    };
    assert_eq!(
        preview_reforge_pool(&too_many),
        Err(ReforgeError::TooManyLocks {
            locked: 4,
            max: MAX_LOCKED_ENTRIES
        })
    );

    let (need_ess, need_xp) = reforge_cost(1, 2);
    let valid = ReforgeRequest {
        locked_ids: &["quick_hand"],
        ..missing_lock
    };
    assert!(matches!(
        execute_reforge(&valid, need_ess - 1, need_xp),
        Err(ReforgeError::InsufficientEssence { .. })
    ));
    assert!(matches!(
        execute_reforge(&valid, need_ess, need_xp - 1),
        Err(ReforgeError::InsufficientXp { .. })
    ));

    // 端到端闭环：拆解多余装备积累精华与历练 -> 用于锁定重铸目标工具。
    let scrap_ench = ench_with(&[("unbreaking", 2)]);
    let summary = plan_batch_salvage(&[SalvageSpec {
        material_id: "iron_ingot",
        craft_material_cost: 6,
        durability_permille: 600,
        rarity: Rarity::Rare,
        enchants: &scrap_ench,
        quantity: 4,
        recycle_rate_permille: 500,
    }]);
    assert!(summary.essence >= need_ess);
    assert!(summary.xp >= need_xp);
    let reforged = execute_reforge(&valid, summary.essence, summary.xp).expect("loop reforge");
    assert_eq!(reforged.result.level_of("quick_hand"), Some(2));
}
