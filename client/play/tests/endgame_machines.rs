//! 终局机器（致密压缩机、星核燃料合成器）接进运转：机器登记、配方数量与能耗。
//! 期望值由分片说明与暂定平衡独立推导，不取自实现：
//! - 压缩机五档、功率 4（每 50 毫秒耗 4 份）：10000 锭压一个粗致密坯、100 秒，耗能 100000 / 50 × 4 = 8000。
//!   致密核改由分级压机和约束烧结炉出，压缩机只剩核架要的五种粗坯。
//! - 玄武岩粉：压碎机（一档、功率 1）粉碎 1 块冷却玄武岩出 2 份，暂定 4 秒，耗能 4000 / 50 × 1 = 80。
//! - 合成器六档、功率 6：100 份原料 + 1 份微粒得 50 份燃料，暂定 20 秒，耗能 20000 / 50 × 6 = 2400。
#![cfg(feature = "factory")]

mod bare;
use bare::{catalog, placed};
use mw_items::{ItemRegistry, Kind, RecipeRegistry};

/// (输入物品键与数量, 工时, 能耗, 产物键与数量)
type Row = (Vec<(String, u32)>, u32, u32, (String, u32));

fn recipe_of(g: &(ItemRegistry, RecipeRegistry), id: &str) -> Row {
    let (items, recipes) = g;
    let r = recipes.get(id).unwrap_or_else(|| panic!("缺少配方 {id}"));
    let Kind::Process {
        inputs,
        time_ms,
        energy,
    } = &r.kind
    else {
        panic!("{id} 应是设备加工配方");
    };
    let key = |i| items.get(i).key.clone();
    (
        inputs.iter().map(|s| (key(s.item), s.count)).collect(),
        *time_ms,
        *energy,
        (key(r.output.item), r.output.count),
    )
}

#[test]
fn dense_compressor_only_makes_the_five_frame_compacts() {
    let g = catalog();
    let (items, recipes) = &g;
    let made: std::collections::BTreeSet<_> = recipes
        .all()
        .iter()
        .filter(|r| r.station == "dense_compressor")
        .map(|r| items.get(r.output.item).key.clone())
        .filter(|k| k != "compressed_ash")
        .collect();
    let ores = ["iron", "copper", "tin", "zinc", "nickel"];
    assert_eq!(made, ores.map(|k| format!("bulk_compact_{k}")).into());
    for ore in ores {
        let (ins, ms, energy, out) = recipe_of(&g, &format!("shardm_endgame_bulk_compact_{ore}"));
        let ingot = match ore {
            "iron" | "copper" => format!("{ore}_ingot"),
            _ => format!("ingot_{ore}"),
        };
        assert_eq!(ins, [(ingot, 10_000)]);
        assert_eq!((ms, energy), (100_000, 8_000));
        assert_eq!(out, (format!("bulk_compact_{ore}"), 1));
    }
}

/// 致密核只能走分级压制和约束烧结，配方表里一条直达的都没有。
#[test]
fn no_recipe_makes_a_dense_core_directly() {
    let (items, recipes) = &catalog();
    for prefix in ["dense_core_", "bearing_core_", "thermal_core_"] {
        for r in recipes.all() {
            let key = &items.get(r.output.item).key;
            if key == "dense_core_unsealer" {
                continue;
            }
            assert!(!key.starts_with(prefix), "{} 直接出 {key}", r.id);
        }
    }
}

#[test]
fn basalt_dust_comes_from_crushing_cooled_basalt() {
    let g = catalog();
    let (ins, ms, energy, out) = recipe_of(&g, "shardm_endgame_crush_basalt");
    assert_eq!(ins, [("cooled_basalt".to_owned(), 1)]);
    assert_eq!((ms, energy), (4_000, 80));
    assert_eq!(out, ("basalt_dust".to_owned(), 2));
}

#[test]
fn star_fuel_synthesizer_makes_fifty_fuel_from_feedstock_and_a_particle() {
    let g = catalog();
    let (ins, ms, energy, out) = recipe_of(&g, "shardm_endgame_star_fuel");
    assert_eq!(
        ins,
        [
            ("star_fuel_feedstock".to_owned(), 100),
            ("stellar_particle".to_owned(), 1)
        ]
    );
    assert_eq!((ms, energy), (20_000, 2_400));
    assert_eq!(out, ("star_core_fuel".to_owned(), 50));
}

#[test]
fn placed_endgame_machines_register_with_the_industry() {
    let names = ["dense_compressor", "star_fuel_synthesizer"];
    let (ind, at) = placed(&names);
    for (n, at) in names.iter().zip(at) {
        assert!(ind.is_machine(at), "{n} 没有登记到工业侧");
    }
}
