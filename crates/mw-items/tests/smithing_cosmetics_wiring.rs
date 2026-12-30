//! 锻造台升阶、盔甲纹饰模板、自由 RGB 染色与四槽外观紧凑编解码跨模块串联集成测试。

use mw_items::armor::{ArmorSlot, ARMOR_KINDS};
use mw_items::armor_cosmetics::{
    default_duplicate_recipe, duplicate_trim_template, template_backing_block, ArmorCosmeticSet,
    ArmorCosmeticsError, ArmorSlotCosmetics, ARMOR_COSMETICS_MAX_BYTES,
    TEMPLATE_DUPLICATE_CATALYST_COUNT, TEMPLATE_DUPLICATE_CATALYST_KEY,
};
use mw_items::armor_dye::{
    mix_armor_dye, mix_standard_dyes, wash_armor_dye, RgbColor, StandardDye,
};
use mw_items::{
    execute_smithing, execute_smithing_with_mode, parse_trim_material_item_key,
    parse_trim_template_item_key, preview_smithing, trim_material_item_key, trim_template_item_key,
    ArmorTrim, GearSnapshot, SmithingError, SmithingInput, SmithingOperation, SmithingReject,
    SmithingSlotConsume, TrimMaterial, TrimPattern, UpgradeRecipe,
};

const UPGRADE_TEMPLATE: &str = "base:alloy_upgrade_template";
const UPGRADE_CATALYST: &str = "base:pyro_alloy_ingot";

fn upgrade_recipes() -> [UpgradeRecipe<'static>; 4] {
    let mk = |base, out, dur| UpgradeRecipe {
        template_id: UPGRADE_TEMPLATE,
        base_item_key: base,
        catalyst_key: UPGRADE_CATALYST,
        output_item_key: out,
        output_max_durability: dur,
    };
    [
        mk("base:deepcrystal_helm", "base:pyro_alloy_helm", 440),
        mk(
            "base:deepcrystal_chestplate",
            "base:pyro_alloy_chestplate",
            640,
        ),
        mk("base:deepcrystal_leggings", "base:pyro_alloy_leggings", 600),
        mk("base:deepcrystal_boots", "base:pyro_alloy_boots", 520),
    ]
}

fn sample_gear(item_key: &str, damage: u32, max_dur: u32, name: &str) -> GearSnapshot {
    GearSnapshot {
        item_key: item_key.to_owned(),
        damage_taken: damage,
        max_durability: max_dur,
        custom_name: Some(name.to_owned()),
        inscriptions: vec![("protection".to_owned(), 3), ("unbreaking".to_owned(), 2)],
        trim: None,
    }
}

