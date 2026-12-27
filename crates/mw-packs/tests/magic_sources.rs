//! 魔法主线物品自然来源与站点页交互核对。
//!
//! 核对目标：
//! - 谐场勘测仪、稳谐砖、保鲜箱、缓转台在 `magic_recipes.json` 有非调试配方且无无序配方撞车；
//! - 便携祭坛在 `late_magic_recipes`、陶罐在土窑配方（`clay_jar_recipe`）、共振晶与谐合金锭在 `INFUSION_RECIPES`；
//! - 全部研究耗材所需谐质均可由 `base_material_items()` 的基础材料覆盖；
//! - 全部魔法站点页按钮可经 `describe_site` / `site_action` 正确解析，放置前置 `PlaceRules` 与研究一致。
#![cfg(feature = "magic")]

use mw_mod_magic::{
    TeamResearch, ALTAR_ID, INFUSION_RECIPES, LIFE_RECIPES, RESEARCH_ID, RESEARCH_NEEDS, TABLE_ID,
    UNLOCKS,
};
use mw_packs::{
    base_material_items, describe_site, has_site_page, pack_sites, site_action, translate_intent,
    PlaceRules,
};
use mw_runtime::action::PlaceGate;
use mw_runtime::{RawCmd, World, WorldConfig};
use std::collections::{BTreeMap, BTreeSet};

const MAGIC_RECIPES_JSON: &str = include_str!("../data/magic_recipes.json");

