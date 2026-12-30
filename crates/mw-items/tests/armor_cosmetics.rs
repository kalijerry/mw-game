//! 纹饰模板工作台复制规则与四槽护甲外观紧凑编解码及渲染摘要确定性集成测试。

use mw_items::armor::{ArmorSlot, ARMOR_KINDS};
use mw_items::armor_cosmetics::{
    default_duplicate_recipe, duplicate_trim_template, template_backing_block, ArmorCosmeticSet,
    ArmorCosmeticsError, ArmorSlotCosmetics, TemplateDuplicateRecipe, ARMOR_COSMETICS_KEY,
    ARMOR_COSMETICS_MAX_BYTES, ARMOR_COSMETICS_VERSION, TEMPLATE_DUPLICATE_CATALYST_COUNT,
    TEMPLATE_DUPLICATE_CATALYST_KEY, TEMPLATE_DUPLICATE_OUTPUT_COUNT,
};
use mw_items::armor_dye::{mix_standard_dyes, RgbColor, StandardDye};
use mw_items::smithing_trim::{ArmorTrim, TrimMaterial, TrimPattern};

#[test]
fn duplicate_all_patterns_produces_two_templates() {
    assert_eq!(TEMPLATE_DUPLICATE_OUTPUT_COUNT, 2);
    assert_eq!(TEMPLATE_DUPLICATE_CATALYST_COUNT, 7);
    assert_eq!(ARMOR_COSMETICS_KEY, "armor.cosmetics");
    assert_eq!(ARMOR_COSMETICS_VERSION, 1);

    for &pattern in &TrimPattern::ALL {
        let recipe = default_duplicate_recipe(pattern);
        let backing = template_backing_block(pattern);
        assert!(!backing.is_empty());
        let out = duplicate_trim_template(
            &recipe,
            pattern,
            TEMPLATE_DUPLICATE_CATALYST_KEY,
            TEMPLATE_DUPLICATE_CATALYST_COUNT,
            backing,
        )
        .expect("default recipe should succeed");
        assert_eq!(out.pattern, pattern);
        assert_eq!(out.count, 2);
    }
}

#[test]
fn duplicate_rejects_invalid_recipes_and_inputs() {
    let recipe = default_duplicate_recipe(TrimPattern::Bastion);

    let empty_cat = TemplateDuplicateRecipe {
        catalyst_key: "",
        ..recipe
    };
    assert_eq!(
        duplicate_trim_template(&empty_cat, TrimPattern::Bastion, "", 7, "base:ash_slate"),
        Err(ArmorCosmeticsError::EmptyRecipeField)
    );

    let empty_back = TemplateDuplicateRecipe {
        backing_block_key: "",
        ..recipe
    };
    assert_eq!(
        duplicate_trim_template(
            &empty_back,
            TrimPattern::Bastion,
            TEMPLATE_DUPLICATE_CATALYST_KEY,
            7,
            ""
        ),
        Err(ArmorCosmeticsError::EmptyRecipeField)
    );

    let zero_count = TemplateDuplicateRecipe {
        catalyst_count: 0,
        ..recipe
    };
    assert_eq!(
        duplicate_trim_template(
            &zero_count,
            TrimPattern::Bastion,
            TEMPLATE_DUPLICATE_CATALYST_KEY,
            0,
            "base:ash_slate"
        ),
        Err(ArmorCosmeticsError::InvalidCatalystCount)
    );

    assert_eq!(
        duplicate_trim_template(
            &recipe,
            TrimPattern::Dune,
            TEMPLATE_DUPLICATE_CATALYST_KEY,
            7,
            "base:ash_slate"
        ),
        Err(ArmorCosmeticsError::TemplateMismatch)
    );
    assert_eq!(
        duplicate_trim_template(
            &recipe,
            TrimPattern::Bastion,
            "base:iron",
            7,
            "base:ash_slate"
        ),
        Err(ArmorCosmeticsError::CatalystMismatch)
    );
    assert_eq!(
        duplicate_trim_template(
            &recipe,
            TrimPattern::Bastion,
            TEMPLATE_DUPLICATE_CATALYST_KEY,
            6,
            "base:ash_slate"
        ),
        Err(ArmorCosmeticsError::CatalystCountMismatch(7, 6))
    );
    assert_eq!(
        duplicate_trim_template(
            &recipe,
            TrimPattern::Bastion,
            TEMPLATE_DUPLICATE_CATALYST_KEY,
            7,
            "base:cobble_stone"
        ),
        Err(ArmorCosmeticsError::BackingMismatch)
    );
}

