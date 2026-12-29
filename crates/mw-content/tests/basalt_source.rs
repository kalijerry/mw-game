//! 超越时代的冷却玄武岩要能用已有机器持续产出，玄武岩粉和净粉不再靠手挖熔岩遇水方块。

use mw_content::survival::{reachable_from, HOME_RAW, PLANT_CHIPS};
use mw_items::Kind;

#[test]
fn cooled_basalt_has_an_automated_machine_source() {
    let (items, recipes) = mw_content::endgame_items().unwrap();
    let key = |id| items.get(id).key.as_str();

    let make = recipes
        .get("shardm_endgame_cooled_basalt")
        .expect("缺少冷却玄武岩自动来源配方");
    assert_eq!(make.station, "furnace_t2");
    assert!(items.id(&make.station).is_some(), "缺少二档熔炉物品");
    assert_eq!(key(make.output.item), "cooled_basalt");
    assert_eq!(make.output.count, 1);
    let Kind::Process {
        inputs,
        time_ms,
        energy,
    } = &make.kind
    else {
        panic!("冷却玄武岩自动来源应为机器加工配方");
    };
    let in_keys: Vec<_> = inputs.iter().map(|s| (key(s.item), s.count)).collect();
    assert_eq!(in_keys, vec![("stone", 1)]);
    // 独立推导：furnace_t2 功率档为 1，每 50 ms 耗 1 份，4000 ms 耗 80 份。
    assert_eq!((*time_ms, *energy), (4_000, 80));

    let crush = recipes
        .get("shardm_endgame_crush_basalt")
        .expect("缺少玄武岩粉粉碎配方");
    assert_eq!(crush.station, "crusher");
    assert_eq!(key(crush.output.item), "basalt_dust");
    assert_eq!(crush.output.count, 2);
}

#[test]
fn cooled_basalt_chain_is_reachable_without_mining_basalt_or_stone() {
    let (items, recipes) = mw_content::endgame_items().unwrap();
    let raw: Vec<&str> = HOME_RAW
        .split_whitespace()
        .filter(|&k| k != "stone")
        .chain(PLANT_CHIPS.split_whitespace())
        .collect();
    assert!(!raw.contains(&"cooled_basalt"));
    assert!(!raw.contains(&"basalt_dust"));
    assert!(!raw.contains(&"stone"));

    let have = reachable_from(&items, &recipes, raw, |_| true).unwrap();
    for item in ["stone", "cooled_basalt", "basalt_dust", "clean_basalt"] {
        assert!(have.contains(item), "不手挖冷却玄武岩时不可达：{item}");
    }
}
