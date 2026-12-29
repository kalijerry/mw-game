//! 建来源表：把方块掉落、配方和砂床铸模各自翻成一条条做法。只在开局跑一次。

use crate::know::{How, Way};
use mw_items::{ItemRegistry, Kind, RecipeRegistry};
use mw_play::VoxelGame;
use mw_world::{BlockId, BlockRegistry};
use std::collections::BTreeMap;

mod dense;
pub(crate) use dense::dense_ways;

/// 平均要花多久才找到并挖下一块这种方块，秒。只用来比较做法，按地形里的稀疏程度粗估。
fn dig_secs(name: &str) -> f64 {
    match name.trim_start_matches("base:") {
        "stone" | "dirt" | "grass" | "deep_stone" => 2.0,
        "sand" | "gravel" | "clay" => 5.0,
        n if n.starts_with("log") => 5.0,
        "grass_tuft" | "tall_grass" | "fern" | "dry_tuft" | "snow_tuft" => 3.0,
        "ore_coal" | "ore_copper" | "ore_iron" => 10.0,
        "vault_ore_resonite" => 25.0,
        n if n.starts_with("ore_") => 18.0,
        _ => 60.0,
    }
}

/// 自然长出来的方块。别的方块只能先摆下再挖，不算来源。
fn is_wild(name: &str) -> bool {
    const WILD: [&str; 23] = [
        "stone",
        "dirt",
        "grass",
        "sand",
        "red_sand",
        "gravel",
        "clay",
        "snow",
        "deep_stone",
        "limestone",
        "sandstone",
        "shrub",
        "grass_tuft",
        "tall_grass",
        "fern",
        "dry_tuft",
        "snow_tuft",
        "reed",
        "cattail",
        "lavender",
        "cooled_basalt",
        "specialty_red_crystal",
        "specialty_resin_vine",
    ];
    // 两种共振晶矿随库网玩法包生成在主世界地下，没装这个包时方块不掉东西给任何配方用。
    const VAULT_WILD: [&str; 2] = ["vault_ore_resonite", "vault_ore_resonite_charged"];
    const NON_HOME_WILD: [&str; 4] = [
        "ore_tungsten",
        "far_uranium",
        "far_tungsten",
        "stellar_particle",
    ];
    let n = name.trim_start_matches("base:");
    if VAULT_WILD.contains(&n) {
        return true;
    }
    if NON_HOME_WILD.contains(&n)
        || n.starts_with("vault_ore_")
        || n.starts_with("far_")
        || n.starts_with("ore_realm_")
        || n.starts_with("ore_complex_")
    {
        return false;
    }
    let log = n == "log"
        || ["birch", "pine", "redwood", "steam"]
            .iter()
            .any(|k| n == format!("log_{k}"));
    let ore = n.starts_with("ore_") && !n.starts_with("ore_root");
    WILD.contains(&n) || log || ore || n.starts_with("bloom_")
}

pub(crate) fn dig_ways(
    game: &VoxelGame,
    items: &ItemRegistry,
    ways: &mut BTreeMap<String, Vec<Way>>,
) {
    let blocks = game.registry();
    for i in 0..blocks.len() {
        let id = BlockId(i as u32);
        let Some(def) = blocks.def(id).filter(|d| is_wild(&d.name)) else {
            continue;
        };
        let Some(item) = game.bindings().drop_of(id) else {
            continue;
        };
        let need = blocks.harvest(id).filter(|r| r.min_tier > 0);
        ways.entry(items.get(item).key.clone())
            .or_default()
            .push(Way {
                how: How::Dig(id, need.map(|r| (r.kind, r.min_tier))),
                inputs: Vec::new(),
                out: 1,
                secs: dig_secs(&def.name),
            });
    }
}

pub(crate) fn recipe_ways(
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
    ways: &mut BTreeMap<String, Vec<Way>>,
) {
    for r in recipes.all() {
        let (how, secs) = match (&r.kind, r.station.as_str()) {
            (Kind::Process { time_ms, .. }, "furnace") => {
                (How::Smelt(r.id.clone()), f64::from(*time_ms) / 1000.0)
            }
            (Kind::Process { time_ms, .. }, s) => (
                How::Machine(s.to_owned(), r.id.clone()),
                f64::from(*time_ms) / 1000.0,
            ),
            _ => (How::Grid(r.id.clone()), 1.0),
        };
        ways.entry(items.get(r.output.item).key.clone())
            .or_default()
            .push(Way {
                how,
                inputs: r
                    .ingredients()
                    .iter()
                    .map(|s| (items.get(s.item).key.clone(), s.count))
                    .collect(),
                out: r.output.count,
                secs,
            });
    }
}

/// 把 `StationBook` 里的流体配方（含无输入的 source 配方与多流体输入/输出配方）记入来源表。
pub(crate) fn fluid_ways(ways: &mut BTreeMap<String, Vec<Way>>) {
    let Ok(book) = mw_play::station_book() else {
        return;
    };
    let machine = |r: &mw_items::FluidRecipe| crate::fluid::machine_of(&book, r);
    fluid_ways_from(book.fluids(), &machine, ways);
}

