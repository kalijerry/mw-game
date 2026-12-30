//! 16 角度地面/4 向贴墙旗帜放置、盾牌纹章载荷与地图永久旗帜地标编解码集成测试。

use mw_sandbox::banner_placement::{
    quantize_ground_angle, BannerPlacement, BannerWallFacing, LandmarkChange, MapLandmarkError,
    MapLandmarks, PlacementError, ShieldCrest, ShieldCrestError, BANNER_GROUND_STEPS,
    ITEM_WOOD_SHIELD, MAX_LANDMARK_NAME_BYTES, MAX_MAP_LANDMARKS, SHIELD_CODEC_MAGIC,
    SHIELD_CODEC_VERSION,
};
use mw_sandbox::building_palette::DyeColor;
use mw_sandbox::loom_banner::{BannerDesign, BannerError, BannerPattern};
use mw_world::Coord;

#[test]
fn ground_angle_quantizes_to_sixteen_steps() {
    assert_eq!(BANNER_GROUND_STEPS, 16);
    assert_eq!(quantize_ground_angle(0.0), 0);
    assert_eq!(quantize_ground_angle(360.0), 0);
    assert_eq!(quantize_ground_angle(-22.5), 15);
    assert_eq!(quantize_ground_angle(22.5), 1);
    assert_eq!(quantize_ground_angle(359.9), 0);
    assert_eq!(quantize_ground_angle(180.0), 8);
    assert_eq!(quantize_ground_angle(f64::NAN), 0);
    assert_eq!(quantize_ground_angle(f64::INFINITY), 0);
    for step in 0..BANNER_GROUND_STEPS {
        assert_eq!(quantize_ground_angle(f64::from(step) * 22.5), step);
    }
}

#[test]
fn wall_facing_and_support_validation_use_64_bit_coords() {
    let origin: [Coord; 3] = [1_000_000_000_000, 64, -2_000_000_000_000];
    let cases = [
        (
            [0, 0, -1],
            BannerWallFacing::North,
            [origin[0], 64, origin[2] + 1],
        ),
        (
            [1, 0, 0],
            BannerWallFacing::East,
            [origin[0] - 1, 64, origin[2]],
        ),
        (
            [0, 0, 1],
            BannerWallFacing::South,
            [origin[0], 64, origin[2] - 1],
        ),
        (
            [-1, 0, 0],
            BannerWallFacing::West,
            [origin[0] + 1, 64, origin[2]],
        ),
    ];

    for (normal, facing, expected_support) in cases {
        let p = BannerPlacement::from_hit(normal, 123.0).unwrap();
        assert_eq!(p, BannerPlacement::Wall(facing));
        assert_eq!(p.support_pos(origin), Some(expected_support));
        assert_eq!(
            p.validate(origin, |pos| pos == expected_support),
            Ok(expected_support)
        );
        assert_eq!(
            p.validate(origin, |_| false),
            Err(PlacementError::MissingSupport)
        );
    }

    let ground = BannerPlacement::from_hit([0, 1, 0], 45.0).unwrap();
    assert_eq!(ground, BannerPlacement::Ground(2));
    assert_eq!(
        ground.validate(origin, |pos| pos == [origin[0], 63, origin[2]]),
        Ok([origin[0], 63, origin[2]])
    );
    assert_eq!(
        BannerPlacement::from_hit([0, -1, 0], 0.0),
        Err(PlacementError::CeilingNotSupported)
    );
    assert_eq!(
        BannerPlacement::from_hit([1, 1, 0], 0.0),
        Err(PlacementError::InvalidNormal)
    );
    assert_eq!(
        BannerPlacement::Ground(16).validate(origin, |_| true),
        Err(PlacementError::InvalidAngleStep(16))
    );
    assert_eq!(
        ground.validate([0, Coord::MIN, 0], |_| true),
        Err(PlacementError::CoordinateOverflow)
    );
}

