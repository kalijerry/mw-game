//! 切石机规则表与织布机 6 层旗帜纹章编解码的确定性回归测试。

use std::collections::BTreeSet;

use mw_sandbox::building_palette::DyeColor;
use mw_sandbox::loom_banner::{
    BannerDesign, BannerError, BannerLayer, BannerPattern, PatternTier, BANNER_CODEC_VERSION,
    MAX_BANNER_LAYERS,
};
use mw_sandbox::stonecutter::{
    cut_batch, find_recipe, is_excluded_input, recipe_for_family, recipes_for_input, CutError,
    CutFamily, CutShape, CUT_RECIPES,
};

#[test]
fn stonecutter_covers_all_families_and_ratios() {
    assert_eq!(
        CUT_RECIPES.len(),
        CutFamily::ALL.len() * CutShape::ALL.len()
    );
    let mut pairs = BTreeSet::new();
    for family in CutFamily::ALL {
        assert_eq!(CutFamily::from_slug(family.slug()), Some(family));
        let input = family.input_block();
        let list = recipes_for_input(input).expect("supported family must have recipes");
        assert_eq!(list.len(), CutShape::ALL.len());
        for shape in CutShape::ALL {
            assert_eq!(CutShape::from_slug(shape.slug()), Some(shape));
            let recipe = recipe_for_family(family, shape);
            let expected_count = if shape == CutShape::Slab { 2 } else { 1 };
            assert_eq!(recipe.input, input);
            assert_eq!(recipe.output_count, expected_count);
            assert_eq!(find_recipe(input, recipe.output), Ok(recipe));
            assert!(pairs.insert((recipe.input, recipe.output)));
        }
    }
    assert_eq!(pairs.len(), CUT_RECIPES.len());
}

#[test]
fn stonecutter_excludes_snow_bricks_explicitly() {
    for input in ["base:snow_brick", "snow_brick", "base:snow_brick_slab"] {
        assert!(is_excluded_input(input));
        assert_eq!(recipes_for_input(input), Err(CutError::ExcludedMaterial));
        assert_eq!(
            find_recipe(input, "base:snow_brick_stairs"),
            Err(CutError::ExcludedMaterial)
        );
        assert_eq!(
            cut_batch(input, "base:snow_brick_stairs", 4),
            Err(CutError::ExcludedMaterial)
        );
    }
    assert!(!is_excluded_input("base:ice_brick"));
    assert!(!is_excluded_input("base:calcite"));
}

#[test]
fn stonecutter_batch_cutting_and_error_guards() {
    let slab = cut_batch("base:calcite", "base:calcite_slab", 7).unwrap();
    assert_eq!(slab.consumed, 7);
    assert_eq!(slab.produced, 14);

    let stairs = cut_batch("base:ice_brick", "base:ice_brick_stairs", 5).unwrap();
    assert_eq!(stairs.consumed, 5);
    assert_eq!(stairs.produced, 5);

    let copper = cut_batch("base:copper_block", "base:copper_chiseled", 3).unwrap();
    assert_eq!(copper.consumed, 3);
    assert_eq!(copper.produced, 3);

    assert_eq!(
        cut_batch("base:stone", "base:stone_slab", 0),
        Err(CutError::ZeroCount)
    );
    assert_eq!(
        cut_batch("base:stone", "base:brick_slab", 1),
        Err(CutError::InvalidOutput)
    );
    assert_eq!(
        cut_batch("base:unknown_block", "base:unknown_slab", 1),
        Err(CutError::UnknownInput)
    );
    assert_eq!(
        cut_batch("base:stone", "base:stone_slab", u32::MAX),
        Err(CutError::CountOverflow)
    );
}

#[test]
fn banner_pattern_catalog_slugs_and_ids_roundtrip() {
    let mut slugs = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut basic = 0usize;
    let mut collectible = 0usize;
    for pattern in BannerPattern::ALL {
        assert!(slugs.insert(pattern.slug()));
        assert!(ids.insert(pattern.id()));
        assert_ne!(pattern.id(), 0);
        assert_eq!(BannerPattern::from_slug(pattern.slug()), Some(pattern));
        assert_eq!(BannerPattern::from_id(pattern.id()), Some(pattern));
        match pattern.tier() {
            PatternTier::Basic => basic += 1,
            PatternTier::Collectible => collectible += 1,
        }
    }
    assert!(basic >= 12);
    assert!(collectible >= 6);
    assert_eq!(BannerPattern::from_slug("missing"), None);
    assert_eq!(BannerPattern::from_id(0), None);
    assert_eq!(BannerPattern::from_id(255), None);
}