/// 解析流体配方集合；无输入且产出流体的视作 source 采集配方，多流体输入/输出逐个登记产物。
pub(crate) fn fluid_ways_from(
    fluids: &[mw_items::FluidRecipe],
    machine: &dyn Fn(&mw_items::FluidRecipe) -> String,
    ways: &mut BTreeMap<String, Vec<Way>>,
) {
    for r in fluids {
        if r.fluids_out.is_empty() && r.items_out.is_empty() {
            continue;
        }
        let secs = f64::from(r.time_ms.max(1)) / 1000.0;
        let is_source = r.fluids_in.is_empty() && r.items_in.is_empty();
        let mut inputs = Vec::with_capacity(r.items_in.len() + r.fluids_in.len());
        if !is_source {
            inputs.extend(r.items_in.iter().cloned());
            inputs.extend(r.fluids_in.iter().cloned());
        }
        for (fluid, ml) in &r.fluids_out {
            if *ml == 0 {
                continue;
            }
            let tag = if is_source { "fluid:src:" } else { "fluid:" };
            ways.entry(fluid.clone()).or_default().push(Way {
                how: How::Machine(machine(r), format!("{tag}{}:{fluid}", r.station)),
                inputs: inputs.clone(),
                out: *ml,
                secs,
            });
        }
        for (item, count) in &r.items_out {
            if *count == 0 {
                continue;
            }
            ways.entry(item.clone()).or_default().push(Way {
                how: How::Machine(machine(r), format!("fluid:{}:{item}", r.station)),
                inputs: inputs.clone(),
                out: *count,
                secs,
            });
        }
    }
}

/// 一炉同时出整套铸件；这里按其中一种记账，别的算白得。
pub(crate) fn cast_ways(ways: &mut BTreeMap<String, Vec<Way>>) {
    use mw_play::casting::rules::{COPPER, LAYOUTS, TIN};
    for (i, l) in LAYOUTS.iter().enumerate() {
        let tin = good_tin(i);
        let mut made: BTreeMap<&str, u32> = BTreeMap::new();
        for item in l.molds.iter().filter_map(|m| m.item) {
            *made.entry(item).or_default() += 1;
        }
        for (item, out) in made {
            ways.entry(item.to_owned()).or_default().push(Way {
                how: How::Cast(i),
                inputs: vec![(COPPER.to_owned(), l.copper), (TIN.to_owned(), tin)],
                out,
                secs: 30.0,
            });
        }
    }
}

/// 这套铸模成色合适的最少锡数。
pub fn good_tin(layout: usize) -> u32 {
    use mw_play::casting::rules::{tin_permille, LAYOUTS, MAX_TIN};
    let l = &LAYOUTS[layout];
    (1..=MAX_TIN)
        .find(|&t| (l.good.0..=l.good.1).contains(&tin_permille(l.copper, t)))
        .unwrap_or(MAX_TIN)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::FluidRecipe;

    #[test]
    fn is_wild_excludes_cross_dim_and_vault_ores() {
        for name in [
            "base:stone",
            "ore_iron",
            "base:ore_copper",
            "log_birch",
            "bloom_gold",
            "clay",
            "vault_ore_resonite",
            "base:vault_ore_resonite_charged",
        ] {
            assert!(is_wild(name), "{name} should be wild");
        }
        for name in [
            "ore_tungsten",
            "base:ore_tungsten",
            "far_uranium",
            "stellar_particle",
            "base:far_tungsten",
            "base:ore_realm_1",
            "base:ore_complex_controller_t3",
        ] {
            assert!(!is_wild(name), "{name} must not be wild");
        }
    }

    #[test]
    fn fluid_ways_parses_source_and_multi_fluid_recipes() {
        let fluids = vec![
            FluidRecipe {
                station: "pump_rig_t2".into(),
                fluids_out: vec![("crude_oil".into(), 1000)],
                time_ms: 2000,
                ..Default::default()
            },
            FluidRecipe {
                station: "air_separator_t3".into(),
                fluids_out: vec![("nitrogen".into(), 1560), ("oxygen".into(), 420)],
                time_ms: 2000,
                ..Default::default()
            },
            FluidRecipe {
                station: "electrolyzer_t4".into(),
                fluids_in: vec![("water".into(), 8000)],
                fluids_out: vec![("hydrogen".into(), 6400), ("oxygen".into(), 1600)],
                time_ms: 2000,
                ..Default::default()
            },
            FluidRecipe {
                station: "foundry_controller_t3".into(),
                fluids_in: vec![("molten_titanium".into(), 100)],
                items_out: vec![("ingot_titanium".into(), 1)],
                time_ms: 1000,
                ..Default::default()
            },
        ];
        let mut ways = BTreeMap::new();
        fluid_ways_from(&fluids, &|r| r.station.clone(), &mut ways);
        assert!(ways["crude_oil"][0].inputs.is_empty());
        assert_eq!(ways["crude_oil"][0].out, 1000);
        assert_eq!(
            ways["crude_oil"][0].how,
            How::Machine(
                "pump_rig_t2".into(),
                "fluid:src:pump_rig_t2:crude_oil".into()
            )
        );
        assert!(ways["nitrogen"][0].inputs.is_empty());
        assert_eq!(ways["oxygen"].len(), 2);
        assert_eq!(ways["hydrogen"][0].inputs, vec![("water".into(), 8000)]);
        assert_eq!(
            ways["ingot_titanium"][0].inputs,
            vec![("molten_titanium".into(), 100)]
        );
    }
}
