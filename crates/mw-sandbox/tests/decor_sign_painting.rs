use std::collections::BTreeSet;

use mw_sandbox::building_palette::DyeColor;
use mw_sandbox::decor_painting::{
    best_fit_variants, find_painting, right_step, select_painting, variants_fitting, PaintingError,
    PAINTING_CATALOG,
};
use mw_sandbox::decor_props::HorizontalDir;
use mw_sandbox::decor_sign::{
    validate_sign_line, SignError, SignKind, SignSide, SignState, SignWood, MAX_SIGN_LINE_CHARS,
    SIGN_LINE_COUNT,
};
use mw_world::Coord;

#[test]
fn sign_wood_and_kind_keys_and_codes() {
    let mut keys = BTreeSet::new();
    for kind in [SignKind::Standing, SignKind::Hanging] {
        assert_eq!(SignKind::from_code(kind.code()), Ok(kind));
        for wood in SignWood::ALL {
            assert_eq!(SignWood::from_code(wood.code()), Ok(wood));
            let sign = SignState::new(kind, wood);
            let key = sign.block_key();
            assert!(
                keys.insert(key),
                "duplicate block key for {kind:?}/{wood:?}"
            );
        }
    }
    assert_eq!(keys.len(), SignWood::ALL.len() * 2);
    assert_eq!(
        SignKind::from_code(99),
        Err(SignError::InvalidEncoding("unknown sign kind"))
    );
    assert_eq!(
        SignWood::from_code(99),
        Err(SignError::InvalidEncoding("unknown sign wood"))
    );
}

#[test]
fn sign_dual_face_validation_dye_glow_and_wax() {
    let mut sign = SignState::new(SignKind::Hanging, SignWood::Cherry);

    // Unicode 标量值计数：24 个汉字合法，25 个超限。
    let exact_limit = "工".repeat(MAX_SIGN_LINE_CHARS);
    let over_limit = "工".repeat(MAX_SIGN_LINE_CHARS + 1);
    assert!(validate_sign_line(0, &exact_limit).is_ok());
    assert_eq!(
        validate_sign_line(2, &over_limit),
        Err(SignError::LineTooLong {
            line: 2,
            chars: MAX_SIGN_LINE_CHARS + 1,
            max: MAX_SIGN_LINE_CHARS,
        })
    );
    assert_eq!(
        validate_sign_line(SIGN_LINE_COUNT, "越界"),
        Err(SignError::LineOutOfBounds(SIGN_LINE_COUNT))
    );
    assert_eq!(
        validate_sign_line(1, "第一行\n第二行"),
        Err(SignError::InvalidControlChar { line: 1, ch: '\n' })
    );
    assert_eq!(
        validate_sign_line(0, "含\0空字符"),
        Err(SignError::InvalidControlChar { line: 0, ch: '\0' })
    );

    // 正反面独立编辑，批量写入校验失败时不破坏原内容。
    sign.set_line(SignSide::Front, 0, "东区仓库").unwrap();
    sign.set_line(SignSide::Back, 3, "请勿堆放").unwrap();
    let bad_batch = ["ok".to_string(), over_limit, "".to_string(), "".to_string()];
    assert!(sign.set_lines(SignSide::Front, bad_batch).is_err());
    assert_eq!(sign.face(SignSide::Front).lines()[0], "东区仓库");
    assert_eq!(sign.face(SignSide::Back).lines()[3], "请勿堆放");

    // 16 色染色与发光墨囊各自独立生效。
    for color in DyeColor::ALL {
        let mut temp = SignState::new(SignKind::Standing, SignWood::Oak);
        let expected = color != DyeColor::Black;
        assert_eq!(temp.dye_face(SignSide::Front, color), Ok(expected));
        assert_eq!(temp.dye_face(SignSide::Front, color), Ok(false));
        assert_eq!(temp.face(SignSide::Front).ink_color(), color);
        assert_eq!(temp.face(SignSide::Back).ink_color(), DyeColor::Black);
    }

    assert_eq!(sign.dye_face(SignSide::Front, DyeColor::Cyan), Ok(true));
    assert_eq!(sign.apply_glow_ink(SignSide::Front), Ok(true));
    assert_eq!(sign.apply_glow_ink(SignSide::Front), Ok(false));
    assert!(sign.face(SignSide::Front).is_glowing());
    assert!(!sign.face(SignSide::Back).is_glowing());

    // 蜂蜡锁定后禁止修改文本、染色与发光。
    assert!(sign.wax());
    assert!(!sign.wax());
    assert!(sign.is_waxed());
    assert_eq!(
        sign.set_line(SignSide::Front, 1, "篡改"),
        Err(SignError::SignWaxed)
    );
    assert_eq!(
        sign.dye_face(SignSide::Back, DyeColor::Red),
        Err(SignError::SignWaxed)
    );
    assert_eq!(
        sign.apply_glow_ink(SignSide::Back),
        Err(SignError::SignWaxed)
    );
}

