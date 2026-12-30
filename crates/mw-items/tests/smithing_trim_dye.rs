//! 锻造台升阶配方、盔甲纹饰模板目录与自由混色染色护甲集成测试。

use mw_items::{
    apply_smithing_upgrade, mix_armor_dye, mix_standard_dyes, upgrade_durability_damage,
    wash_armor_dye, ArmorTrim, GearSnapshot, RgbColor, SmithingError, StandardDye, TrimMaterial,
    TrimPattern, UpgradeRecipe, ARMOR_DYE_KEY, ARMOR_TRIM_KEY,
};
use std::collections::HashSet;

#[test]
fn trim_patterns_and_materials_slug_roundtrip_and_unique() {
    assert!(TrimPattern::ALL.len() >= 18);
    let mut pattern_slugs = HashSet::new();
    for pattern in TrimPattern::ALL {
        let slug = pattern.slug();
        assert!(!slug.is_empty());
        assert!(pattern_slugs.insert(slug), "duplicate pattern slug: {slug}");
        assert_eq!(TrimPattern::from_slug(slug), Some(pattern));
    }
    assert_eq!(TrimPattern::from_slug("unknown_pattern"), None);

    assert!(TrimMaterial::ALL.len() >= 10);
    let mut material_slugs = HashSet::new();
    for material in TrimMaterial::ALL {
        let slug = material.slug();
        assert!(!slug.is_empty());
        assert!(
            material_slugs.insert(slug),
            "duplicate material slug: {slug}"
        );
        assert_eq!(TrimMaterial::from_slug(slug), Some(material));
        let _rgb = material.palette_rgb();
    }
    assert_eq!(TrimMaterial::from_slug("unknown_material"), None);
}

#[test]
fn armor_trim_payload_encode_decode_and_validation() {
    assert_eq!(ARMOR_TRIM_KEY, "armor.trim");
    let trim = ArmorTrim::new(TrimPattern::Bastion, TrimMaterial::SunGold);
    let encoded = trim.encode();
    assert_eq!(encoded, "bastion:sun_gold");
    assert_eq!(ArmorTrim::decode(&encoded), Ok(trim));

    let bytes = trim.to_bytes();
    assert_eq!(ArmorTrim::from_bytes(&bytes), Ok(trim));

    assert_eq!(
        ArmorTrim::try_from_slugs("nonexistent", "sun_gold"),
        Err(SmithingError::UnknownPattern("nonexistent".to_owned()))
    );
    assert_eq!(
        ArmorTrim::try_from_slugs("bastion", "nonexistent"),
        Err(SmithingError::UnknownMaterial("nonexistent".to_owned()))
    );
    assert_eq!(
        ArmorTrim::decode("bastion"),
        Err(SmithingError::InvalidTrimFormat)
    );
    assert_eq!(
        ArmorTrim::decode("bastion:sun_gold:extra"),
        Err(SmithingError::InvalidTrimFormat)
    );
    assert_eq!(
        ArmorTrim::from_bytes(&[0xFF, 0xFE]),
        Err(SmithingError::InvalidTrimFormat)
    );
}

#[test]
fn smithing_upgrade_preserves_durability_ratio_name_inscriptions_and_trim() {
    let recipe = UpgradeRecipe {
        template_id: "base:alloy_upgrade_template",
        base_item_key: "base:deepcrystal_pickaxe",
        catalyst_key: "base:pyro_alloy_ingot",
        output_item_key: "base:pyro_alloy_pickaxe",
        output_max_durability: 2000,
    };
    let trim = ArmorTrim::new(TrimPattern::Aegis, TrimMaterial::Azureite);
    let gear = GearSnapshot {
        item_key: "base:deepcrystal_pickaxe".to_owned(),
        damage_taken: 250,
        max_durability: 1000,
        custom_name: Some("开山镐".to_owned()),
        inscriptions: vec![("efficiency".to_owned(), 5), ("unbreaking".to_owned(), 3)],
        trim: Some(trim),
    };

    let upgraded = apply_smithing_upgrade(
        &recipe,
        "base:alloy_upgrade_template",
        "base:pyro_alloy_ingot",
        &gear,
    )
    .expect("upgrade should succeed");

    assert_eq!(upgraded.item_key, "base:pyro_alloy_pickaxe");
    assert_eq!(upgraded.max_durability, 2000);
    // 剩余 750/1000 -> 1500/2000，已损耗 500
    assert_eq!(upgraded.damage_taken, 500);
    assert_eq!(upgraded.custom_name.as_deref(), Some("开山镐"));
    assert_eq!(upgraded.inscriptions, gear.inscriptions);
    assert_eq!(upgraded.trim, Some(trim));
}

