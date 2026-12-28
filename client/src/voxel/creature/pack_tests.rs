//! 生物部件表 JSON 解析、默认包几何一致性、覆写与回退测试。

use super::*;
use crate::voxel::actor_anim::ActorAnim;

pub(super) const DEFAULT_JSON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../assets/packs/default/models/creatures.json"
));

fn render(
    species: Species,
    anim: &ActorAnim,
    down: bool,
    model: Option<Arc<CreatureModel>>,
) -> MeshPart {
    let skin = CreatureSkin {
        species,
        tiles: [10, 11, 12, 13, 14, 15],
        down,
        model,
    };
    let mut part = MeshPart::default();
    push_creature(&mut part, [0.5, 1.0, -0.5], 0.35, anim, &skin, [4, 240]);
    part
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
    let art = concat!(env!("CARGO_MANIFEST_DIR"), "/../art/creatures");
    std::path::Path::new(art)
        .join(format!("{key}.bbmodel"))
        .exists()
}

#[test]
fn default_pack_creatures_match_builtin_geometry_exactly() {
    let (book, warnings) = CreatureBook::parse(DEFAULT_JSON);
    assert!(warnings.is_empty(), "默认包不应有警告：{warnings:?}");
    assert!(book.len() > Species::ALL.len(), "默认包应带野生动物");
    let animated = ActorAnim {
        leg: 0.45,
        arm: 0.2,
        head_yaw: 0.5,
        head_pitch: -0.25,
        yaw: Some(0.9),
        clock: 1.7,
        ..ActorAnim::default()
    };
    for species in Species::ALL {
        // 美术在 art/ 里改过的造型本来就和内置的不一样。
        if redrawn(species.key()) || (species == Species::Mount && redrawn("dairy")) {
            continue;
        }
        let model = book.get(species).expect("默认包应包含全部生物种类");
        for (name, anim, down) in [
            ("stand", ActorAnim::default(), false),
            ("walk", animated, false),
            ("down", ActorAnim::default(), true),
        ] {
            let builtin = render(species, &anim, down, None);
            let packed = render(species, &anim, down, Some(model.clone()));
            assert_meshes_exact(&builtin, &packed, &format!("{species:?}/{name}"));
        }
    }
}

#[test]
fn custom_pack_overrides_dimensions_pivots_hierarchy_and_uv() {
    let custom = r#"{
        "format": 1,
        "unit": 40,
        "models": {
            "hound": {
                "lie_drop": 5,
                "bones": {
                    "head": { "parent": "body", "pivot": [0, 30, -20] },
                    "tail": { "parent": "head", "pivot": [0, 30, 0] }
                },
                "parts": [
                    {
                        "name": "tall_body",
                        "parent": "body",
                        "from": [-10, 0, -10],
                        "to": [10, 80, 10],
                        "texture": "coat",
                        "uv": [0.25, 0.25, 0.75, 0.75]
                    },
                    {
                        "name": "snout",
                        "parent": "head",
                        "from": [-2, 28, -24],
                        "to": [2, 32, -20],
                        "pivot": [0, 28, -10],
                        "faces": { "all": "under", "front": "eye" },
                        "glow": true
                    },
                    {
                        "name": "head_tail",
                        "parent": "tail",
                        "from": [-2, 28, 0],
                        "to": [2, 32, 6],
                        "texture": "accent"
                    }
                ]
            }
        }
    }"#;
    let (book, warnings) = CreatureBook::parse(custom);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(book.len(), 1);
    assert!(book.get(Species::Dairy).is_none());
    let model = book.get(Species::Hound).unwrap();

    // 尺寸覆写 + UV
    let rest = render(
        Species::Hound,
        &ActorAnim::default(),
        false,
        Some(model.clone()),
    );
    let top = rest
        .vertices
        .iter()
        .map(|v| v.pos[1])
        .fold(f32::MIN, f32::max);
    assert!(
        (top - 3.0).abs() < 1e-4,
        "高 80/40 = 2.0，脚在 1.0，实际顶 {top}"
    );
    let body_v = rest
        .vertices
        .iter()
        .find(|v| v.tile == 10)
        .expect("coat tile");
    assert_ne!(body_v.flags & crate::voxel::vertex::flags::FINE_UV, 0);
    assert!(body_v.u == 8 || body_v.u == 24);
    assert!(rest
        .vertices
        .iter()
        .any(|v| v.tile == 15 && v.flags & crate::voxel::vertex::flags::EMISSIVE != 0));

    // 层级覆写：tail 挂在 head 下，只转头时 tail 也必须跟着移动。
    let turned = ActorAnim {
        head_yaw: 1.0,
        ..ActorAnim::default()
    };
    let tail_at = |anim: &ActorAnim| {
        let m = render(Species::Hound, anim, false, Some(model.clone()));
        m.vertices
            .iter()
            .filter(|v| v.tile == 14)
            .map(|v| Vec3::from(v.pos))
            .fold(Vec3::ZERO, |a, b| a + b)
            / 24.0
    };
    assert!(tail_at(&ActorAnim::default()).distance(tail_at(&turned)) > 0.1);
}

#[test]
fn invalid_entries_fall_back_gracefully_without_dropping_valid_models() {
    let bad = r#"{
        "format": 1,
        "unit": 40,
        "models": {
            "unknown_beast": { "parts": [] },
            "dairy": {
                "bones": {
                    "head": { "parent": "tail" },
                    "tail": { "parent": "head" }
                },
                "parts": [
                    { "name": "b", "parent": "body", "from": [0, 0, 0], "to": [1, 1, 1], "texture": "coat" }
                ]
            },
            "fowl": {
                "parts": [
                    { "name": "inv", "parent": "body", "from": [5, 0, 0], "to": [2, 1, 1], "texture": "coat" }
                ]
            },
            "mount": {
                "extends": "mount",
                "parts": []
            },
            "hound": {
                "parts": [
                    { "name": "ok", "parent": "body", "from": [-2, 0, -2], "to": [2, 4, 2], "texture": "coat" }
                ]
            }
        }
    }"#;
    let (book, warnings) = CreatureBook::parse(bad);
    assert!(book.get(Species::Hound).is_some(), "有效种类应保留");
    assert!(book.get(Species::Dairy).is_none(), "骨骼成环应回退");
    assert!(book.get(Species::Fowl).is_none(), "反向盒子应回退");
    assert!(book.get(Species::Mount).is_none(), "循环 extends 应回退");
    assert!(warnings.len() >= 4, "{warnings:?}");

    let (broken, bw) = CreatureBook::parse("{not json");
    assert!(broken.is_empty());
    assert_eq!(bw.len(), 1);
    let (wrong_unit, uw) = CreatureBook::parse(r#"{"format":1,"unit":16,"models":{}}"#);
    assert!(wrong_unit.is_empty());
    assert!(!uw.is_empty());
}

#[test]
fn every_default_wild_animal_has_a_model_and_tiles() {
    let (book, _) = CreatureBook::parse(DEFAULT_JSON);
    let species = book.species_of("base:fauna_hare").expect("默认包有野兔");
    let model = book.get(species).unwrap();
    assert!(model.tiles.is_some() && !model.parts.is_empty());
    assert_eq!(book.species_of("base:fauna_nothing"), None);
    assert_eq!(book.species_of("base:animal_fowl"), Some(Species::Fowl));
}
