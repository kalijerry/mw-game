//! `ench.v1` 物品附加数据薄接入与 `player.json` 向后兼容测试。

use mw_items::enchant::{EnchantData, EnchantEntry, EnchantError, TargetKind};
use mw_items::save::{
    player_file_from_json, player_file_to_json, player_file_with_progress_from_json,
    player_file_with_progress_to_json,
};
use mw_items::{ItemRegistry, ItemStack, PlayerInv, PlayerProgress};

fn reg() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[
            {"key":"stone","name":"石头","category":"block","max_stack":64},
            {"key":"iron_pick","name":"铁镐","category":"tool","max_stack":1,
             "tool":{"kind":"pickaxe","tier":2,"speed_pct":400,"max_durability":250}},
            {"key":"iron_boots","name":"铁靴子","category":"tool","max_stack":1,
             "armor":{"slot":"boots","defense":2,"toughness":1,"knockback_resistance_permille":50,"max_durability":200}},
            {"key":"inscribed_scroll","name":"铭文卷轴","category":"other","max_stack":1}
        ]}"#,
    )
    .unwrap()
}

#[test]
fn ench_v1_rejects_stackables_and_deduplicates_unsorted_entries() {
    let r = reg();
    let stone = ItemStack::new(r.id("stone").unwrap(), 1);
    let pick = ItemStack::new(r.id("iron_pick").unwrap(), 1);
    let boots = ItemStack::new(r.id("iron_boots").unwrap(), 1);
    let scroll = ItemStack::new(r.id("inscribed_scroll").unwrap(), 1);

    assert_eq!(r.enchant_target(pick.item), Some(TargetKind::Tool));
    assert_eq!(r.enchant_target(boots.item), Some(TargetKind::ArmorBoots));
    assert_eq!(r.enchant_target(scroll.item), Some(TargetKind::Scroll));
    assert_eq!(r.enchant_target(stone.item), None);

    let d1 = EnchantData {
        entries: vec![
            EnchantEntry::new("unbreaking", 2),
            EnchantEntry::new("quick_hand", 1),
        ],
        ..EnchantData::default()
    };
    let d2 = EnchantData {
        entries: vec![
            EnchantEntry::new("quick_hand", 1),
            EnchantEntry::new("unbreaking", 2),
        ],
        ..EnchantData::default()
    };
    assert_eq!(
        r.with_enchant(stone, Some(&d1)),
        Err(EnchantError::StackableItemRejected)
    );
    let p1 = r.with_enchant(pick, Some(&d1)).unwrap();
    let p2 = r.with_enchant(pick, Some(&d2)).unwrap();
    assert_eq!(p1.data, p2.data);
    let read_back = r.enchant_data(p1).unwrap().unwrap();
    assert_eq!(read_back.entries[0].id, "quick_hand");
    assert_eq!(read_back.entries[1].id, "unbreaking");
    assert_eq!(r.with_enchant(p1, None).unwrap().data, None);
}

