//! 织布机 6 层旗帜纹章 → 16 朝向/4 向贴墙放置 → 盾牌纹章绑定 → 地图地标闭环集成测试。

use mw_sandbox::banner_placement::{
    BannerPlacement, BannerWallFacing, LandmarkChange, MapLandmarkError, MapLandmarks,
    PlacementError, ShieldCrest, ShieldCrestError, BANNER_GROUND_STEPS, ITEM_WOOD_SHIELD,
    SHIELD_CODEC_MAGIC, SHIELD_CODEC_VERSION,
};
use mw_sandbox::building_palette::DyeColor;
use mw_sandbox::cartography::{banner_info, register_cartography_blocks, BANNERS};
use mw_sandbox::loom_banner::{
    BannerDesign, BannerError, BannerLayer, BannerPattern, PatternTier, BANNER_CODEC_VERSION,
    MAX_BANNER_LAYERS,
};
use mw_world::{BlockRegistry, Coord, Registry};

fn craft_six_layer_expedition_banner() -> BannerDesign {
    let mut design = BannerDesign::new(DyeColor::Blue);
    let layers = [
        (BannerPattern::Border, DyeColor::White),
        (BannerPattern::StripeBottom, DyeColor::LightBlue),
        (BannerPattern::DiagonalCross, DyeColor::Yellow),
        (BannerPattern::Diamond, DyeColor::Cyan),
        (BannerPattern::Compass, DyeColor::Orange),
        (BannerPattern::SunCrest, DyeColor::Red),
    ];
    for (pattern, color) in layers {
        design.add_layer(pattern, color).unwrap();
    }
    assert_eq!(design.layers().len(), MAX_BANNER_LAYERS);
    assert_eq!(design.layers()[0].pattern.tier(), PatternTier::Basic);
    assert_eq!(design.layers()[5].pattern.tier(), PatternTier::Collectible);
    design
}

#[test]
fn full_banner_loom_placement_shield_landmark_loop() {
    let mut reg = Registry::new();
    register_cartography_blocks(&mut reg).unwrap();
    assert!(BANNERS
        .iter()
        .all(|(name, _, _)| reg.lookup(name).is_some()));
    assert!(banner_info("base:banner_blue").is_some());

    let design = craft_six_layer_expedition_banner();
    let encoded_design = design.encode();
    assert_eq!(BannerDesign::decode(&encoded_design), Ok(design.clone()));

    let anchor: [Coord; 3] = [1_500_000_000_000, 72, -3_200_000_000_000];
    let mut landmarks = MapLandmarks::default();

    for step in 0..BANNER_GROUND_STEPS {
        let yaw = f64::from(step) * 22.5;
        let placement = BannerPlacement::from_hit([0, 1, 0], yaw).unwrap();
        assert_eq!(placement, BannerPlacement::Ground(step));
        let pos: [Coord; 3] = [anchor[0] + Coord::from(step), anchor[1], anchor[2]];
        let expected_support = [pos[0], pos[1] - 1, pos[2]];
        assert_eq!(
            placement.validate(pos, |p| p == expected_support),
            Ok(expected_support)
        );
    }

    let wall_cases = [
        ([0, 0, -1], BannerWallFacing::North, "北门哨旗"),
        ([1, 0, 0], BannerWallFacing::East, "东堡哨旗"),
        ([0, 0, 1], BannerWallFacing::South, "南港哨旗"),
        ([-1, 0, 0], BannerWallFacing::West, "西岭哨旗"),
    ];
    for (idx, (normal, facing, label)) in wall_cases.iter().enumerate() {
        let pos: [Coord; 3] = [anchor[0], anchor[1], anchor[2] + (idx as Coord) * 16];
        let placement = BannerPlacement::from_hit(*normal, 37.5).unwrap();
        assert_eq!(placement, BannerPlacement::Wall(*facing));
        let sup = placement.support_pos(pos).unwrap();
        assert_eq!(placement.validate(pos, |p| p == sup), Ok(sup));
        assert_eq!(
            landmarks.upsert(pos, design.base(), label),
            Ok(LandmarkChange::Added)
        );
    }

    assert_eq!(ITEM_WOOD_SHIELD, "shield_wood");
    let crest = ShieldCrest::apply(None, &design).unwrap();
    assert_eq!(
        ShieldCrest::apply(Some(&crest), &design),
        Err(ShieldCrestError::AlreadyDecorated)
    );
    let crest_bytes = crest.encode();
    assert_eq!(&crest_bytes[0..2], &SHIELD_CODEC_MAGIC);
    assert_eq!(crest_bytes[2], SHIELD_CODEC_VERSION);
    let decoded_crest = ShieldCrest::decode(&crest_bytes).unwrap();
    assert_eq!(decoded_crest.design, design);
    assert_eq!(decoded_crest.design.layers().len(), MAX_BANNER_LAYERS);

    let map_bytes = landmarks.encode();
    let decoded_map = MapLandmarks::decode(&map_bytes).unwrap();
    assert_eq!(decoded_map, landmarks);
    assert_eq!(decoded_map.entries().len(), wall_cases.len());

    let removed_pos = anchor;
    let mut updated_map = decoded_map;
    assert_eq!(
        updated_map.remove_at(removed_pos).map(|e| e.name),
        Some("北门哨旗".to_owned())
    );
    assert_eq!(updated_map.get_at(removed_pos), None);
    assert_eq!(updated_map.entries().len(), wall_cases.len() - 1);
}

