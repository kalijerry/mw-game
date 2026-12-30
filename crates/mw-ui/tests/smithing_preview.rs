//! 锻造台槽位输入、规则结果与执行结果的一致性。

use mw_items::{
    execute_smithing_with_mode, ArmorTrim, GearSnapshot, SmithingInput, SmithingOperation,
    SmithingReject, SmithingSlotConsume, TrimMaterial, TrimPattern, UpgradeRecipe,
};
use mw_ui::craft_station_view::{
    SmithingPreviewReject, SmithingSlotKind, SmithingStationState, StationSlotEntry,
};

const UPGRADE: UpgradeRecipe<'static> = UpgradeRecipe {
    template_id: "base:alloy_upgrade_template",
    base_item_key: "base:deepcrystal_chestplate",
    catalyst_key: "base:pyro_alloy_ingot",
    output_item_key: "base:pyro_alloy_chestplate",
    output_max_durability: 1000,
};

fn armor() -> GearSnapshot {
    GearSnapshot {
        item_key: UPGRADE.base_item_key.into(),
        damage_taken: 120,
        max_durability: 500,
        custom_name: Some("守望胸甲".into()),
        inscriptions: vec![("protection".into(), 4)],
        trim: None,
    }
}

fn station(gear: &GearSnapshot, template: &str, material: &str) -> SmithingStationState {
    let mut state = SmithingStationState::default();
    let mut entry = StationSlotEntry::new(gear.item_key.as_str(), 1, "深晶胸甲");
    entry.durability_pct = Some(10);
    entry.affix_count = 8;
    state.put(SmithingSlotKind::Gear, entry).unwrap();
    state
        .put(
            SmithingSlotKind::Template,
            StationSlotEntry::new(template, 3, "模板"),
        )
        .unwrap();
    state
        .put(
            SmithingSlotKind::Material,
            StationSlotEntry::new(material, 5, "材料"),
        )
        .unwrap();
    state
}

#[test]
fn upgrade_uses_slot_material_and_real_gear_properties() {
    let mut gear = armor();
    gear.trim = Some(ArmorTrim::new(TrimPattern::Spire, TrimMaterial::Verdigris));
    let recipes = [UPGRADE];
    let mut state = station(&gear, UPGRADE.template_id, "base:copper_ingot");
    assert_eq!(
        state.preview_with_rules(Some(&gear), true, &recipes),
        Err(SmithingPreviewReject::Rule(
            SmithingReject::NoMatchingRecipe
        ))
    );

    state
        .put(
            SmithingSlotKind::Material,
            StationSlotEntry::new(UPGRADE.catalyst_key, 5, "材料"),
        )
        .unwrap();
    let before = state.clone();
    let preview = state
        .preview_with_rules(Some(&gear), true, &recipes)
        .unwrap();
    let input = SmithingInput {
        template_id: Some(UPGRADE.template_id),
        template_count: 3,
        gear: Some(&gear),
        gear_count: 1,
        gear_is_trimmable: true,
        material_key: Some(UPGRADE.catalyst_key),
        material_count: 5,
    };
    let (executed, remaining) =
        execute_smithing_with_mode(SmithingOperation::Upgrade, &input, &recipes).unwrap();
    assert_eq!(preview, executed);
    assert_eq!(remaining, [2, 0, 4]);
    assert_eq!(preview.consumed, SmithingSlotConsume::ONE_EACH);
    assert_eq!(preview.output.item_key, UPGRADE.output_item_key);
    assert_eq!(preview.output.max_durability, 1000);
    assert_eq!(preview.output.damage_taken, 240);
    assert_eq!(preview.output.custom_name, gear.custom_name);
    assert_eq!(preview.output.inscriptions, gear.inscriptions);
    assert_eq!(preview.output.trim, gear.trim);
    assert_eq!(state, before);
}

#[test]
fn trim_mode_previews_the_real_material_and_exposes_rule_rejections() {
    let mut gear = armor();
    let template = "base:trim_template_spire";
    let material = "base:trim_material_verdigris";
    let recipes = [UPGRADE];
    let mut state = station(&gear, template, material);
    assert_eq!(
        state.preview_with_rules(Some(&gear), true, &recipes),
        Err(SmithingPreviewReject::Rule(
            SmithingReject::NoMatchingRecipe
        ))
    );

    state.toggle_mode();
    assert_eq!(
        state.preview_with_rules(Some(&gear), false, &recipes),
        Err(SmithingPreviewReject::Rule(SmithingReject::NotTrimmable))
    );
    let result = state
        .preview_with_rules(Some(&gear), true, &recipes)
        .unwrap();
    let input = SmithingInput {
        template_id: Some(template),
        template_count: 3,
        gear: Some(&gear),
        gear_count: 1,
        gear_is_trimmable: true,
        material_key: Some(material),
        material_count: 5,
    };
    let (executed, _) =
        execute_smithing_with_mode(SmithingOperation::Trim, &input, &recipes).unwrap();
    assert_eq!(result, executed);
    assert_eq!(
        result.applied_trim,
        Some(ArmorTrim::new(TrimPattern::Spire, TrimMaterial::Verdigris))
    );
    assert_eq!(result.output.damage_taken, gear.damage_taken);
    assert_eq!(result.output.custom_name, gear.custom_name);
    assert_eq!(result.output.inscriptions, gear.inscriptions);

    gear = result.output;
    assert_eq!(
        state.preview_with_rules(Some(&gear), true, &recipes),
        Err(SmithingPreviewReject::Rule(SmithingReject::IdenticalTrim))
    );
    state
        .put(
            SmithingSlotKind::Material,
            StationSlotEntry::new(UPGRADE.catalyst_key, 5, "材料"),
        )
        .unwrap();
    let rejection = SmithingReject::InvalidTrimMaterial(UPGRADE.catalyst_key.into());
    assert_eq!(
        state.preview_with_rules(Some(&gear), true, &recipes),
        Err(SmithingPreviewReject::Rule(rejection))
    );
}