#[test]
fn player_json_backward_compat_and_progress_round_trip() {
    let r = reg();
    let mut inv = PlayerInv::new();
    let pick = ItemStack::new(r.id("iron_pick").unwrap(), 1);
    let data = EnchantData {
        imprints_used: 1,
        entries: vec![EnchantEntry::new("quick_hand", 3)],
        ..EnchantData::default()
    };
    inv.inv
        .set(0, Some(r.with_enchant(pick, Some(&data)).unwrap()));

    // 默认进度时不写出 progress 字段，写入单份 inv 的 v2 格式。
    let v2_plain = player_file_to_json(&r, "survival", &inv);
    let default_new =
        player_file_with_progress_to_json(&r, "survival", &inv, PlayerProgress::default());
    assert_eq!(v2_plain, default_new);
    assert!(!v2_plain.contains("\"progress\":"));
    assert!(!v2_plain.contains("\"survival\":"));
    assert!(!v2_plain.contains("\"creative\":"));
    let (_, back, prog_back) = player_file_with_progress_from_json(&r, &v2_plain).unwrap();
    assert_eq!(prog_back, PlayerProgress::default());
    assert_eq!(
        r.enchant_data(back.inv.get(0).unwrap()).unwrap(),
        Some(data.clone())
    );

    // 旧版 v1 双背包兼容：以生存那份为准，创造那份放得下的进空位，放不下的丢弃。
    let mut creative = PlayerInv::new();
    let extra = ItemStack::new(r.id("iron_pick").unwrap(), 1);
    creative.inv.set(0, Some(extra));
    let mut full = inv.clone();
    for i in 1..full.inv.len() {
        full.inv.set(i, Some(extra));
    }
    let legacy_fit = serde_json::json!({
        "version": 1,
        "mode": "creative",
        "survival": mw_items::save::player_to_json(&r, &inv),
        "creative": mw_items::save::player_to_json(&r, &creative),
    })
    .to_string();
    let (m, merged) = player_file_from_json(&r, &legacy_fit).unwrap();
    assert_eq!(m, "creative");
    assert_eq!(
        r.enchant_data(merged.inv.get(0).unwrap()).unwrap(),
        Some(data)
    );
    assert_eq!(merged.inv.get(1), Some(extra));

    let legacy_full = serde_json::json!({
        "version": 1,
        "mode": "survival",
        "survival": mw_items::save::player_to_json(&r, &full),
        "creative": mw_items::save::player_to_json(&r, &creative),
    })
    .to_string();
    let (_, merged_full) = player_file_from_json(&r, &legacy_full).unwrap();
    assert_eq!(merged_full.inv, full.inv);

    // 非零进度往返且旧接口仍可忽略新字段读取。
    let mut prog = PlayerProgress::default();
    prog.award_xp(120);
    // 120 点累计历练按分段曲线为 8 级（8²+6×8=112 <= 120 < 9²+6×9=135）。
    assert_eq!(prog.display_level(), 8);
    assert_eq!(prog.display_level(), mw_items::xp_level::level_from_xp(120));
    assert!(!prog.spend_xp(200));
    assert!(prog.spend_xp(35));
    prog.bump_ench_nonce();
    let encoded = player_file_with_progress_to_json(&r, "survival", &inv, prog);
    assert!(encoded.contains("\"progress\""));
    let (_, _, decoded_prog) = player_file_with_progress_from_json(&r, &encoded).unwrap();
    assert_eq!(decoded_prog, prog);
    assert_eq!(
        decoded_prog,
        PlayerProgress {
            xp: 85,
            total_xp_earned: 120,
            ench_nonce: 1,
        }
    );
    assert!(player_file_from_json(&r, &encoded).is_ok());
}

/// 易散铭印：耐久低于两成停用护甲词条，回到五成才恢复。
#[test]
fn unstable_armor_suspends_below_200_and_resumes_at_500_permille() {
    let r = reg();
    let entry = |id: &str| EnchantEntry::new(id, 1);
    let mut data = EnchantData {
        version: 1,
        imprints_used: 0,
        entries: vec![entry("gale_step"), entry("curse_unstable")],
        trailing: Vec::new(),
    };
    data.sort_entries();
    let boots = ItemStack::new(r.id("iron_boots").unwrap(), 1);
    let boots = r.with_enchant(boots, Some(&data)).unwrap();
    // 磨掉 `wear` 点（满耐久 200）后，在原先 `was` 停用状态下是否生效。
    let works = |wear: u32, was: bool| {
        let mut inv = PlayerInv::new();
        let worn = r.with_entry(
            boots,
            mw_items::ARMOR_WEAR_KEY,
            Some(wear.to_le_bytes().to_vec()),
        );
        inv.armor.set(3, Some(worn));
        let sum = inv.armor_enchant_summary(&r, [false, false, false, was]);
        sum.move_speed_permille > 0
    };
    assert!(works(0, false));
    assert!(!works(180, false), "剩一成应停用");
    assert!(!works(120, true), "剩四成仍停用");
    // 回到五成恢复
    assert!(works(100, true), "回到五成恢复");
}

