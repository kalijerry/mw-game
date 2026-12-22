//! 从世界里挖得到的原料出发，逐档确认组件和加工机造得出来；断链就失败。

use std::collections::BTreeSet;

/// 世界里直接挖得到、砍得到的原料。
const RAW: &str = "log cobble sand coal stone glass copper_ore iron_ore tin_ore zinc_ore \
                   nickel_ore quartz ore_sulfur clay";

/// 组件已经能在生存里造出来的最高档。给更高档补上材料来源后把它调大。
const REACHABLE_TIER: u8 = 5;

/// 连同流体配方一起推到不动点，返回拿得到的物品键。
fn reachable() -> BTreeSet<String> {
    let (items, recipes) = mw_content::default_items().unwrap();
    let book = mw_content::station_book().unwrap();
    let mut have: BTreeSet<_> = RAW
        .split_whitespace()
        .map(|k| items.id(k).unwrap_or_else(|| panic!("没有原料 {k}")))
        .collect();
    let mut fluids: BTreeSet<&str> = BTreeSet::from(["water"]);
    loop {
        let before = (have.len(), fluids.len());
        for r in book.fluids() {
            let has = |k: &str| items.id(k).is_some_and(|i| have.contains(&i));
            if has(&r.station)
                && r.items_in.iter().all(|(k, _)| has(k))
                && r.fluids_in.iter().all(|(f, _)| fluids.contains(f.as_str()))
            {
                fluids.extend(r.fluids_out.iter().map(|(f, _)| f.as_str()));
                have.extend(r.items_out.iter().filter_map(|(k, _)| items.id(k)));
            }
        }
        for r in recipes.all() {
            let station_ok = matches!(r.station.as_str(), "hand" | "workbench")
                || items.id(&r.station).is_some_and(|s| have.contains(&s));
            if station_ok && r.ingredients().iter().all(|s| have.contains(&s.item)) {
                have.insert(r.output.item);
            }
        }
        if (have.len(), fluids.len()) == before {
            break;
        }
    }
    have.into_iter().map(|i| items.get(i).key.clone()).collect()
}

#[test]
fn components_are_reachable_up_to_the_supported_tier() {
    let have = reachable();
    let missing: Vec<String> = ["casing", "control_board", "drive", "actuator"]
        .iter()
        .flat_map(|f| (1..=REACHABLE_TIER).map(move |t| format!("{f}_t{t}")))
        .filter(|k| !have.contains(k))
        .collect();
    assert!(missing.is_empty(), "从原料够不到的组件：{missing:?}");
}

#[test]
fn processors_that_need_casings_stay_reachable() {
    let have = reachable();
    for k in [
        "crusher_t2",
        "crusher_t3",
        "crusher_t4",
        "press_t3",
        "assembler_t4",
    ] {
        assert!(have.contains(k), "从原料够不到 {k}");
    }
}

#[test]
fn upgrades_need_a_casing_of_their_own_tier_except_power() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let uses_casing = |out: &str, casing: &str| {
        let id = items.id(out).unwrap();
        recipes.all().iter().any(|r| {
            r.output.item == id
                && r.ingredients()
                    .iter()
                    .any(|s| items.get(s.item).key == casing)
        })
    };
    assert!(uses_casing("crusher_t2", "casing_t2"));
    assert!(uses_casing("crusher_t3", "casing_t3"));
    assert!(uses_casing("crusher_t4", "casing_t4"));
    for out in ["solar_panel_t2", "battery_t2", "melter_t2", "caster_t2"] {
        assert!(!uses_casing(out, "casing_t2"), "{out}");
    }
}

#[test]
fn every_shell_item_is_reachable_from_raw_resources() {
    let have = reachable();
    let missing: Vec<_> = mw_content::shard_blocks::shell_blocks()
        .unwrap()
        .into_iter()
        .filter(|s| s.key != "creative_source" && !have.contains(&s.key))
        .map(|s| s.key)
        .collect();
    assert!(missing.is_empty(), "从原料够不到的机器壳：{missing:?}");
}

#[test]
fn aluminum_titanium_and_silicon_have_a_survival_source() {
    let have = reachable();
    for k in [
        "ingot_aluminum",
        "plate_aluminum",
        "ingot_titanium",
        "plate_titanium",
        "boule_silicon",
    ] {
        assert!(have.contains(k), "从原料够不到 {k}");
    }
}

#[test]
fn solar_panels_wait_for_silicon_and_aluminum() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let inputs = |out: &str| -> Vec<BTreeSet<String>> {
        let id = items.id(out).unwrap();
        recipes
            .makers(id)
            .iter()
            .map(|r| {
                r.ingredients()
                    .iter()
                    .map(|s| items.get(s.item).key.clone())
                    .collect()
            })
            .collect()
    };
    let slice = inputs("solar_crystal_slice");
    assert!(!slice.is_empty() && slice.iter().all(|i| i.contains("boule_silicon")));
    let panel = inputs("solar_panel_t1");
    assert!(!panel.is_empty() && panel.iter().all(|i| i.contains("plate_aluminum")));
    assert!(reachable().contains("solar_panel_t1"));
}