#[test]
fn upgrade_duplicate_trim_dye_wash_and_codec_roundtrip() {
    let recipes = upgrade_recipes();
    let base_set = [
        sample_gear("base:deepcrystal_helm", 40, 220, "朔风头盔"),
        sample_gear("base:deepcrystal_chestplate", 80, 320, "朔风胸甲"),
        sample_gear("base:deepcrystal_leggings", 60, 300, "朔风护腿"),
        sample_gear("base:deepcrystal_boots", 52, 260, "朔风战靴"),
    ];
    let mut upgraded = Vec::with_capacity(4);
    for (i, gear) in base_set.iter().enumerate() {
        let input = SmithingInput {
            template_id: Some(UPGRADE_TEMPLATE),
            template_count: 4 - i as u32,
            gear: Some(gear),
            gear_count: 1,
            gear_is_trimmable: true,
            material_key: Some(UPGRADE_CATALYST),
            material_count: 6,
        };
        let (res, rem) = execute_smithing(&input, &recipes).expect("upgrade should succeed");
        assert_eq!(res.operation, SmithingOperation::Upgrade);
        assert_eq!(res.consumed, SmithingSlotConsume::ONE_EACH);
        assert_eq!(res.applied_trim, None);
        assert_eq!(rem, [3 - i as u32, 0, 5]);
        assert_eq!(res.output.custom_name, gear.custom_name);
        assert_eq!(res.output.inscriptions, gear.inscriptions);
        upgraded.push(res.output);
    }
    let damages: Vec<u32> = upgraded.iter().map(|g| g.damage_taken).collect();
    assert_eq!(damages, vec![80, 160, 120, 104]);

    let dup_out = duplicate_trim_template(
        &default_duplicate_recipe(TrimPattern::Bastion),
        TrimPattern::Bastion,
        TEMPLATE_DUPLICATE_CATALYST_KEY,
        TEMPLATE_DUPLICATE_CATALYST_COUNT,
        template_backing_block(TrimPattern::Bastion),
    )
    .expect("template duplication should succeed");
    assert_eq!(dup_out.count, 2);
    let tpl_bastion = trim_template_item_key(dup_out.pattern);
    assert_eq!(
        parse_trim_template_item_key(&tpl_bastion),
        Some(TrimPattern::Bastion)
    );
    let specs = [
        (tpl_bastion.as_str(), TrimMaterial::SunGold),
        (tpl_bastion.as_str(), TrimMaterial::Azureite),
        ("base:trim_template_circuit", TrimMaterial::Verdigris),
        ("base:trim_template_aegis", TrimMaterial::ResinAmber),
    ];
    let dyes = [
        mix_standard_dyes(None, &[StandardDye::Red, StandardDye::Yellow]).unwrap(),
        mix_armor_dye(
            Some(StandardDye::Cyan.color()),
            &[RgbColor::new(0x10, 0x20, 0x30)],
        )
        .unwrap(),
        RgbColor::new(0x22, 0xAA, 0x66),
        StandardDye::Blue.color(),
    ];

    let mut cosmetics = ArmorCosmeticSet::empty();
    for i in 0..ARMOR_KINDS.len() {
        let mat_key = trim_material_item_key(specs[i].1);
        assert_eq!(parse_trim_material_item_key(&mat_key), Some(specs[i].1));
        let input = SmithingInput {
            template_id: Some(specs[i].0),
            template_count: if i < 2 { u32::from(dup_out.count) } else { 1 },
            gear: Some(&upgraded[i]),
            gear_count: 1,
            gear_is_trimmable: true,
            material_key: Some(&mat_key),
            material_count: 2,
        };
        let (trimmed, rem) = if i < 2 {
            execute_smithing(&input, &recipes).expect("trim should succeed")
        } else {
            execute_smithing_with_mode(SmithingOperation::Trim, &input, &recipes)
                .expect("explicit trim should succeed")
        };
        assert_eq!(trimmed.operation, SmithingOperation::Trim);
        assert_eq!(rem[1], 0);
        let applied = trimmed.applied_trim.expect("trim result must carry trim");
        assert_eq!(trimmed.output.trim, Some(applied));
        assert_eq!(trimmed.output.damage_taken, upgraded[i].damage_taken);
        assert_eq!(ArmorTrim::from_bytes(&applied.to_bytes()), Ok(applied));
        assert_eq!(RgbColor::from_bytes(dyes[i].to_bytes()), dyes[i]);
        cosmetics.set(
            ARMOR_KINDS[i],
            ArmorSlotCosmetics {
                trim: Some(applied),
                dye: Some(dyes[i]),
            },
        );
    }

    let encoded = cosmetics.encode_compact();
    assert_eq!(encoded.len(), ARMOR_COSMETICS_MAX_BYTES);
    let decoded = ArmorCosmeticSet::decode_compact(&encoded).expect("roundtrip must succeed");
    assert_eq!(decoded, cosmetics);
    for (i, s) in decoded.render_summary().iter().enumerate() {
        assert_eq!(s.slot, ARMOR_KINDS[i]);
        assert!(s.has_cosmetics);
        assert_eq!(s.dye_rgb, Some(dyes[i].to_bytes()));
        assert_eq!(s.trim_material, Some(specs[i].1));
        assert_eq!(s.trim_rgb, Some(specs[i].1.palette_rgb()));
    }

    let (washed, water_left, ok) = wash_armor_dye(decoded.get(ArmorSlot::Head).dye, 2);
    assert!(ok && washed.is_none() && water_left == 1);
    let mut updated = decoded;
    updated.set_dye(ArmorSlot::Head, washed);
    let head = ArmorCosmeticSet::decode_compact(&updated.encode_compact())
        .unwrap()
        .render_summary()[0];
    assert!(head.has_cosmetics && head.dye_rgb.is_none());
    assert_eq!(head.trim_pattern, Some(TrimPattern::Bastion));
}