fn parse_magic_recipes() -> Vec<(String, Vec<String>, String)> {
    let mut out = Vec::new();
    for line in MAGIC_RECIPES_JSON.lines() {
        let t = line.trim();
        let Some(id_rest) = t.split("\"id\": \"").nth(1) else {
            continue;
        };
        let id = id_rest.split('"').next().unwrap().to_owned();
        let out_item = t
            .split("\"output\": {\"item\": \"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .unwrap()
            .to_owned();
        let mut bag = Vec::new();
        if let Some(rest) = t.split("\"shapeless\": [").nth(1) {
            let inside = rest.split(']').next().unwrap_or("");
            for part in inside.split(',') {
                if let Some(item) = part
                    .trim()
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                {
                    bag.push(item.to_owned());
                }
            }
            bag.sort();
        }
        out.push((id, bag, out_item));
    }
    out
}

#[test]
fn key_magic_items_have_non_debug_sources_and_no_shapeless_collisions() {
    let rows = parse_magic_recipes();
    assert!(
        rows.len() >= 92,
        "expected >= 92 recipes, got {}",
        rows.len()
    );
    let mut ids = BTreeSet::new();
    let mut bags: BTreeMap<Vec<String>, String> = BTreeMap::new();
    let mut outputs = BTreeSet::new();
    for (id, bag, out_item) in &rows {
        assert!(ids.insert(id.as_str()), "duplicate recipe id: {id}");
        if !bag.is_empty() {
            if let Some(prev) = bags.insert(bag.clone(), id.clone()) {
                panic!("shapeless collision between {prev} and {id}: {bag:?}");
            }
        }
        outputs.insert(out_item.as_str());
    }
    for must_craft in [
        "essence_field_meter",
        "stabilizer_brick",
        "stasis_crate",
        "slow_transmuter",
        "research_desk",
        "ritual_altar",
        "ritual_circle_mark",
        "brew_cauldron",
        "herb_distillery",
        "herb_bundle",
        "organic_waste",
        "essence_furnace",
        "essence_tank",
        "essence_terminal",
        "infusion_table_t1",
        "infusion_table_t2",
        "life_reactor",
        "life_altar_core_t1",
    ] {
        assert!(
            outputs.contains(must_craft),
            "{must_craft} missing from magic_recipes.json"
        );
    }

    // 便携祭坛在 late_magic_recipes，陶罐在土窑配方（clay_jar_recipe）。
    let late = mw_content::shard_items::late_magic_recipes(|_| true);
    assert!(late.contains("\"life_altar_portable\""));
    assert!(late.contains("\"life_altar_core_t2\""));
    assert!(late.contains("\"life_altar_core_t3\""));
    assert!(late.contains("\"life_altar_rune_capacity\""));
    assert!(late.contains("\"life_altar_rune_speed\""));
    assert!(late.contains("\"life_altar_rune_orb\""));
    assert!(late.contains("\"rune_blank\""));
    assert!(mw_content::shard_items::clay_jar_recipe(&|_| true).is_some());

    // 共振晶与谐合金锭走注谐台配方。
    let infused: BTreeSet<&str> = INFUSION_RECIPES.iter().map(|r| r.id).collect();
    assert!(infused.contains("resonance_crystal"));
    assert!(infused.contains("harmony_alloy_ingot"));
    assert!(LIFE_RECIPES.iter().any(|r| r.0 == "life_altar_core_t3"));
}

#[test]
fn base_material_samples_cover_every_research_need_and_place_rules_gate() {
    let mut sim = pack_sites().modules.build(WorldConfig::default()).unwrap();
    let send = |sim: &mut World, op: u64, target: &str, text: &str| {
        sim.submit(RawCmd {
            player: 1,
            op,
            expected_revision: sim.revision(target).unwrap(),
            target: target.into(),
            payload: text.as_bytes().to_vec(),
        })
        .unwrap();
    };
    send(&mut sim, 1, "base:research_desk_site", "place 0 0 0");
    let before = {
        let (_, team) = sim.snapshot::<TeamResearch>().unwrap();
        PlaceRules::new(Some(team), None)
    };
    assert!(before.blocked(1, "base:essence_furnace").is_some());

    let mut op = 1u64;
    for item in base_material_items() {
        op += 1;
        let (target, text) =
            translate_intent(RESEARCH_ID, "register", "0", |_| Some(item.to_owned())).unwrap();
        send(&mut sim, op, target, &text);
    }
    let (_, team) = sim.snapshot::<TeamResearch>().unwrap();
    for (id, _) in RESEARCH_NEEDS {
        let gap = team.shortfall(id).unwrap();
        assert!(
            gap.is_empty(),
            "{id} still short after base samples: {gap:?}"
        );
    }
    for (id, _) in RESEARCH_NEEDS {
        op += 1;
        let (target, text) = translate_intent(RESEARCH_ID, "unlock", id, |_| None).unwrap();
        send(&mut sim, op, target, &text);
    }
    let (_, team) = sim.snapshot::<TeamResearch>().unwrap();
    let after = PlaceRules::new(Some(team), None);
    for (_, ids) in UNLOCKS {
        for obj in *ids {
            assert_eq!(after.blocked(1, obj), None, "{obj} still blocked");
        }
    }
}

#[test]
fn magic_site_pages_expose_valid_interactive_buttons() {
    let mut sim = pack_sites().modules.build(WorldConfig::default()).unwrap();
    let send = |sim: &mut World, op: u64, target: &str, text: &str| {
        sim.submit(RawCmd {
            player: 1,
            op,
            expected_revision: sim.revision(target).unwrap(),
            target: target.into(),
            payload: text.as_bytes().to_vec(),
        })
        .unwrap();
    };
    assert!(has_site_page("base:ritual_altar"));
    assert!(has_site_page("base:infusion_table_t1"));
    assert!(has_site_page("base:life_altar_core_t3"));

    send(&mut sim, 1, ALTAR_ID, "place 1 1 1");
    let altar = describe_site(&sim, [1, 1, 1]).unwrap();
    assert_eq!(altar.kind, "altar");
    for key in [
        "rite_grow",
        "rite_calm",
        "rite_irrigate",
        "rite_refill",
        "rite_harvest",
        "rite_tempo",
        "rite_echo",
    ] {
        let a = site_action(&sim, [1, 1, 1], key).expect(key);
        assert_eq!(a.target, ALTAR_ID);
    }

    send(&mut sim, 2, TABLE_ID, "place 2 1 1 1");
    send(&mut sim, 3, TABLE_ID, "store 2 1 1 quartz 1");
    let table = describe_site(&sim, [2, 1, 1]).unwrap();
    assert_eq!(table.kind, "infusion");
    assert!(site_action(&sim, [2, 1, 1], "infuse_resonance_crystal").is_some());
    assert!(site_action(&sim, [2, 1, 1], "table_clear").is_some());
}

#[test]
fn magic_warp_guard_halt_intent_and_no_arbitrage() {
    use mw_packs::{
        magic_warp_view, verify_base_spectra_no_arbitrage, SiteValue, MAGIC_VICTORY_ID,
    };
    assert!(verify_base_spectra_no_arbitrage().is_ok());

    let mut sim = pack_sites().modules.build(WorldConfig::default()).unwrap();
    let send = |sim: &mut World, op: u64, target: &str, text: &str| {
        sim.submit(RawCmd {
            player: 1,
            op,
            expected_revision: sim.revision(target).unwrap(),
            target: target.into(),
            payload: text.as_bytes().to_vec(),
        })
    };
    send(&mut sim, 1, TABLE_ID, "place 2 1 1 1").unwrap();
    send(&mut sim, 2, TABLE_ID, "store 2 1 1 quartz 1").unwrap();
    let idle = describe_site(&sim, [2, 1, 1]).unwrap();
    assert_eq!(idle.rows[0].1, SiteValue::Key("idle".into()));
    assert!(site_action(&sim, [2, 1, 1], "infuse_resonance_crystal").is_some());

    send(&mut sim, 3, MAGIC_VICTORY_ID, "warp_craft 2 1 1 40 1 0").unwrap();
    let halted_view = magic_warp_view(&sim, [2, 1, 1]).unwrap();
    assert_eq!(halted_view.counter, 40);
    assert!(!halted_view.can_start);
    let halted_page = describe_site(&sim, [2, 1, 1]).unwrap();
    assert_eq!(halted_page.rows[0].1, SiteValue::Key("stalled".into()));
    assert!(site_action(&sim, [2, 1, 1], "infuse_resonance_crystal").is_none());
    assert!(site_action(&sim, [2, 1, 1], "table_clear").is_some());
    assert!(send(&mut sim, 4, MAGIC_VICTORY_ID, "warp_craft 2 1 1 1 1 0").is_err());
    assert_eq!(magic_warp_view(&sim, [2, 1, 1]).unwrap().counter, 40);

    assert!(
        translate_intent(MAGIC_VICTORY_ID, "stabilize", "0 2 1 1", |_| {
            Some("stone".into())
        })
        .is_err()
    );
    let (target, text) = translate_intent(MAGIC_VICTORY_ID, "stabilize", "0 2 1 1", |_| {
        Some("base:stabilizer_brick".into())
    })
    .unwrap();
    send(&mut sim, 5, target, &text).unwrap();
    let clean = magic_warp_view(&sim, [2, 1, 1]).unwrap();
    assert_eq!(clean.counter, 0);
    assert!(clean.can_start);
    let restored = describe_site(&sim, [2, 1, 1]).unwrap();
    assert_eq!(restored.rows[0].1, SiteValue::Key("idle".into()));
    assert!(site_action(&sim, [2, 1, 1], "infuse_resonance_crystal").is_some());
}

/// 装饰建材的无序配方不能和魔法主表撞车（同一袋料只能出一样东西）。
#[test]
fn decor_recipes_do_not_collide_with_each_other_or_the_magic_table() {
    let mut bags = BTreeMap::new();
    let text = [
        MAGIC_RECIPES_JSON,
        include_str!("../data/magic_decor_recipes.json"),
        include_str!("../data/magic_gear_recipes.json"),
    ]
    .concat();
    for line in text.lines() {
        let Some(rest) = line.split("\"shapeless\": [").nth(1) else {
            continue;
        };
        let mut bag: Vec<&str> = rest.split(']').next().unwrap().split(", ").collect();
        bag.sort_unstable();
        assert_eq!(bags.insert(bag, line), None, "无序配方撞车：{line}");
    }
}