#[test]
fn weapon_spec_validates_legacy_compat_and_enchant_targets() {
    let raw = r#"{"items":[
        {"key":"legacy_pick","name":"旧镐","category":"tool","max_stack":1,
         "tool":{"kind":"pickaxe","tier":1,"speed_pct":200,"max_durability":60}},
        {"key":"iron_sword","name":"铁剑","category":"tool","max_stack":1,"durability":250,
         "weapon":{"kind":"sword","base_damage":7,"attack_cooldown_ms":625,"reach_mm":3000,"sweep":true}},
        {"key":"bow","name":"弓","category":"tool","max_stack":1,"durability":200,
         "weapon":{"kind":"bow","base_damage":6,"attack_cooldown_ms":1000,"reach_mm":32000}},
        {"key":"iron_axe","name":"铁斧","category":"tool","max_stack":1,
         "tool":{"kind":"axe","tier":3,"speed_pct":550,"max_durability":280},
         "weapon":{"kind":"axe","base_damage":9,"attack_cooldown_ms":1100,"reach_mm":3000,"shield_break":true}}
    ]}"#;
    let reg = ItemRegistry::from_json(raw).unwrap();
    let legacy = reg.id("legacy_pick").unwrap();
    let sword = reg.id("iron_sword").unwrap();
    let bow = reg.id("bow").unwrap();
    let axe = reg.id("iron_axe").unwrap();
    assert_eq!(reg.weapon_spec_for(legacy), None);
    assert_eq!(reg.enchant_target(legacy), Some(TargetKind::Tool));
    assert_eq!(reg.enchant_target(sword), Some(TargetKind::Weapon));
    assert_eq!(reg.enchant_target(bow), Some(TargetKind::Weapon));
    assert_eq!(reg.enchant_target(axe), Some(TargetKind::ToolWeapon));
    assert!(reg.weapon_spec_for(sword).unwrap().sweep);
    assert!(reg.weapon_spec_for(axe).unwrap().shield_break);

    let bad_zero_cd = r#"{"items":[{"key":"s","name":"剑","category":"tool","max_stack":1,
        "weapon":{"kind":"sword","base_damage":5,"attack_cooldown_ms":0,"reach_mm":3000}}]}"#;
    assert!(ItemRegistry::from_json(bad_zero_cd).is_err());

    let bad_stack = r#"{"items":[{"key":"s","name":"剑","category":"tool","max_stack":2,
        "weapon":{"kind":"sword","base_damage":5,"attack_cooldown_ms":600,"reach_mm":3000}}]}"#;
    assert!(ItemRegistry::from_json(bad_stack).is_err());

    let bad_reach = r#"{"items":[{"key":"s","name":"剑","category":"tool","max_stack":1,
        "weapon":{"kind":"sword","base_damage":5,"attack_cooldown_ms":600,"reach_mm":0}}]}"#;
    assert!(ItemRegistry::from_json(bad_reach).is_err());

    // 剑与斧均可校验并写入武器词条。
    let mut we = EnchantData {
        entries: vec![
            EnchantEntry::new("ember_edge", 1),
            EnchantEntry::new("keen_pierce", 2),
        ],
        ..EnchantData::default()
    };
    we.sort_entries();
    assert!(mw_items::enchant::validate_state(TargetKind::Weapon, &we).is_ok());
    assert!(mw_items::enchant::validate_state(TargetKind::ToolWeapon, &we).is_ok());
    let enchanted_sword = reg
        .with_enchant(ItemStack::new(sword, 1), Some(&we))
        .unwrap();
    let (wm, _, active, _) =
        mw_items::enchant_stats::weapon_enchant_state(&reg, enchanted_sword, false);
    assert!(active && wm.ember_seconds == 3 && wm.armor_pierce == 4);
}
