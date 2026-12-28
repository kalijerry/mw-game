//! 人物部件表 JSON 解析、默认包几何一致性、覆写与回退测试。

use super::*;
use crate::voxel::mesh::MeshPart;
use glam::Vec3;
use std::sync::Arc;

const DEFAULT_JSON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../assets/packs/default/models/players.json"
));

fn render(style: Style, pose: Pose, model: Option<Arc<FigureModel>>) -> MeshPart {
    let draw = FigureDraw {
        person: Person::standing(1, Vec3::new(1.0, 2.0, -3.0), 0.4),
        pose,
        style,
        tiles: std::array::from_fn(|i| i as u16 + 20),
        block_light: 8,
        sky_light: 240,
        held_outline: Vec::new(),
        off_outline: Vec::new(),
        model,
        outfit: None,
    };
    figure_meshes(&[draw], 1).pop().unwrap().opaque
}

fn assert_meshes_exact(a: &MeshPart, b: &MeshPart, label: &str) {
    assert_eq!(a.indices, b.indices, "{label}: 索引不一致");
    assert_eq!(a.vertices.len(), b.vertices.len(), "{label}: 顶点数不一致");
    for (i, (va, vb)) in a.vertices.iter().zip(&b.vertices).enumerate() {
        assert_eq!(va.tile, vb.tile, "{label}[{i}]: tile 不一致");
        assert_eq!(va.normal, vb.normal, "{label}[{i}]: normal 不一致");
        assert_eq!(va.u, vb.u, "{label}[{i}]: u 不一致");
        assert_eq!(va.v, vb.v, "{label}[{i}]: v 不一致");
        assert_eq!(va.flags, vb.flags, "{label}[{i}]: flags 不一致");
        assert_eq!(
            va.block_light, vb.block_light,
            "{label}[{i}]: block_light 不一致"
        );
        assert_eq!(va.sky_light, vb.sky_light, "{label}[{i}]: sky_light 不一致");
        for axis in 0..3 {
            assert!(
                (va.pos[axis] - vb.pos[axis]).abs() < 1e-5,
                "{label}[{i}].pos[{axis}]: {:?} != {:?}",
                va.pos,
                vb.pos
            );
        }
    }
}

fn redrawn(key: &str) -> bool {
    let art = concat!(env!("CARGO_MANIFEST_DIR"), "/../art/players");
    std::path::Path::new(art)
        .join(format!("{key}.bbmodel"))
        .exists()
}

#[test]
fn default_pack_players_match_builtin_geometry_exactly() {
    let (book, warnings) = FigureBook::parse(DEFAULT_JSON);
    assert!(warnings.is_empty(), "默认包不应有警告：{warnings:?}");
    assert_eq!(book.len(), Style::ALL.len());
    let walking = Pose {
        yaw: 0.4,
        head: [0.35, -0.2],
        lean: -0.15,
        prone: 0.25,
        drop: 0.08,
        hip: [0.5, -0.5],
        knee: [-0.4, -0.2],
        shoulder: [-0.6, 0.4],
        spread: [0.1, 0.12],
        elbow: [0.35, 0.5],
    };
    for style in Style::ALL {
        // 美术在 art/ 里改过的造型本来就和内置的不一样。
        if redrawn(style.key()) {
            continue;
        }
        let model = book.get(style).expect("默认包应包含全部人物外观");
        for (name, pose) in [("stand", Pose::default()), ("walk", walking)] {
            let builtin = render(style, pose, None);
            let packed = render(style, pose, Some(model.clone()));
            assert_meshes_exact(&builtin, &packed, &format!("{style:?}/{name}"));
        }
    }
}

#[test]
fn custom_player_model_overrides_box_pivot_and_hierarchy() {
    let custom = r#"{
        "format": 1,
        "unit": 40,
        "models": {
            "smith": {
                "bones": {
                    "head": { "parent": "hips", "pivot": [0, 50, 0] }
                },
                "parts": [
                    {
                        "name": "torso",
                        "parent": "torso",
                        "from": [-8, 32, -4],
                        "to": [8, 52, 4],
                        "texture": "coat"
                    },
                    {
                        "name": "head",
                        "parent": "head",
                        "from": [-6, 52, -6],
                        "to": [6, 84, 6],
                        "faces": { "all": "skin", "front": "face" },
                        "uv": [0.0, 0.0, 0.5, 0.5]
                    }
                ]
            }
        }
    }"#;
    let (book, warnings) = FigureBook::parse(custom);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(book.len(), 1);
    assert!(book.get(Style::Ranger).is_none());
    let model = book.get(Style::Smith).unwrap();

    let stand = render(Style::Smith, Pose::default(), Some(model.clone()));
    let top = stand
        .vertices
        .iter()
        .map(|v| v.pos[1])
        .fold(f32::MIN, f32::max);
    assert!((top - (2.0 + 84.0 / 40.0)).abs() < 1e-4, "顶高 {top}");
    let face_tile = 20u16; // face 是 TILE_NAMES[0]
    assert!(stand
        .vertices
        .iter()
        .any(|v| v.tile == face_tile && v.flags & crate::voxel::vertex::flags::FINE_UV != 0));

    // head 改挂到 hips 下，只让 torso 前倾时，head 的位置不应随 torso 改变。
    let lean_pose = Pose {
        lean: -0.9,
        ..Pose::default()
    };
    let head_center = |pose: Pose| {
        let m = render(Style::Smith, pose, Some(model.clone()));
        let pts: Vec<_> = m
            .vertices
            .iter()
            .filter(|v| v.tile == face_tile)
            .map(|v| Vec3::from(v.pos))
            .collect();
        pts.iter().copied().fold(Vec3::ZERO, |a, b| a + b) / pts.len() as f32
    };
    assert!(head_center(Pose::default()).distance(head_center(lean_pose)) < 1e-4);
}

#[test]
fn invalid_player_entries_fall_back_gracefully() {
    let bad = r#"{
        "format": 1,
        "unit": 40,
        "models": {
            "unknown": { "parts": [] },
            "ranger": {
                "bones": {
                    "torso": { "parent": "head" },
                    "head": { "parent": "torso" }
                },
                "parts": [
                    { "name": "body", "parent": "torso", "from": [-2, 0, -2], "to": [2, 4, 2], "texture": "coat" }
                ]
            },
            "suit": {
                "parts": [
                    { "name": "bad_tex", "parent": "torso", "from": [-2, 0, -2], "to": [2, 4, 2], "texture": "missing_slot" }
                ]
            },
            "smith": {
                "parts": [
                    { "name": "ok", "parent": "torso", "from": [-2, 0, -2], "to": [2, 4, 2], "texture": "coat" }
                ]
            }
        }
    }"#;
    let (book, warnings) = FigureBook::parse(bad);
    assert!(book.get(Style::Smith).is_some());
    assert!(book.get(Style::Ranger).is_none());
    assert!(book.get(Style::Suit).is_none());
    assert!(warnings.len() >= 3, "{warnings:?}");
}