#[test]
fn rejects_over_layer_invalid_orientation_and_empty_pattern() {
    let mut design = craft_six_layer_expedition_banner();
    assert_eq!(
        design.add_layer(BannerPattern::Flame, DyeColor::Black),
        Err(BannerError::LayerLimitExceeded)
    );
    let seven_layers: Vec<BannerLayer> = (0..=MAX_BANNER_LAYERS)
        .map(|_| BannerLayer {
            pattern: BannerPattern::Circle,
            color: DyeColor::Green,
        })
        .collect();
    assert_eq!(
        BannerDesign::from_parts(DyeColor::White, seven_layers),
        Err(BannerError::LayerLimitExceeded)
    );

    let over_layer_shield = [
        SHIELD_CODEC_MAGIC[0],
        SHIELD_CODEC_MAGIC[1],
        SHIELD_CODEC_VERSION,
        BANNER_CODEC_VERSION,
        0,
        (MAX_BANNER_LAYERS + 1) as u8,
    ];
    assert_eq!(
        ShieldCrest::decode(&over_layer_shield),
        Err(ShieldCrestError::Banner(BannerError::LayerLimitExceeded))
    );

    let origin: [Coord; 3] = [-4_096, 64, 8_192];
    for bad_step in [BANNER_GROUND_STEPS, BANNER_GROUND_STEPS + 1, u8::MAX] {
        assert_eq!(
            BannerPlacement::Ground(bad_step).validate(origin, |_| true),
            Err(PlacementError::InvalidAngleStep(bad_step))
        );
    }
    assert_eq!(
        BannerPlacement::from_hit([0, -1, 0], 0.0),
        Err(PlacementError::CeilingNotSupported)
    );
    for bad_normal in [[0, 0, 0], [1, 1, 0], [0, 2, 0], [-1, 0, 1]] {
        assert_eq!(
            BannerPlacement::from_hit(bad_normal, 0.0),
            Err(PlacementError::InvalidNormal)
        );
    }
    assert_eq!(
        BannerPlacement::Ground(0).validate(origin, |_| false),
        Err(PlacementError::MissingSupport)
    );

    assert_eq!(BannerPattern::from_id(0), None);
    let empty_pattern_banner = [BANNER_CODEC_VERSION, 0, 1, 0, 0];
    assert_eq!(
        BannerDesign::decode(&empty_pattern_banner),
        Err(BannerError::InvalidPattern(0))
    );
    let mut empty_pattern_shield = vec![
        SHIELD_CODEC_MAGIC[0],
        SHIELD_CODEC_MAGIC[1],
        SHIELD_CODEC_VERSION,
    ];
    empty_pattern_shield.extend_from_slice(&empty_pattern_banner);
    assert_eq!(
        ShieldCrest::decode(&empty_pattern_shield),
        Err(ShieldCrestError::Banner(BannerError::InvalidPattern(0)))
    );

    let mut landmarks = MapLandmarks::default();
    assert_eq!(
        landmarks.upsert(origin, DyeColor::Blue, "   \t  "),
        Err(MapLandmarkError::InvalidName)
    );
    assert!(landmarks.entries().is_empty());
}