#[test]
fn shield_crest_reuses_banner_design_and_rejects_bad_bytes() {
    assert_eq!(ITEM_WOOD_SHIELD, "shield_wood");
    let mut design = BannerDesign::new(DyeColor::Blue);
    design
        .add_layer(BannerPattern::Border, DyeColor::White)
        .unwrap();
    design
        .add_layer(BannerPattern::DiagonalCross, DyeColor::Yellow)
        .unwrap();

    let crest = ShieldCrest::apply(None, &design).unwrap();
    assert_eq!(&crest.design, &design);
    assert_eq!(
        ShieldCrest::apply(Some(&crest), &design),
        Err(ShieldCrestError::AlreadyDecorated)
    );

    let encoded = crest.encode();
    assert_eq!(&encoded[0..2], &SHIELD_CODEC_MAGIC);
    assert_eq!(encoded[2], SHIELD_CODEC_VERSION);
    assert_eq!(ShieldCrest::decode(&encoded), Ok(crest));
    assert_eq!(
        ShieldCrest::decode(&encoded[..2]),
        Err(ShieldCrestError::Banner(BannerError::Truncated))
    );

    let mut bad_magic = encoded.clone();
    bad_magic[0] = b'X';
    assert_eq!(
        ShieldCrest::decode(&bad_magic),
        Err(ShieldCrestError::InvalidHeader(SHIELD_CODEC_VERSION))
    );

    let mut bad_ver = encoded.clone();
    bad_ver[2] = 99;
    assert_eq!(
        ShieldCrest::decode(&bad_ver),
        Err(ShieldCrestError::InvalidHeader(99))
    );

    let mut trailing = encoded;
    trailing.push(0);
    assert_eq!(
        ShieldCrest::decode(&trailing),
        Err(ShieldCrestError::Banner(BannerError::TrailingBytes))
    );
}

#[test]
fn map_landmarks_dedup_remove_and_roundtrip_64_bit_coords() {
    let mut map = MapLandmarks::default();
    let far_a: [Coord; 3] = [Coord::MAX - 5, 70, Coord::MIN + 9];
    let far_b: [Coord; 3] = [-10_000_000_000, 128, 20_000_000_000];

    assert_eq!(
        map.upsert(far_a, DyeColor::Red, "  北哨塔  "),
        Ok(LandmarkChange::Added)
    );
    assert_eq!(map.entries().len(), 1);
    assert_eq!(map.get_at(far_a).unwrap().name, "北哨塔");
    assert_eq!(
        map.upsert(far_a, DyeColor::Red, "北哨塔"),
        Ok(LandmarkChange::Unchanged)
    );
    assert_eq!(
        map.upsert(far_a, DyeColor::Violet, "紫旗哨所"),
        Ok(LandmarkChange::Updated)
    );
    assert_eq!(map.entries().len(), 1);
    assert_eq!(map.get_at(far_a).unwrap().color, DyeColor::Violet);

    assert_eq!(
        map.upsert(far_b, DyeColor::Cyan, "海港"),
        Ok(LandmarkChange::Added)
    );
    assert_eq!(MapLandmarks::decode(&map.encode()), Ok(map.clone()));

    let removed = map.remove_at(far_a).unwrap();
    assert_eq!(removed.name, "紫旗哨所");
    assert_eq!(map.get_at(far_a), None);
    assert_eq!(map.remove_at(far_a), None);
    assert_eq!(map.entries().len(), 1);
}

#[test]
fn map_landmarks_reject_invalid_inputs_and_corruption() {
    let mut map = MapLandmarks::default();
    assert_eq!(
        map.upsert([0, 64, 0], DyeColor::White, "   "),
        Err(MapLandmarkError::InvalidName)
    );
    let too_long = "a".repeat(MAX_LANDMARK_NAME_BYTES + 1);
    assert_eq!(
        map.upsert([0, 64, 0], DyeColor::White, &too_long),
        Err(MapLandmarkError::InvalidName)
    );
    for i in 0..MAX_MAP_LANDMARKS {
        assert_eq!(
            map.upsert([i as Coord, 64, 0], DyeColor::Green, "标"),
            Ok(LandmarkChange::Added)
        );
    }
    assert_eq!(
        map.upsert([999, 64, 0], DyeColor::Green, "溢出"),
        Err(MapLandmarkError::LimitReached)
    );

    let mut dup_src = MapLandmarks::default();
    dup_src.upsert([1, 64, 2], DyeColor::Blue, "A").unwrap();
    dup_src.upsert([3, 64, 4], DyeColor::Red, "B").unwrap();
    let mut dup_bytes = dup_src.encode();
    let pos0: [u8; 24] = dup_bytes[2..26].try_into().unwrap();
    dup_bytes[29..53].copy_from_slice(&pos0);
    assert_eq!(
        MapLandmarks::decode(&dup_bytes),
        Err(MapLandmarkError::DuplicatePosition)
    );

    let mut bad_ver = dup_src.encode();
    bad_ver[0] = 77;
    assert_eq!(
        MapLandmarks::decode(&bad_ver),
        Err(MapLandmarkError::InvalidCode(77))
    );

    let mut trailing = dup_src.encode();
    trailing.push(7);
    assert_eq!(
        MapLandmarks::decode(&trailing),
        Err(MapLandmarkError::CorruptStream)
    );
    let truncated = dup_src.encode();
    assert_eq!(
        MapLandmarks::decode(&truncated[..truncated.len() - 1]),
        Err(MapLandmarkError::CorruptStream)
    );
}