#[test]
fn banner_design_enforces_six_layer_limit() {
    let mut design = BannerDesign::new(DyeColor::White);
    let samples = [
        (BannerPattern::Border, DyeColor::Blue),
        (BannerPattern::StripeTop, DyeColor::Red),
        (BannerPattern::DiagonalCross, DyeColor::Yellow),
        (BannerPattern::Diamond, DyeColor::Cyan),
        (BannerPattern::Star, DyeColor::Black),
        (BannerPattern::Crown, DyeColor::Orange),
    ];
    for (pat, color) in samples {
        design.add_layer(pat, color).unwrap();
    }
    assert_eq!(design.layers().len(), MAX_BANNER_LAYERS);
    assert_eq!(
        design.add_layer(BannerPattern::Wave, DyeColor::Pink),
        Err(BannerError::LayerLimitExceeded)
    );
    let too_many: Vec<BannerLayer> = (0..=MAX_BANNER_LAYERS)
        .map(|_| BannerLayer {
            pattern: BannerPattern::Circle,
            color: DyeColor::Violet,
        })
        .collect();
    assert_eq!(
        BannerDesign::from_parts(DyeColor::Green, too_many),
        Err(BannerError::LayerLimitExceeded)
    );
    assert!(design.pop_layer().is_some());
    assert!(design
        .add_layer(BannerPattern::SunCrest, DyeColor::Lime)
        .is_ok());
}

#[test]
fn banner_codec_roundtrips_and_rejects_corrupted_bytes() {
    let empty = BannerDesign::new(DyeColor::Violet);
    let empty_bytes = empty.encode();
    assert_eq!(empty_bytes.len(), 3);
    assert_eq!(BannerDesign::decode(&empty_bytes), Ok(empty));

    let mut full = BannerDesign::new(DyeColor::LightBlue);
    full.add_layer(BannerPattern::HalfBottom, DyeColor::Gray)
        .unwrap();
    full.add_layer(BannerPattern::Cross, DyeColor::White)
        .unwrap();
    full.add_layer(BannerPattern::Anchor, DyeColor::Black)
        .unwrap();
    full.add_layer(BannerPattern::Flame, DyeColor::Red).unwrap();
    full.add_layer(BannerPattern::RunicKnot, DyeColor::Magenta)
        .unwrap();
    full.add_layer(BannerPattern::Compass, DyeColor::Yellow)
        .unwrap();

    let encoded = full.encode();
    assert_eq!(encoded.len(), 3 + MAX_BANNER_LAYERS * 2);
    assert_eq!(BannerDesign::decode(&encoded), Ok(full));

    // 截断
    assert_eq!(BannerDesign::decode(&[]), Err(BannerError::Truncated));
    assert_eq!(
        BannerDesign::decode(&encoded[..encoded.len() - 1]),
        Err(BannerError::Truncated)
    );
    // 尾随多余字节
    let mut trailing = encoded.clone();
    trailing.push(0);
    assert_eq!(
        BannerDesign::decode(&trailing),
        Err(BannerError::TrailingBytes)
    );
    // 版本号非法
    let mut bad_ver = encoded.clone();
    bad_ver[0] = BANNER_CODEC_VERSION + 1;
    assert_eq!(
        BannerDesign::decode(&bad_ver),
        Err(BannerError::InvalidVersion(BANNER_CODEC_VERSION + 1))
    );
    // 底色非法
    let mut bad_base = encoded.clone();
    bad_base[1] = 99;
    assert_eq!(
        BannerDesign::decode(&bad_base),
        Err(BannerError::InvalidColor(99))
    );
    // 超层
    assert_eq!(
        BannerDesign::decode(&[BANNER_CODEC_VERSION, 0, (MAX_BANNER_LAYERS + 1) as u8]),
        Err(BannerError::LayerLimitExceeded)
    );
    // 花纹编号非法
    let mut bad_pat = encoded.clone();
    bad_pat[3] = 0;
    assert_eq!(
        BannerDesign::decode(&bad_pat),
        Err(BannerError::InvalidPattern(0))
    );
    // 图层颜色非法
    let mut bad_col = encoded;
    bad_col[4] = 16;
    assert_eq!(
        BannerDesign::decode(&bad_col),
        Err(BannerError::InvalidColor(16))
    );
}