#[test]
fn large_and_negative_coord_determinism_across_loop() {
    let run_pipeline = || {
        let design = craft_six_layer_expedition_banner();
        let crest = ShieldCrest::apply(None, &design).unwrap();
        let spots: [([Coord; 3], f64, &str); 3] = [
            ([Coord::MAX - 100, 64, Coord::MIN + 100], 292.5, "极东荒原"),
            (
                [-9_000_000_000_000, 128, 7_500_000_000_000],
                157.5,
                "极西冰原",
            ),
            ([0, 0, -1], 0.0, "原点信标"),
        ];
        let mut landmarks = MapLandmarks::default();
        for (pos, yaw, name) in spots {
            let placement = BannerPlacement::from_hit([0, 1, 0], yaw).unwrap();
            let sup = placement.support_pos(pos).unwrap();
            assert_eq!(placement.validate(pos, |p| p == sup), Ok(sup));
            landmarks.upsert(pos, design.base(), name).unwrap();
        }
        (design.encode(), crest.encode(), landmarks.encode())
    };

    let (d1, s1, m1) = run_pipeline();
    let (d2, s2, m2) = run_pipeline();
    assert_eq!(d1, d2);
    assert_eq!(s1, s2);
    assert_eq!(m1, m2);

    let overflow_cases = [
        (BannerPlacement::Ground(0), [0, Coord::MIN, 0]),
        (
            BannerPlacement::Wall(BannerWallFacing::North),
            [0, 64, Coord::MAX],
        ),
        (
            BannerPlacement::Wall(BannerWallFacing::East),
            [Coord::MIN, 64, 0],
        ),
        (
            BannerPlacement::Wall(BannerWallFacing::South),
            [0, 64, Coord::MIN],
        ),
        (
            BannerPlacement::Wall(BannerWallFacing::West),
            [Coord::MAX, 64, 0],
        ),
    ];
    for (placement, pos) in overflow_cases {
        assert_eq!(
            placement.validate(pos, |_| true),
            Err(PlacementError::CoordinateOverflow)
        );
    }
}

#[test]
fn all_sixteen_colors_roundtrip_through_banner_shield_and_landmark() {
    let mut landmarks = MapLandmarks::default();
    let mut shield_payloads = Vec::with_capacity(DyeColor::ALL.len());
    let base_x: Coord = -500_000_000_000;
    let base_z: Coord = 400_000_000_000;

    for (idx, color) in DyeColor::ALL.into_iter().enumerate() {
        let pattern = BannerPattern::ALL[idx % BannerPattern::ALL.len()];
        let accent = DyeColor::ALL[(idx + 1) % DyeColor::ALL.len()];
        let mut design = BannerDesign::new(color);
        design.add_layer(pattern, accent).unwrap();

        let pos: [Coord; 3] = [base_x + (idx as Coord) * 32, 80, base_z - (idx as Coord)];
        let placement = BannerPlacement::from_hit([0, 1, 0], (idx as f64) * 22.5).unwrap();
        assert_eq!(placement, BannerPlacement::Ground(idx as u8));
        let sup = placement.support_pos(pos).unwrap();
        assert_eq!(placement.validate(pos, |p| p == sup), Ok(sup));

        let crest = ShieldCrest::apply(None, &design).unwrap();
        shield_payloads.push((crest.encode(), design));

        let label = format!("旗-{}", color.slug());
        assert_eq!(
            landmarks.upsert(pos, color, &label),
            Ok(LandmarkChange::Added)
        );
    }

    let decoded_map = MapLandmarks::decode(&landmarks.encode()).unwrap();
    assert_eq!(decoded_map.entries().len(), DyeColor::ALL.len());
    for (idx, (bytes, expected)) in shield_payloads.iter().enumerate() {
        let decoded_crest = ShieldCrest::decode(bytes).unwrap();
        assert_eq!(&decoded_crest.design, expected);
        let entry = &decoded_map.entries()[idx];
        assert_eq!(entry.color, DyeColor::ALL[idx]);
        assert_eq!(entry.name, format!("旗-{}", DyeColor::ALL[idx].slug()));
    }
}
