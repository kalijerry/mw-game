//! `models` 的测试。

use super::*;

#[test]
fn icons_get_their_own_logical_ids() {
    let mut m = Models::default();
    m.add_icons(
        r#"{"format":1,"cell":16,"icons":[{"key":"base:a","texture":"item/a"},{"key":"base:b","texture":"item/b"}]}"#,
    )
    .unwrap();
    let (a, b) = (m.icon_id("base:a").unwrap(), m.icon_id("base:b").unwrap());
    assert_ne!(a, b);
    assert!(a >= TEXTURE_BASE);
    assert_eq!(m.icon_id("base:none"), None);
    assert!(m.textures().any(|(id, n)| id == a && n == "item/a"));
    assert!(m.add_icons(r#"{"icons":[{"key":"x"}]}"#).is_err());
}

use serde_json::json;

fn templates() -> Templates {
    Templates::parse(
        &json!({"templates": {"wire": {"params": ["tex"],
            "core": [{"from": [6, 6, 6], "to": [10, 10, 10], "faces": {"all": {"param": "tex"}}}],
            "arm": [{"from": [10, 7, 7], "to": [16, 9, 9], "faces": {"all": "rail"}}]},
            "box": {"params": [], "boxes": [{"from": [0, 0, 0], "to": [8, 8, 8], "faces": {"all": "body", "north": "front"}}]}}})
        .to_string(),
    )
    .unwrap()
}

fn pack(extra: Value) -> String {
    let mut blocks = json!({
        "base:cable": {"parts": {"template": "wire", "params": {"tex": "c"}}},
        "base:cable_t1": {"parts": {"template": "wire", "params": {"tex": "c"}}},
        "base:press": {"parts": {"template": "box", "params": {}}},
        "base:stone": {"faces": {"all": "stone"}}
    });
    if let (Some(b), Some(e)) = (blocks.as_object_mut(), extra.as_object()) {
        b.extend(e.clone());
    }
    json!({ "blocks": blocks }).to_string()
}

fn build(extra: Value) -> Result<Models, String> {
    Models::from_pack(&templates(), &pack(extra), &|n| {
        u8::from(n.contains("pipe"))
    })
}

#[test]
fn blocks_with_parts_get_shapes_and_others_are_skipped() {
    let m = build(json!({})).unwrap();
    let names: Vec<&str> = m.shapes.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["base:cable", "base:cable_t1", "base:press"]);
}

#[test]
fn equal_expansions_share_one_shape_and_textures_are_interned_once() {
    let m = build(json!({})).unwrap();
    assert!(Arc::ptr_eq(&m.shapes[0].1, &m.shapes[1].1));
    let ids: Vec<(u32, &str)> = m.textures().collect();
    assert_eq!(ids.iter().filter(|t| t.1 == "c").count(), 1);
    assert!(ids.iter().all(|t| t.0 >= TEXTURE_BASE));
}

#[test]
fn conduit_gets_arms_in_six_directions_and_machine_does_not() {
    let m = build(json!({})).unwrap();
    let arms = m.shapes[0].1.arms().unwrap();
    assert!(arms.boxes.iter().all(|b| b.len() == 1));
    assert!(m.shapes[2].1.arms().is_none());
}

#[test]
fn a_bad_block_is_an_error_naming_it() {
    let err =
        build(json!({"base:bad": {"parts": {"template": "wire", "params": {}}}})).unwrap_err();
    assert!(err.contains("base:bad"), "{err}");
}

#[test]
fn the_default_pack_builds_within_the_box_limits() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    let m = Models::from_pack(
        &templates,
        &mw_pack_index::blocks_json(std::path::Path::new(dir)).unwrap(),
        &|_| 0,
    )
    .unwrap();
    assert!(m.shapes.len() >= 30, "{}", m.shapes.len());
    let cable = m.shapes.iter().find(|s| s.0 == "base:cable_t3").unwrap();
    assert!(cable.1.arms().is_some());
    let press = m.shapes.iter().find(|s| s.0 == "base:press").unwrap();
    assert!(press.1.arms().is_none() && press.1.boxes().len() > 5);
    // Far fewer distinct shapes than blocks would mean tiers share geometry.
    assert!(m.textures().count() > 10);
}
