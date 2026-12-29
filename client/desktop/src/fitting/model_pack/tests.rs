//! 玩家模型包读取器的单元测试：正常包、损坏包、缺文件、脚本拦截、路径穿越、超限。

use super::test_fixtures::{bbmodel, build_zip, meta_bytes, solid_png};
use super::*;
use std::fs;
use std::path::PathBuf;

#[test]
fn loads_checked_in_sample_pack_and_rejects_bad_archives() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join(DIR_NAME);
    fs::create_dir(&dir).unwrap();
    let sample = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/guides/samples/sample_traveler.zip");
    fs::copy(&sample, dir.join("sample_traveler.zip")).unwrap();

    let mut book = FigureBook::default();
    let (infos, warnings) = load_dir(tmp.path(), &mut book);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(infos["sample_traveler"].author, "示例工坊");
    assert_eq!(infos["sample_traveler"].tiles.len(), 5);
    assert!(book.outfit("sample_traveler").is_some());

    let meta = meta_bytes();
    let model = bbmodel(1, 0, 0.0);
    let png = solid_png(16, 16, [20, 180, 120, 255]);
    let cases = [
        ("bad_zip.zip", b"not-a-zip".to_vec()),
        (
            "missing_meta.zip",
            build_zip(&[
                ("model.bbmodel", model.as_bytes(), true),
                ("coat.png", &png, false),
            ]),
        ),
        (
            "missing_model.zip",
            build_zip(&[("meta.json", &meta, false), ("coat.png", &png, false)]),
        ),
        (
            "missing_png.zip",
            build_zip(&[
                ("meta.json", &meta, false),
                ("model.bbmodel", model.as_bytes(), true),
            ]),
        ),
        (
            "script.zip",
            build_zip(&[
                ("meta.json", &meta, false),
                ("model.bbmodel", model.as_bytes(), true),
                ("coat.png", &png, false),
                ("evil.js", b"1", false),
            ]),
        ),
        (
            "traversal.zip",
            build_zip(&[
                ("meta.json", &meta, false),
                ("model.bbmodel", model.as_bytes(), true),
                ("../coat.png", &png, false),
            ]),
        ),
        (
            "too_many_parts.zip",
            build_zip(&[
                ("meta.json", &meta, false),
                ("model.bbmodel", bbmodel(129, 0, 0.0).as_bytes(), true),
                ("coat.png", &png, false),
            ]),
        ),
        (
            "too_many_joints.zip",
            build_zip(&[
                ("meta.json", &meta, false),
                ("model.bbmodel", bbmodel(1, 33, 0.0).as_bytes(), true),
                ("coat.png", &png, false),
            ]),
        ),
        (
            "rotated_cube.zip",
            build_zip(&[
                ("meta.json", &meta, false),
                ("model.bbmodel", bbmodel(1, 0, 15.0).as_bytes(), true),
                ("coat.png", &png, false),
            ]),
        ),
        (
            "bad_png.zip",
            build_zip(&[
                ("meta.json", &meta, false),
                ("model.bbmodel", model.as_bytes(), true),
                ("coat.png", b"broken", false),
            ]),
        ),
        (
            "rect_png.zip",
            build_zip(&[
                ("meta.json", &meta, false),
                ("model.bbmodel", model.as_bytes(), true),
                ("coat.png", &solid_png(16, 32, [0, 0, 0, 255]), false),
            ]),
        ),
        (
            "smith.zip",
            build_zip(&[
                ("meta.json", &meta, false),
                ("model.bbmodel", model.as_bytes(), true),
                ("coat.png", &png, false),
            ]),
        ),
    ];
    for (name, bytes) in cases {
        fs::write(dir.join(name), bytes).unwrap();
    }
    let mut crc_bad = build_zip(&[
        ("meta.json", &meta, false),
        ("model.bbmodel", model.as_bytes(), false),
        ("coat.png", &png, false),
    ]);
    // 篡改 meta.json 负载中的 1 个字节以触发 CRC 校验失败。
    if let Some(pos) = crc_bad.windows(6).position(|w| w == b"author") {
        crc_bad[pos] = b'A';
    }
    fs::write(dir.join("crc_bad.zip"), crc_bad).unwrap();

    let mut book = FigureBook::default();
    let (infos, warnings) = load_dir(tmp.path(), &mut book);
    assert_eq!(infos.len(), 1);
    assert!(infos.contains_key("sample_traveler"));
    assert_eq!(warnings.len(), 13, "{warnings:?}");
}

#[test]
fn rejects_oversized_archive_and_zip_bomb_without_panicking() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join(DIR_NAME);
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("huge.zip"), vec![0u8; MAX_ARCHIVE_BYTES + 1]).unwrap();
    let huge_meta = vec![b' '; MAX_META_BYTES + 64];
    let bomb = build_zip(&[("meta.json", &huge_meta, true)]);
    fs::write(dir.join("bomb.zip"), bomb).unwrap();

    let mut book = FigureBook::default();
    let (infos, warnings) = load_dir(tmp.path(), &mut book);
    assert!(infos.is_empty());
    assert_eq!(warnings.len(), 2, "{warnings:?}");
}

#[test]
fn sample_pack_feeds_third_person_figure_mesh_and_slot_images() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join(DIR_NAME);
    fs::create_dir(&dir).unwrap();
    let sample = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/guides/samples/sample_traveler.zip");
    fs::copy(&sample, dir.join("sample_traveler.zip")).unwrap();

    let mut book = FigureBook::default();
    let (infos, warnings) = load_dir(tmp.path(), &mut book);
    assert!(warnings.is_empty(), "{warnings:?}");
    let outfit = book.outfit("sample_traveler").cloned().unwrap();
    let coat_px = &infos["sample_traveler"].tiles["coat"].px;
    assert_eq!(&coat_px[..4], &[28, 152, 168, 255]);

    let named = vec![(7u16, "player_pack/sample_traveler/coat".to_owned())];
    let loaded_tiles = load_images_for(tmp.path(), &named);
    assert_eq!(loaded_tiles[&7].px, *coat_px);

    let person = mw_scene::voxel::figure::Person::standing(0, glam::DVec3::ZERO, 0.);
    let mut walkers = mw_scene::voxel::figure::Walkers::default();
    let pose = walkers.update(0.05, &[person])[0];
    let mut draw = mw_scene::voxel::figure::FigureDraw {
        person,
        pose,
        style: Style::Smith,
        tiles: std::array::from_fn(|i| i as u16 + 1),
        block_light: 0,
        sky_light: 255,
        held_outline: Vec::new(),
        off_outline: Vec::new(),
        model: None,
        outfit: Some(outfit),
    };
    draw.tiles[3] = 7;
    let mut dresser = mw_scene::voxel::figure::Dresser::default();
    let (meshes, _) = dresser.meshes(&[draw], 1, 1, 0.05);
    assert!(!meshes.is_empty());
    assert!(meshes[0].opaque.vertices.iter().any(|v| v.tile == 7));
}