#[test]
fn compact_codec_round_trip_empty_partial_and_full() {
    let empty = ArmorCosmeticSet::empty();
    assert!(empty.is_empty());
    let empty_bytes = empty.encode_compact();
    assert_eq!(empty_bytes, vec![ARMOR_COSMETICS_VERSION, 0]);
    assert_eq!(ArmorCosmeticSet::decode_compact(&empty_bytes), Ok(empty));

    let mut partial = ArmorCosmeticSet::empty();
    partial.set_trim(
        ArmorSlot::Head,
        Some(ArmorTrim::new(TrimPattern::Ward, TrimMaterial::Azureite)),
    );
    partial.set_dye(ArmorSlot::Legs, Some(RgbColor::new(0x12, 0xAB, 0xCD)));
    assert!(!partial.is_empty());
    let partial_bytes = partial.encode_compact();
    assert_eq!(partial_bytes.len(), 2 + 2 + 3);
    assert_eq!(
        ArmorCosmeticSet::decode_compact(&partial_bytes),
        Ok(partial)
    );

    let mut full = ArmorCosmeticSet::empty();
    let mixed = mix_standard_dyes(None, &[StandardDye::Cyan, StandardDye::Yellow]).unwrap();
    full.set(
        ArmorSlot::Head,
        ArmorSlotCosmetics {
            trim: Some(ArmorTrim::new(TrimPattern::Bastion, TrimMaterial::SunGold)),
            dye: Some(StandardDye::Red.color()),
        },
    );
    full.set(
        ArmorSlot::Chest,
        ArmorSlotCosmetics {
            trim: Some(ArmorTrim::new(TrimPattern::Vault, TrimMaterial::PyroAlloy)),
            dye: Some(mixed),
        },
    );
    full.set(
        ArmorSlot::Legs,
        ArmorSlotCosmetics {
            trim: Some(ArmorTrim::new(
                TrimPattern::Circuit,
                TrimMaterial::Verdigris,
            )),
            dye: Some(RgbColor::new(0, 128, 255)),
        },
    );
    full.set(
        ArmorSlot::Boots,
        ArmorSlotCosmetics {
            trim: Some(ArmorTrim::new(TrimPattern::Aegis, TrimMaterial::ResinAmber)),
            dye: Some(StandardDye::Black.color()),
        },
    );

    let full_bytes = full.encode_compact();
    assert_eq!(full_bytes.len(), ARMOR_COSMETICS_MAX_BYTES);
    assert_eq!(ArmorCosmeticSet::decode_compact(&full_bytes), Ok(full));
    assert_eq!(
        full.get(ArmorSlot::Head).trim.unwrap().pattern,
        TrimPattern::Bastion
    );
    assert_eq!(
        full.get(ArmorSlot::Boots).dye,
        Some(StandardDye::Black.color())
    );
}

#[test]
fn compact_codec_covers_all_patterns_and_materials() {
    for (i, &pattern) in TrimPattern::ALL.iter().enumerate() {
        let material = TrimMaterial::ALL[i % TrimMaterial::ALL.len()];
        let mut set = ArmorCosmeticSet::empty();
        set.set_trim(ArmorSlot::Chest, Some(ArmorTrim::new(pattern, material)));
        let encoded = set.encode_compact();
        assert_eq!(ArmorCosmeticSet::decode_compact(&encoded), Ok(set));
    }
    for &material in &TrimMaterial::ALL {
        let mut set = ArmorCosmeticSet::empty();
        set.set_trim(
            ArmorSlot::Boots,
            Some(ArmorTrim::new(TrimPattern::Aegis, material)),
        );
        let encoded = set.encode_compact();
        assert_eq!(ArmorCosmeticSet::decode_compact(&encoded), Ok(set));
    }
}