#[test]
fn smithing_upgrade_boundary_and_error_guards() {
    assert_eq!(upgrade_durability_damage(50, 0, 1000), 0);
    assert_eq!(upgrade_durability_damage(50, 100, 0), 0);
    assert_eq!(upgrade_durability_damage(0, 100, 500), 0);
    // 超界已损耗裁剪到 max，结果视为完全耗损
    assert_eq!(upgrade_durability_damage(999, 100, 500), 500);
    // 仅剩 1 点耐久时升阶仍至少保留 1 点可用耐久
    assert_eq!(upgrade_durability_damage(999, 1000, 50), 49);

    let recipe = UpgradeRecipe {
        template_id: "base:alloy_upgrade_template",
        base_item_key: "base:deepcrystal_helm",
        catalyst_key: "base:pyro_alloy_ingot",
        output_item_key: "base:pyro_alloy_helm",
        output_max_durability: 400,
    };
    let gear = GearSnapshot {
        item_key: "base:deepcrystal_helm".to_owned(),
        damage_taken: 10,
        max_durability: 200,
        custom_name: None,
        inscriptions: Vec::new(),
        trim: None,
    };

    assert_eq!(
        apply_smithing_upgrade(&recipe, "wrong_tpl", "base:pyro_alloy_ingot", &gear),
        Err(SmithingError::TemplateMismatch)
    );
    assert_eq!(
        apply_smithing_upgrade(&recipe, "base:alloy_upgrade_template", "wrong_mat", &gear),
        Err(SmithingError::CatalystMismatch)
    );
    let wrong_base = GearSnapshot {
        item_key: "base:copper_helm".to_owned(),
        ..gear.clone()
    };
    assert_eq!(
        apply_smithing_upgrade(
            &recipe,
            "base:alloy_upgrade_template",
            "base:pyro_alloy_ingot",
            &wrong_base
        ),
        Err(SmithingError::BaseItemMismatch)
    );
    let zero_dur_recipe = UpgradeRecipe {
        output_max_durability: 0,
        ..recipe.clone()
    };
    assert_eq!(
        apply_smithing_upgrade(
            &zero_dur_recipe,
            "base:alloy_upgrade_template",
            "base:pyro_alloy_ingot",
            &gear
        ),
        Err(SmithingError::ZeroOutputDurability)
    );
    let empty_recipe = UpgradeRecipe {
        catalyst_key: "",
        ..recipe
    };
    assert_eq!(
        apply_smithing_upgrade(&empty_recipe, "base:alloy_upgrade_template", "", &gear),
        Err(SmithingError::EmptyRecipeField)
    );
}

#[test]
fn standard_dye_palette_and_rgb_roundtrip() {
    assert_eq!(ARMOR_DYE_KEY, "armor.dye");
    assert_eq!(StandardDye::ALL.len(), 16);
    let mut slugs = HashSet::new();
    for dye in StandardDye::ALL {
        let slug = dye.slug();
        assert!(slugs.insert(slug), "duplicate dye slug: {slug}");
        assert_eq!(StandardDye::from_slug(slug), Some(dye));
        let c = dye.color();
        assert_eq!(RgbColor::from_u32(c.to_u32()), c);
        assert_eq!(RgbColor::from_bytes(c.to_bytes()), c);
    }
    assert_eq!(StandardDye::from_slug("unknown_dye"), None);
}

#[test]
fn armor_dye_mixing_zero_single_multi_and_wash_rules() {
    let red = StandardDye::Red.color();
    let blue = StandardDye::Blue.color();
    let white = RgbColor::new(255, 255, 255);
    let black = RgbColor::new(0, 0, 0);

    // 零染料返回原色
    assert_eq!(mix_armor_dye(None, &[]), None);
    assert_eq!(mix_armor_dye(Some(red), &[]), Some(red));
    assert_eq!(mix_standard_dyes(Some(blue), &[]), Some(blue));

    // 单次染色无底色直接取染料色
    assert_eq!(mix_standard_dyes(None, &[StandardDye::Red]), Some(red));

    // 黑白等权混合 -> 四舍五入为 (128, 128, 128)
    assert_eq!(
        mix_armor_dye(Some(black), &[white]),
        Some(RgbColor::new(128, 128, 128))
    );

    // 多次叠加确定性一致
    let step1 = mix_standard_dyes(None, &[StandardDye::Red, StandardDye::Blue]);
    let step2 = mix_standard_dyes(step1, &[StandardDye::Yellow]);
    let step1_again = mix_standard_dyes(None, &[StandardDye::Red, StandardDye::Blue]);
    let step2_again = mix_standard_dyes(step1_again, &[StandardDye::Yellow]);
    assert_eq!(step2, step2_again);
    assert!(step2.is_some());

    // 大量同色染料不溢出
    let many_whites = vec![white; 10_000];
    assert_eq!(mix_armor_dye(None, &many_whites), Some(white));

    // 炼药锅洗回原色及重复清洗防护
    let (washed, level, ok) = wash_armor_dye(step2, 3);
    assert!(ok);
    assert_eq!(washed, None);
    assert_eq!(level, 2);

    // 重复清洗未染色护甲不扣水位
    let (washed2, level2, ok2) = wash_armor_dye(washed, level);
    assert!(!ok2);
    assert_eq!(washed2, None);
    assert_eq!(level2, 2);

    // 空炼药锅无法清洗
    let (washed3, level3, ok3) = wash_armor_dye(Some(red), 0);
    assert!(!ok3);
    assert_eq!(washed3, Some(red));
    assert_eq!(level3, 0);
}
