//! 终局机器（致密压缩机、星核燃料合成器）接进运转：机器登记、配方数量与能耗。
//! 期望值由分片说明与暂定平衡独立推导，不取自实现：
//! - 压缩机五档、功率 4（每 50 毫秒耗 4 份）：铁 10000 锭、100 秒，耗能 100000 / 50 × 4 = 8000；
//!   金 2000 锭、20 秒，耗能 1600；石英 5000 粉、50 秒，耗能 4000。
//!   玄武岩 5000 粉、50 秒，耗能同石英 4000；13 种矿料的致密核都能在这里做出。
//! - 玄武岩粉是新登记的物品：压碎机（一档、功率 1）粉碎 1 块冷却玄武岩出 2 份，暂定 4 秒，
//!   耗能 4000 / 50 × 1 = 80。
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
fn dense_compressor_makes_every_dense_core() {
    let g = catalog();
    let (items, recipes) = &g;
    let key = |i| items.get(i).key.clone();
    let made: Vec<String> = recipes
        .all()
        .iter()
        .filter(|r| r.station == "dense_compressor")
        .map(|r| key(r.output.item))
        .collect();
    // 每种产物恰好一条配方；以后加配方不用改这里，下面这些核一种都不能少。
    let unique: std::collections::BTreeSet<_> = made.iter().map(String::as_str).collect();
    assert_eq!(made.len(), unique.len(), "致密压缩机配方产物重复：{made:?}");
    for ore in [
        "iron",
        "gold",
        "quartz",
        "basalt",
        "coal",
        "copper",
        "lead",
        "nickel",
        "red_crystal",
        "resin",
        "sulfur",
        "tin",
        "zinc",
    ] {
        let core = format!("dense_core_{ore}");
        assert!(unique.contains(core.as_str()), "缺少 {core}");
    }
    let (ins, ms, energy, out) = recipe_of(&g, "shardm_endgame_dense_dense_core_iron");
    assert_eq!(ins, [("iron_ingot".to_owned(), 10_000)]);
    assert_eq!((ms, energy), (100_000, 8_000));
    assert_eq!(out, ("dense_core_iron".to_owned(), 1));
    let (ins, ms, energy, _) = recipe_of(&g, "shardm_endgame_dense_dense_core_gold");
    assert_eq!(ins, [("ingot_gold".to_owned(), 2_000)]);
    assert_eq!((ms, energy), (20_000, 1_600));
    let (ins, ms, energy, _) = recipe_of(&g, "shardm_endgame_dense_dense_core_quartz");
    assert_eq!(ins, [("powder_quartz".to_owned(), 5_000)]);
    assert_eq!((ms, energy), (50_000, 4_000));
    let (ins, ms, energy, out) = recipe_of(&g, "shardm_endgame_dense_dense_core_basalt");
    assert_eq!(ins, [("basalt_dust".to_owned(), 5_000)]);
    assert_eq!((ms, energy), (50_000, 4_000));
    assert_eq!(out, ("dense_core_basalt".to_owned(), 1));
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