#[test]
fn compact_codec_rejects_malformed_payloads() {
    assert_eq!(
        ArmorCosmeticSet::decode_compact(&[]),
        Err(ArmorCosmeticsError::Truncated)
    );
    assert_eq!(
        ArmorCosmeticSet::decode_compact(&[ARMOR_COSMETICS_VERSION]),
        Err(ArmorCosmeticsError::Truncated)
    );
    assert_eq!(
        ArmorCosmeticSet::decode_compact(&[ARMOR_COSMETICS_VERSION + 1, 0]),
        Err(ArmorCosmeticsError::UnsupportedVersion(
            ARMOR_COSMETICS_VERSION + 1
        ))
    );
    assert_eq!(
        ArmorCosmeticSet::decode_compact(&[ARMOR_COSMETICS_VERSION, 0, 0xFF]),
        Err(ArmorCosmeticsError::TrailingBytes)
    );
    // 声明头盔有纹饰但缺少 2 字节下标
    assert_eq!(
        ArmorCosmeticSet::decode_compact(&[ARMOR_COSMETICS_VERSION, 0b0000_0001, 0]),
        Err(ArmorCosmeticsError::Truncated)
    );
    // 声明头盔有染色但缺少 3 字节 RGB
    assert_eq!(
        ArmorCosmeticSet::decode_compact(&[ARMOR_COSMETICS_VERSION, 0b0000_0010, 1, 2]),
        Err(ArmorCosmeticsError::Truncated)
    );
    let bad_pat = TrimPattern::ALL.len() as u8;
    assert_eq!(
        ArmorCosmeticSet::decode_compact(&[ARMOR_COSMETICS_VERSION, 0b0000_0001, bad_pat, 0]),
        Err(ArmorCosmeticsError::UnknownPatternIndex(bad_pat))
    );
    let bad_mat = TrimMaterial::ALL.len() as u8;
    assert_eq!(
        ArmorCosmeticSet::decode_compact(&[ARMOR_COSMETICS_VERSION, 0b0000_0001, 0, bad_mat]),
        Err(ArmorCosmeticsError::UnknownMaterialIndex(bad_mat))
    );
}

#[test]
fn render_summary_matches_slot_order_and_palettes() {
    let mut set = ArmorCosmeticSet::empty();
    let head_trim = ArmorTrim::new(TrimPattern::Spire, TrimMaterial::AetherCrystal);
    let chest_dye = RgbColor::new(0x40, 0x80, 0xC0);
    set.set_trim(ArmorSlot::Head, Some(head_trim));
    set.set_dye(ArmorSlot::Chest, Some(chest_dye));

    let summary = set.render_summary();
    for (i, &slot) in ARMOR_KINDS.iter().enumerate() {
        assert_eq!(summary[i].slot, slot);
    }

    assert!(summary[0].has_cosmetics);
    assert_eq!(summary[0].dye_rgb, None);
    assert_eq!(summary[0].trim_pattern, Some(TrimPattern::Spire));
    assert_eq!(summary[0].trim_material, Some(TrimMaterial::AetherCrystal));
    assert_eq!(
        summary[0].trim_rgb,
        Some(TrimMaterial::AetherCrystal.palette_rgb())
    );

    assert!(summary[1].has_cosmetics);
    assert_eq!(summary[1].dye_rgb, Some([0x40, 0x80, 0xC0]));
    assert_eq!(summary[1].trim_pattern, None);
    assert_eq!(summary[1].trim_material, None);
    assert_eq!(summary[1].trim_rgb, None);

    assert!(!summary[2].has_cosmetics);
    assert!(!summary[3].has_cosmetics);
}