#[test]
fn trim_before_upgrade_preserves_trim_and_rejects_identical_retrim() {
    let recipes = upgrade_recipes();
    let chest = sample_gear("base:deepcrystal_chestplate", 100, 320, "守望胸甲");
    let tpl_spire = trim_template_item_key(TrimPattern::Spire);
    let mat_crystal = trim_material_item_key(TrimMaterial::AetherCrystal);
    let trim_input = SmithingInput {
        template_id: Some(&tpl_spire),
        template_count: 2,
        gear: Some(&chest),
        gear_count: 1,
        gear_is_trimmable: true,
        material_key: Some(&mat_crystal),
        material_count: 2,
    };
    let preview = preview_smithing(&trim_input, &recipes).expect("preview trim should pass");
    let (trimmed, rem) = execute_smithing(&trim_input, &recipes).unwrap();
    assert_eq!(preview, trimmed);
    assert_eq!(rem, [1, 0, 1]);

    let dup_in = SmithingInput {
        gear: Some(&trimmed.output),
        ..trim_input.clone()
    };
    assert_eq!(
        preview_smithing(&dup_in, &recipes),
        Err(SmithingReject::IdenticalTrim)
    );
    let non_trim = SmithingInput {
        gear_is_trimmable: false,
        ..trim_input
    };
    assert_eq!(
        preview_smithing(&non_trim, &recipes),
        Err(SmithingReject::NotTrimmable)
    );

    let up_in = SmithingInput {
        template_id: Some(UPGRADE_TEMPLATE),
        template_count: 1,
        gear: Some(&trimmed.output),
        gear_count: 1,
        gear_is_trimmable: true,
        material_key: Some(UPGRADE_CATALYST),
        material_count: 1,
    };
    let (upgraded, _) =
        execute_smithing_with_mode(SmithingOperation::Upgrade, &up_in, &recipes).unwrap();
    assert_eq!(upgraded.applied_trim, None);
    assert_eq!(upgraded.output.trim, trimmed.applied_trim);
    assert_eq!(upgraded.output.damage_taken, 200);
    assert_eq!(upgraded.output.custom_name, chest.custom_name);

    let tpl_summit = trim_template_item_key(TrimPattern::Summit);
    let mat_copper = trim_material_item_key(TrimMaterial::CopperIngot);
    let retrim_in = SmithingInput {
        template_id: Some(&tpl_summit),
        gear: Some(&upgraded.output),
        material_key: Some(&mat_copper),
        ..up_in
    };
    let new_trim = execute_smithing(&retrim_in, &recipes)
        .unwrap()
        .0
        .applied_trim
        .unwrap();
    assert_eq!(
        new_trim,
        ArmorTrim::new(TrimPattern::Summit, TrimMaterial::CopperIngot)
    );
    assert_eq!(ArmorTrim::decode(&new_trim.encode()), Ok(new_trim));
}

#[test]
fn corrupted_compact_and_trim_text_payloads_are_rejected() {
    let mut full = ArmorCosmeticSet::empty();
    for (i, &slot) in ARMOR_KINDS.iter().enumerate() {
        full.set(
            slot,
            ArmorSlotCosmetics {
                trim: Some(ArmorTrim::new(TrimPattern::ALL[i], TrimMaterial::ALL[i])),
                dye: Some(RgbColor::new(i as u8 * 40, 128, 255 - i as u8 * 20)),
            },
        );
    }
    let valid = full.encode_compact();
    assert_eq!(valid.len(), ARMOR_COSMETICS_MAX_BYTES);
    let dec = ArmorCosmeticSet::decode_compact;
    assert_eq!(
        dec(&valid[..valid.len() - 1]),
        Err(ArmorCosmeticsError::Truncated)
    );
    let mut extra = valid.clone();
    extra.push(0x00);
    assert_eq!(dec(&extra), Err(ArmorCosmeticsError::TrailingBytes));
    for bad_ver in [0u8, 255u8] {
        let mut bad = valid.clone();
        bad[0] = bad_ver;
        assert_eq!(
            dec(&bad),
            Err(ArmorCosmeticsError::UnsupportedVersion(bad_ver))
        );
    }
    for (idx, err) in [
        (12, ArmorCosmeticsError::UnknownPatternIndex(255)),
        (13, ArmorCosmeticsError::UnknownMaterialIndex(255)),
    ] {
        let mut bad = valid.clone();
        bad[idx] = 255;
        assert_eq!(dec(&bad), Err(err));
    }
    for (raw, err) in [
        ("", SmithingError::InvalidTrimFormat),
        (":sun_gold", SmithingError::UnknownPattern(String::new())),
        ("bastion:", SmithingError::UnknownMaterial(String::new())),
        (
            "Bastion:sun_gold",
            SmithingError::UnknownPattern("Bastion".to_owned()),
        ),
    ] {
        assert_eq!(ArmorTrim::decode(raw), Err(err));
    }
    assert_eq!(
        ArmorTrim::from_bytes(&[0xC3, 0x28]),
        Err(SmithingError::InvalidTrimFormat)
    );
}
