//! 16 色染料与建筑材质核心规则的确定性回归测试。

use mw_sandbox::building_palette::{
    harden_concrete_powder, sponge_absorb_cells, DyeColor, GlazedFacing, OxidationStage,
    SPONGE_ABSORB_LIMIT, SPONGE_ABSORB_RADIUS,
};
use mw_world::Coord;

#[test]
fn all_sixteen_palette_colors_and_sandbox_dyes_exist() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    assert_eq!(DyeColor::ALL.len(), 16);
    for color in DyeColor::ALL {
        assert_eq!(DyeColor::from_slug(color.slug()), Some(color));
        // 黄绿/青/品红已在 mw-content bio-04.json 定义，避免全量物品表重复标识。
        if matches!(color, DyeColor::Lime | DyeColor::Cyan | DyeColor::Magenta) {
            continue;
        }
        let key = color.dye_key();
        assert!(items.id(key).is_some(), "缺少染料物品：{key}");
    }
    // 新增 5 色均可通过纯底座随身配方合成。
    for color in [
        DyeColor::LightGray,
        DyeColor::Gray,
        DyeColor::Brown,
        DyeColor::LightBlue,
        DyeColor::Pink,
    ] {
        let key = color.dye_key();
        let has_recipe = recipes
            .all()
            .iter()
            .any(|r| items.get(r.output.item).key == key);
        assert!(has_recipe, "缺少染料合成配方：{key}");
    }
}

#[test]
fn dye_colors_and_block_names_are_unique() {
    let mut slugs = std::collections::BTreeSet::new();
    let mut dyes = std::collections::BTreeSet::new();
    for color in DyeColor::ALL {
        assert!(slugs.insert(color.slug()));
        assert!(dyes.insert(color.dye_key()));
        assert!(color
            .concrete_powder_block()
            .starts_with("base:concrete_powder_"));
        assert!(color.concrete_block().starts_with("base:concrete_"));
        assert!(color.terracotta_block().starts_with("base:terracotta_"));
        assert!(color
            .glazed_terracotta_block()
            .starts_with("base:glazed_terracotta_"));
    }
}

#[test]
fn concrete_powder_hardens_only_when_touching_water() {
    for color in DyeColor::ALL {
        let powder = color.concrete_powder_block();
        assert_eq!(harden_concrete_powder(&powder, false), None);
        assert_eq!(
            harden_concrete_powder(&powder, true),
            Some(color.concrete_block())
        );
    }
    assert_eq!(harden_concrete_powder("base:sand", true), None);
    assert_eq!(
        harden_concrete_powder("base:concrete_powder_unknown", true),
        None
    );
}

#[test]
fn copper_oxidation_waxing_and_scraping_state_machine() {
    assert_eq!(
        OxidationStage::Clean.next(false),
        Some(OxidationStage::Exposed)
    );
    assert_eq!(
        OxidationStage::Exposed.next(false),
        Some(OxidationStage::Weathered)
    );
    assert_eq!(
        OxidationStage::Weathered.next(false),
        Some(OxidationStage::Oxidized)
    );
    assert_eq!(OxidationStage::Oxidized.next(false), None);

    // 涂蜡锁定全部阶段的自然氧化。
    for stage in OxidationStage::ALL {
        assert_eq!(stage.next(true), None);
        assert_eq!(stage.apply_wax(false), Some(true));
        assert_eq!(stage.apply_wax(true), None);
        assert_eq!(stage.scrape(true), Some((stage, false)));
    }

    // 刮除未涂蜡铜块逐档回退至原铜。
    assert_eq!(
        OxidationStage::Oxidized.scrape(false),
        Some((OxidationStage::Weathered, false))
    );
    assert_eq!(
        OxidationStage::Weathered.scrape(false),
        Some((OxidationStage::Exposed, false))
    );
    assert_eq!(
        OxidationStage::Exposed.scrape(false),
        Some((OxidationStage::Clean, false))
    );
    assert_eq!(OxidationStage::Clean.scrape(false), None);

    assert_eq!(
        OxidationStage::Weathered.format_block_name("copper_bulb", true),
        "base:waxed_copper_bulb_weathered"
    );
    assert_eq!(
        OxidationStage::Clean.format_block_name("copper_block", false),
        "base:copper_block"
    );
}

#[test]
fn glazed_terracotta_facing_rotates_and_roundtrips() {
    let mut f = GlazedFacing::North;
    for _ in 0..4 {
        assert_eq!(GlazedFacing::from_u8(f.to_u8()), Some(f));
        f = f.rotate_cw();
    }
    assert_eq!(f, GlazedFacing::North);
    assert_eq!(GlazedFacing::from_u8(4), None);
}

#[test]
fn sponge_absorption_is_deterministic_and_bounded() {
    let origin: [Coord; 3] = [100_000_000_000, 64, -100_000_000_000];
    let first = sponge_absorb_cells(origin, |[x, y, z]| {
        (x - origin[0]).abs() + (y - origin[1]).abs() + (z - origin[2]).abs()
            <= SPONGE_ABSORB_RADIUS + 2
    });
    let second = sponge_absorb_cells(origin, |[x, y, z]| {
        (x - origin[0]).abs() + (y - origin[1]).abs() + (z - origin[2]).abs()
            <= SPONGE_ABSORB_RADIUS + 2
    });
    assert_eq!(first, second);
    assert_eq!(first.len(), SPONGE_ABSORB_LIMIT);
    assert!(!first.contains(&origin));
    for [x, y, z] in first {
        let dist = (x - origin[0]).abs() + (y - origin[1]).abs() + (z - origin[2]).abs();
        assert!((1..=SPONGE_ABSORB_RADIUS).contains(&dist));
    }
}
