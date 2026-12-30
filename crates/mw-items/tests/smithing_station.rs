//! 锻造台执行与结果预览纯规则引擎集成测试（无需跑测试，供 PR 检查验证）。

use mw_items::{
    apply_armor_trim, execute_smithing, execute_smithing_with_mode, parse_trim_material_item_key,
    parse_trim_template_item_key, preview_smithing, preview_smithing_with_mode,
    trim_material_item_key, trim_template_item_key, ArmorTrim, GearSnapshot, SmithingError,
    SmithingInput, SmithingOperation, SmithingReject, SmithingSlotConsume, TrimMaterial,
    TrimPattern, UpgradeRecipe, TRIM_MATERIAL_PREFIX, TRIM_TEMPLATE_PREFIX,
};

fn sample_upgrade_recipes() -> Vec<UpgradeRecipe<'static>> {
    vec![UpgradeRecipe {
        template_id: "base:alloy_upgrade_template",
        base_item_key: "base:deepcrystal_pickaxe",
        catalyst_key: "base:pyro_alloy_ingot",
        output_item_key: "base:pyro_alloy_pickaxe",
        output_max_durability: 2000,
    }]
}

fn sample_armor() -> GearSnapshot {
    GearSnapshot {
        item_key: "base:deepcrystal_chestplate".to_owned(),
        damage_taken: 120,
        max_durability: 500,
        custom_name: Some("守望胸甲".to_owned()),
        inscriptions: vec![("protection".to_owned(), 4), ("unbreaking".to_owned(), 3)],
        trim: None,
    }
}

#[test]
fn trim_item_key_roundtrip_all_patterns_and_materials() {
    assert_eq!(TRIM_TEMPLATE_PREFIX, "base:trim_template_");
    assert_eq!(TRIM_MATERIAL_PREFIX, "base:trim_material_");

    for pattern in TrimPattern::ALL {
        let key = trim_template_item_key(pattern);
        assert_eq!(parse_trim_template_item_key(&key), Some(pattern));
    }
    assert_eq!(parse_trim_template_item_key("base:other_bastion"), None);
    assert_eq!(
        parse_trim_template_item_key("base:trim_template_unknown"),
        None
    );

    for material in TrimMaterial::ALL {
        let key = trim_material_item_key(material);
        assert_eq!(parse_trim_material_item_key(&key), Some(material));
    }
    assert_eq!(parse_trim_material_item_key("base:other_sun_gold"), None);
    assert_eq!(
        parse_trim_material_item_key("base:trim_material_unknown"),
        None
    );
}

#[test]
fn preview_and_execute_reject_missing_and_empty_slots() {
    let armor = sample_armor();
    let recipes = sample_upgrade_recipes();

    let missing_tpl = SmithingInput {
        template_id: None,
        template_count: 1,
        gear: Some(&armor),
        gear_count: 1,
        gear_is_trimmable: true,
        material_key: Some("base:trim_material_sun_gold"),
        material_count: 1,
    };
    assert_eq!(
        preview_smithing(&missing_tpl, &recipes),
        Err(SmithingReject::MissingTemplate)
    );

    let missing_gear = SmithingInput {
        template_id: Some("base:trim_template_bastion"),
        gear: None,
        ..missing_tpl.clone()
    };
    assert_eq!(
        preview_smithing(&missing_gear, &recipes),
        Err(SmithingReject::MissingGear)
    );

    let missing_mat = SmithingInput {
        template_id: Some("base:trim_template_bastion"),
        material_key: None,
        ..missing_tpl.clone()
    };
    assert_eq!(
        preview_smithing(&missing_mat, &recipes),
        Err(SmithingReject::MissingMaterial)
    );

    for (tpl, g, m, expected) in [
        (0, 1, 1, SmithingReject::InsufficientTemplate),
        (1, 0, 1, SmithingReject::InsufficientGear),
        (1, 1, 0, SmithingReject::InsufficientMaterial),
    ] {
        let input = SmithingInput {
            template_id: Some("base:trim_template_bastion"),
            template_count: tpl,
            gear_count: g,
            material_count: m,
            ..missing_tpl.clone()
        };
        assert_eq!(execute_smithing(&input, &recipes), Err(expected));
    }
}

#[test]
fn upgrade_preview_and_execute_preserve_properties_and_consume_one_each() {
    let recipes = sample_upgrade_recipes();
    let trim = ArmorTrim::new(TrimPattern::Spire, TrimMaterial::Verdigris);
    let pickaxe = GearSnapshot {
        item_key: "base:deepcrystal_pickaxe".to_owned(),
        damage_taken: 250,
        max_durability: 1000,
        custom_name: Some("裂谷镐".to_owned()),
        inscriptions: vec![("efficiency".to_owned(), 5)],
        trim: Some(trim),
    };
    let input = SmithingInput {
        template_id: Some("base:alloy_upgrade_template"),
        template_count: 3,
        gear: Some(&pickaxe),
        gear_count: 1,
        gear_is_trimmable: false,
        material_key: Some("base:pyro_alloy_ingot"),
        material_count: 5,
    };

    let (result, remaining) =
        execute_smithing(&input, &recipes).expect("upgrade execution should succeed");
    assert_eq!(result.operation, SmithingOperation::Upgrade);
    assert_eq!(result.consumed, SmithingSlotConsume::ONE_EACH);
    assert_eq!(result.applied_trim, None);
    assert_eq!(remaining, [2, 0, 4]);
    assert_eq!(result.output.item_key, "base:pyro_alloy_pickaxe");
    assert_eq!(result.output.max_durability, 2000);
    assert_eq!(result.output.damage_taken, 500);
    assert_eq!(result.output.custom_name.as_deref(), Some("裂谷镐"));
    assert_eq!(result.output.inscriptions, pickaxe.inscriptions);
    assert_eq!(result.output.trim, Some(trim));
}

