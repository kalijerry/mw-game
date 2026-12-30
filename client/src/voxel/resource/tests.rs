//! `resource` 的测试。

use super::*;

const BLOCKS: &str = r##"{"blocks":{
        "base:grass":{"model":"faces","faces":{"down":"dirt",
            "side":{"texture":"dirt","overlay":"edge","overlay_tint":"grass"},
            "up":{"texture":"grass_top","tint":"grass"}}},
        "base:press":{"model":"faces","faces":{"all":"a","side":"b","front":"c","up":"d"}},
        "base:cable":{"model":"connector","core":"cable_core","arm":"cable_arm","radius_px":3},
        "base:torch":{"model":"cross","render":"cutout","texture":"torch","light":{"level":14}},
        "base:glass":{"model":"faces","render":"translucent","faces":{"all":"glass"}}}}"##;

#[test]
fn faces_follow_priority_and_tint() {
    let b = parse_blocks(BLOCKS).unwrap();
    let grass = &b["base:grass"];
    assert_eq!(grass.face(2).unwrap().tint, Some(Tint::Grass));
    assert_eq!(grass.face(3).unwrap().texture, "dirt");
    let side = grass.face(0).unwrap();
    assert_eq!(
        (side.overlay.as_deref(), side.overlay_tint),
        (Some("edge"), Some(Tint::Grass))
    );
    let press = &b["base:press"];
    let names: Vec<_> = (0..6).map(|f| press.face(f).unwrap().texture).collect();
    assert_eq!(names, ["b", "b", "d", "a", "c", "b"]);
    // 带朝向的方块只给正面单独的槽位：贴图包的 `front` 必须落在那一面上。
    let registry = mw_world::Registry::new();
    let def = registry
        .texture_slots()
        .solid("test:faced", mw_world::TextureLayout::Faced)
        .unwrap();
    let own = (0..6).filter(|&f| def.textures[f] != def.textures[0]);
    let fronts: Vec<_> = own
        .filter(|&f| press.face(f).unwrap().texture == "c")
        .collect();
    assert_eq!(fronts, [4]);
    assert_eq!(b["base:glass"].render, Render::Translucent);
}

#[test]
fn connectors_use_their_core_and_unknown_faces_are_none() {
    let b = parse_blocks(BLOCKS).unwrap();
    assert!((0..6).all(|f| b["base:cable"].face(f).unwrap().texture == "cable_core"));
    assert!((0..6).all(|f| b["base:torch"].face(f).unwrap().texture == "torch"));
    assert_eq!(b["base:torch"].render, Render::Cutout);
    let empty = parse_blocks(r#"{"blocks":{"x":{"model":"faces"}}}"#).unwrap();
    assert!(empty["x"].face(0).is_none());
}

#[test]
fn manifest_rejects_new_formats_and_odd_sizes() {
    let ok = r#"{"format_version":1,"id":"p","name":"P","tile_size":16,"extra":1}"#;
    let unversioned = parse_manifest(ok).unwrap();
    assert_eq!(unversioned.tile_size, 16);
    assert_eq!(unversioned.version, None);
    for (value, expected) in [(r#""v1.0.0""#, Some("v1.0.0")), ("1", None)] {
        let manifest = format!("{{\"version\":{value},{}", &ok[1..]);
        let parsed = parse_manifest(&manifest).unwrap();
        assert_eq!(parsed.version.as_deref(), expected);
    }
    assert!(parse_manifest(&ok.replace("\"format_version\":1", "\"format_version\":2")).is_err());
    assert!(parse_manifest(&ok.replace("16", "24")).is_err());
    assert!(parse_manifest("{").is_err());
}

#[test]
fn default_pack_files_parse() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    assert_eq!(parse_manifest(&read("pack.json")).unwrap().id, "default");
    let blocks =
        parse_blocks(&mw_pack_index::blocks_json(std::path::Path::new(dir)).unwrap()).unwrap();
    assert!(blocks.len() > 20 && blocks["base:water"].render == Render::Translucent);
    assert!(blocks.values().all(|b| (0..6).all(|f| b.face(f).is_some())));
}