#[test]
fn preview_requires_the_current_gear_slot_and_its_snapshot() {
    let gear = armor();
    let recipes = [UPGRADE];
    let mut state = station(&gear, UPGRADE.template_id, UPGRADE.catalyst_key);
    assert_eq!(
        state.preview_with_rules(None, true, &recipes),
        Err(SmithingPreviewReject::MissingGearSnapshot)
    );
    let other_gear = GearSnapshot {
        item_key: "base:deepcrystal_pickaxe".into(),
        ..gear.clone()
    };
    assert_eq!(
        state.preview_with_rules(Some(&other_gear), false, &recipes),
        Err(SmithingPreviewReject::GearSnapshotMismatch)
    );
    state.take(SmithingSlotKind::Gear).unwrap();
    assert_eq!(
        state.preview_with_rules(Some(&gear), true, &recipes),
        Err(SmithingPreviewReject::Rule(SmithingReject::MissingGear))
    );
}

#[test]
fn rule_preview_rejections_use_the_active_ui_language() {
    use mw_ui::i18n::{build_localizer, with_override};

    let gear = armor();
    let mut state = station(
        &gear,
        "base:trim_template_spire",
        "base:trim_material_verdigris",
    );
    state.toggle_mode();

    let unavailable = state.preview_with_rules(None, true, &[]).unwrap_err();
    assert_eq!(unavailable, SmithingPreviewReject::MissingGearSnapshot);
    let not_trimmable = state
        .preview_with_rules(Some(&gear), false, &[])
        .unwrap_err();
    assert_eq!(
        not_trimmable,
        SmithingPreviewReject::Rule(SmithingReject::NotTrimmable)
    );

    with_override(build_localizer("zh_cn", &[]), || {
        assert_eq!(unavailable.hint(), "暂时无法读取槽内装备，稍后重试");
        assert_eq!(not_trimmable.hint(), "这件装备无法添加纹饰");
    });
    with_override(build_localizer("en_us", &[]), || {
        assert_eq!(
            unavailable.hint(),
            "Gear details are unavailable. Try again shortly."
        );
        assert_eq!(not_trimmable.hint(), "This gear cannot be trimmed.");
    });
}

#[test]
fn runtime_gear_preview_reads_the_current_stack_and_rejects_unreadable_data() {
    use mw_items::enchant::{EnchantData, EnchantEntry, ENCH_VERSION};
    use mw_items::{ItemStack, ARMOR_TRIM_KEY, ARMOR_WEAR_KEY, ENCH_DATA_KEY};

    let (items, _) = mw_sandbox::builtin().unwrap();
    let item = items.id("iron_chestplate").unwrap();
    let stack = items.damage_armor(ItemStack::new(item, 1), 60).unwrap();
    let enchant = EnchantData {
        entries: vec![EnchantEntry::new("fire_ward", 3)],
        ..EnchantData::default()
    };
    let stack = items.with_enchant(stack, Some(&enchant)).unwrap();
    let trim = ArmorTrim::new(TrimPattern::Spire, TrimMaterial::Verdigris);
    let stack = items.with_entry(stack, ARMOR_TRIM_KEY, Some(trim.to_bytes()));

    let gear = GearSnapshot {
        item_key: "base:iron_chestplate".into(),
        ..armor()
    };
    let mut state = station(
        &gear,
        "base:trim_template_spire",
        "base:trim_material_verdigris",
    );
    state.toggle_mode();
    let name = Some("守望胸甲");
    assert_eq!(
        state.preview_with_gear_stack(&items, Some(stack), name, &[]),
        Err(SmithingPreviewReject::Rule(SmithingReject::IdenticalTrim))
    );

    state
        .put(
            SmithingSlotKind::Material,
            StationSlotEntry::new("base:trim_material_ferrite", 5, "色材"),
        )
        .unwrap();
    let result = state
        .preview_with_gear_stack(&items, Some(stack), name, &[])
        .unwrap();
    assert_eq!(result.output.damage_taken, 60);
    assert_eq!(result.output.max_durability, 260);
    assert_eq!(result.output.custom_name.as_deref(), name);
    assert_eq!(
        result.output.inscriptions,
        vec![(String::from("fire_ward"), 3)]
    );
    assert_eq!(
        result.output.trim,
        Some(ArmorTrim::new(TrimPattern::Spire, TrimMaterial::Ferrite))
    );

    for invalid in [
        items.with_entry(stack, ARMOR_WEAR_KEY, Some(vec![60])),
        items.with_entry(stack, ENCH_DATA_KEY, Some(vec![ENCH_VERSION + 1, 0])),
    ] {
        assert_eq!(
            state.preview_with_gear_stack(&items, Some(invalid), name, &[]),
            Err(SmithingPreviewReject::MissingGearSnapshot)
        );
    }
}