#[test]
fn sign_codec_roundtrip_and_reject_corrupt_input() {
    let mut sign = SignState::new(SignKind::Hanging, SignWood::DarkOak);
    sign.set_lines(
        SignSide::Front,
        [
            "区号:A-12".to_string(),
            "坐标: 1024, 64".to_string(),
            "".to_string(),
            "欢迎光临".to_string(),
        ],
    )
    .unwrap();
    sign.set_line(SignSide::Back, 0, "出口 ->").unwrap();
    sign.dye_face(SignSide::Front, DyeColor::Yellow).unwrap();
    sign.dye_face(SignSide::Back, DyeColor::Violet).unwrap();
    sign.apply_glow_ink(SignSide::Front).unwrap();
    sign.wax();

    let encoded = sign.encode();
    let decoded = SignState::decode(&encoded).unwrap();
    assert_eq!(decoded, sign);
    assert!(decoded.is_waxed());
    assert_eq!(decoded.face(SignSide::Front).ink_color(), DyeColor::Yellow);
    assert_eq!(decoded.face(SignSide::Back).ink_color(), DyeColor::Violet);

    assert!(SignState::decode("BAD\n").is_err());
    assert!(SignState::decode(&format!("{encoded}extra\n")).is_err());
    assert!(SignState::decode(&encoded.replace("wood:5", "wood:42")).is_err());
    assert!(SignState::decode(&encoded.replace("kind:1", "kind:9")).is_err());
    assert!(SignState::decode(&encoded.replace("waxed:1", "waxed:2")).is_err());
    assert!(SignState::decode(&encoded.replace("f_color:7", "f_color:20")).is_err());
    assert!(SignState::decode(&encoded[..encoded.len() - 4]).is_err());
}

#[test]
fn painting_catalog_is_consistent_and_fits_wall_sizes() {
    let mut ids = BTreeSet::new();
    for spec in PAINTING_CATALOG {
        assert!(ids.insert(spec.id), "duplicate painting id: {}", spec.id);
        assert!(!spec.title.trim().is_empty());
        assert!(spec.width >= 1 && spec.height >= 1);
        assert_eq!(spec.area(), u16::from(spec.width) * u16::from(spec.height));
        assert_eq!(find_painting(spec.id), Some(spec));
    }

    assert!(variants_fitting(0, 3).is_empty());
    assert!(best_fit_variants(2, 0).is_empty());
    assert_eq!(
        best_fit_variants(1, 2)
            .iter()
            .map(|s| (s.width, s.height))
            .collect::<Vec<_>>(),
        vec![(1, 2), (1, 2)]
    );
    assert_eq!(
        best_fit_variants(4, 2)
            .iter()
            .map(|s| s.id)
            .collect::<Vec<_>>(),
        vec!["valley_panorama"]
    );
    assert_eq!(
        best_fit_variants(6, 6)
            .iter()
            .map(|s| s.id)
            .collect::<Vec<_>>(),
        vec!["four_seasons"]
    );
}

#[test]
fn painting_selection_is_deterministic_and_uses_coord64() {
    let far_anchor: (Coord, Coord, Coord) = (1_000_000_000_000, 64, -2_000_000_000_000);

    // 显式指定画作与失败分支。
    let placed = select_painting(
        far_anchor,
        HorizontalDir::East,
        3,
        3,
        Some("star_observatory"),
        42,
    )
    .unwrap();
    assert_eq!(placed.spec.id, "star_observatory");
    assert_eq!(
        select_painting(
            far_anchor,
            HorizontalDir::East,
            2,
            2,
            Some("star_observatory"),
            42
        ),
        Err(PaintingError::DoesNotFit {
            id: "star_observatory",
            width: 3,
            height: 3,
            wall_width: 2,
            wall_height: 2,
        })
    );
    assert_eq!(
        select_painting(far_anchor, HorizontalDir::East, 4, 4, Some("missing"), 42),
        Err(PaintingError::UnknownVariant("missing".to_string()))
    );
    assert_eq!(
        select_painting(far_anchor, HorizontalDir::North, 0, 4, None, 42),
        Err(PaintingError::NoFittingVariant {
            wall_width: 0,
            wall_height: 4,
        })
    );

    // 相同输入跨调用完全确定，且占用格数与方向正交。
    for facing in HorizontalDir::ALL {
        let a = select_painting(far_anchor, facing, 2, 2, None, 777).unwrap();
        let b = select_painting(far_anchor, facing, 2, 2, None, 777).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.spec.area(), 4);

        let cells = a.occupied_cells();
        let unique: BTreeSet<_> = cells.iter().copied().collect();
        assert_eq!(cells.len(), usize::from(a.spec.area()));
        assert_eq!(unique.len(), cells.len());

        let (nx, ny, nz) = facing.offset();
        let (rx, ry, rz) = right_step(facing);
        assert_eq!(nx * rx + ny * ry + nz * rz, 0);
        for &(x, y, z) in &cells {
            let rel = (x - far_anchor.0, y - far_anchor.1, z - far_anchor.2);
            assert_eq!(rel.0 * nx + rel.1 * ny + rel.2 * nz, 0);
        }
    }
}
