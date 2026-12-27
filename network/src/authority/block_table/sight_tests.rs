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
    let text = include_str!("../../../../assets/packs/default/blocks.json");
    let pack: serde_json::Value = serde_json::from_str(text).unwrap();
    // 普通管线和细冷水管各一种芯子。
    let cores =
        [(11, 21), (13, 19)].map(|(lo, hi)| (Aabb::new([lo; 3], [hi; 3]), lo as u64, hi as u64));
    for (name, block) in pack["blocks"].as_object().unwrap() {
        let connector = block["model"] == "connector";
        let sight = unregistered_sight(name);
        let core = cores.iter().find(|(core, ..)| *core == sight);
        assert_eq!(core.is_some(), connector, "{name}");
        if let Some((_, lo, hi)) = core {
            let p = &block["parts"]["params"];
            assert!(p["lo"].as_u64().unwrap() * 2 < *lo, "{name}");
            assert!(p["hi"].as_u64().unwrap() * 2 > *hi, "{name}");
        }
    }
}