#[test]
fn trim_apply_replace_and_reject_rules() {
    let recipes = sample_upgrade_recipes();
    let armor = sample_armor();
    let first_trim = ArmorTrim::new(TrimPattern::Bastion, TrimMaterial::SunGold);

    let input = SmithingInput {
        template_id: Some("base:trim_template_bastion"),
        template_count: 2,
        gear: Some(&armor),
        gear_count: 1,
        gear_is_trimmable: true,
        material_key: Some("base:trim_material_sun_gold"),
        material_count: 4,
    };

    let (result, remaining) =
        execute_smithing(&input, &recipes).expect("trim execution should succeed");
    assert_eq!(result.operation, SmithingOperation::Trim);
    assert_eq!(result.consumed, SmithingSlotConsume::ONE_EACH);
    assert_eq!(result.applied_trim, Some(first_trim));
    assert_eq!(remaining, [1, 0, 3]);
    assert_eq!(result.output.damage_taken, armor.damage_taken);
    assert_eq!(result.output.max_durability, armor.max_durability);
    assert_eq!(result.output.custom_name, armor.custom_name);
    assert_eq!(result.output.inscriptions, armor.inscriptions);
    assert_eq!(result.output.trim, Some(first_trim));

    // 同纹饰同色材重复套用应被确定性拒绝
    assert_eq!(
        apply_armor_trim(
            &result.output,
            true,
            TrimPattern::Bastion,
            TrimMaterial::SunGold
        ),
        Err(SmithingReject::IdenticalTrim)
    );

    // 更换为不同色材应成功覆盖
    let replaced = apply_armor_trim(
        &result.output,
        true,
        TrimPattern::Bastion,
        TrimMaterial::Azureite,
    )
    .expect("replacing trim with different material should succeed");
    assert_eq!(
        replaced.trim,
        Some(ArmorTrim::new(TrimPattern::Bastion, TrimMaterial::Azureite))
    );

    // 非护甲不可套用纹饰
    assert_eq!(
        apply_armor_trim(&armor, false, TrimPattern::Dune, TrimMaterial::Quartzite),
        Err(SmithingReject::NotTrimmable)
    );
}

#[test]
fn explicit_mode_and_invalid_recipe_rejections() {
    let recipes = sample_upgrade_recipes();
    let armor = sample_armor();

    let bad_mat = SmithingInput {
        template_id: Some("base:trim_template_vault"),
        template_count: 1,
        gear: Some(&armor),
        gear_count: 1,
        gear_is_trimmable: true,
        material_key: Some("base:not_a_material"),
        material_count: 1,
    };
    assert_eq!(
        preview_smithing(&bad_mat, &recipes),
        Err(SmithingReject::InvalidTrimMaterial(
            "base:not_a_material".to_owned()
        ))
    );

    let bad_tpl = SmithingInput {
        template_id: Some("base:not_a_template"),
        material_key: Some("base:trim_material_sun_gold"),
        ..bad_mat.clone()
    };
    assert_eq!(
        preview_smithing(&bad_tpl, &recipes),
        Err(SmithingReject::InvalidTrimTemplate(
            "base:not_a_template".to_owned()
        ))
    );

    let unknown_pair = SmithingInput {
        template_id: Some("base:unknown_template"),
        material_key: Some("base:unknown_material"),
        ..bad_mat
    };
    assert_eq!(
        preview_smithing(&unknown_pair, &recipes),
        Err(SmithingReject::NoMatchingRecipe)
    );
    assert_eq!(
        preview_smithing_with_mode(SmithingOperation::Upgrade, &unknown_pair, &recipes),
        Err(SmithingReject::NoMatchingRecipe)
    );
    assert_eq!(
        execute_smithing_with_mode(SmithingOperation::Trim, &unknown_pair, &recipes),
        Err(SmithingReject::InvalidTrimTemplate(
            "base:unknown_template".to_owned()
        ))
    );

    let zero_dur_recipes = vec![UpgradeRecipe {
        template_id: "base:alloy_upgrade_template",
        base_item_key: "base:deepcrystal_chestplate",
        catalyst_key: "base:pyro_alloy_ingot",
        output_item_key: "base:pyro_alloy_chestplate",
        output_max_durability: 0,
    }];
    let zero_dur_input = SmithingInput {
        template_id: Some("base:alloy_upgrade_template"),
        material_key: Some("base:pyro_alloy_ingot"),
        gear: Some(&armor),
        gear_is_trimmable: true,
        template_count: 1,
        gear_count: 1,
        material_count: 1,
    };
    assert_eq!(
        preview_smithing_with_mode(
            SmithingOperation::Upgrade,
            &zero_dur_input,
            &zero_dur_recipes
        ),
        Err(SmithingReject::RuleError(
            SmithingError::ZeroOutputDurability
        ))
    );
}
