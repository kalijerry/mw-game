//! 名字规则与默认资源包对得上，且点选判定与客户端一致。
use super::*;

#[test]
fn non_solid_visible_blocks_are_selectable_while_air_and_water_are_not() {
    let items = mw_sandbox::builtin().unwrap().0;
    let names: Vec<String> = [
        "base:air",
        "base:water",
        "base:stone",
        "base:grass_tuft",
        "base:lavender",
        "base:torch_floor",
        "base:sapling_oak",
        "base:sea_grass",
        "mod:strange",
    ]
    .map(String::from)
    .into();
    let t = BlockTable::build(&names, &items).unwrap();
    for name in ["base:air", "base:water"] {
        let id = t.id(name).unwrap();
        assert!(!t.is_selectable(id), "{name} should not be selectable");
    }
    for name in [
        "base:stone",
        "base:grass_tuft",
        "base:lavender",
        "base:torch_floor",
        "base:sapling_oak",
        "base:sea_grass",
        "mod:strange",
    ] {
        let id = t.id(name).unwrap();
        assert!(t.is_selectable(id), "{name} should be selectable");
    }
    for name in [
        "base:grass_tuft",
        "base:lavender",
        "base:torch_floor",
        "base:sapling_oak",
        "base:sea_grass",
    ] {
        let id = t.id(name).unwrap();
        assert!(!t.is_solid(id), "{name} should remain non-solid");
    }
}

/// 名字规则与默认资源包的连接件逐一对上，且遮挡核心不超过任何一个模型核心。
#[test]
fn conduit_rule_matches_the_default_pack() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/packs/default");
    let text = mw_pack_index::blocks_json(std::path::Path::new(dir)).unwrap();
    let pack: serde_json::Value = serde_json::from_str(&text).unwrap();
    let core = Aabb::new([11; 3], [21; 3]);
    for (name, block) in pack["blocks"].as_object().unwrap() {
        let connector = block["model"] == "connector";
        assert_eq!(unregistered_sight(name) == core, connector, "{name}");
        if connector {
            let p = &block["parts"]["params"];
            assert!(p["lo"].as_u64().unwrap() * 2 < 11, "{name}");
            assert!(p["hi"].as_u64().unwrap() * 2 > 21, "{name}");
        }
    }
}
