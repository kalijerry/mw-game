//! 工业分片装配：物品数、编号稳定、标识唯一、报告统计。应有的条目直接读分片目录与方块表，不写总数。

mod legacy_support;

use std::collections::BTreeSet;
use std::path::Path;

use legacy_support::{core_catalog, declared_items};
use mw_content::shard::load_dir;
use mw_content::shard_items::{append_shard_items, is_pack_owned, item_key, INDUSTRY_GROUPS};
use mw_items::Catalog;

const PREFIXES: [&str; 6] = [
    "industry-",
    "power-",
    "logistics-",
    "world-",
    "tools-",
    "bio-",
];
/// 暂不接入的分组：其物品在 `data/catalog` 登记册里仍记为“尚未存在”，须与登记册同批改动。
const NOT_WIRED: [&str; 1] = ["bio-misc-later"];

/// 已接入的工具类后期分组；其余工具类分组（含首版）尚未接线。
const TOOLS_WIRED: [&str; 32] = [
    "tools-animated-doors-later",
    "tools-area-builder-later",
    "tools-base-turrets-later",
    "tools-block-variants-later-1",
    "tools-block-variants-later-2",
    "tools-blueprint-later",
    "tools-catwalks-later",
    "tools-claims-and-homes-later",
    "tools-coin-exchange-later",
    "tools-display-furniture-later",
    "tools-expedition-pack-later",
    "tools-floodlights-later",
    "tools-floor-markings-later",
    "tools-guide-pages-later",
    "tools-hostile-fauna-later",
    "tools-inventory-sorting-later",
    "tools-look-at-info-later",
    "tools-map-waypoints-later",
    "tools-misc-later-1",
    "tools-misc-later-2",
    "tools-mob-variants-later",
    "tools-modular-armor-later",
    "tools-modular-tools-later",
    "tools-neutral-anger-later",
    "tools-powered-suit-later",
    "tools-puzzle-vaults-later",
    "tools-quest-guidance-later",
    "tools-reward-bags-later",
    "tools-tool-material-traits-later",
    "tools-trophies-later",
    "tools-utility-blocks-later",
    "tools-accessory-slots",
];

fn wired(group: &str) -> bool {
    let tools_later = !group.starts_with("tools-") || TOOLS_WIRED.contains(&group);
    PREFIXES.iter().any(|p| group.starts_with(p)) && tools_later && !NOT_WIRED.contains(&group)
}

fn wired_entries(kind: &str) -> Vec<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/shards");
    let shards = load_dir(&dir).unwrap();
    let retired: BTreeSet<String> = mw_content::retired_keys().collect();
    // 接入顺序即分组表顺序，与装配函数读取 INDUSTRY_GROUPS 的顺序一致。
    INDUSTRY_GROUPS
        .iter()
        .filter(|g| wired(g.name))
        .flat_map(|g| {
            shards
                .iter()
                .find(|s| s.group == g.name)
                .unwrap_or_else(|| panic!("缺少分组 {}", g.name))
                .entries
                .iter()
        })
        .filter(|e| e.kind == kind)
        // 停用条目只留在分片里，不登记成物品。
        .filter(|e| kind != "item" || !retired.contains(item_key(&e.id)))
        .map(|e| e.id.clone())
        .collect()
}

/// 已接入的 item 条目一共写了多少条配方。
fn wired_recipes() -> usize {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/shards");
    let ids: BTreeSet<String> = wired_entries("item").into_iter().collect();
    load_dir(&dir)
        .unwrap()
        .iter()
        .filter(|s| wired(s.group.as_str()))
        .filter(|s| INDUSTRY_GROUPS.iter().any(|g| g.name == s.group))
        .flat_map(|s| s.entries.iter())
        .filter(|e| e.kind == "item" && ids.contains(&e.id))
        .filter_map(|e| e.fields.get("recipes")?.as_array().map(Vec::len))
        .sum()
}

#[test]
fn group_table_matches_every_industry_directory() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/shards");
    let on_disk: BTreeSet<String> = load_dir(&dir)
        .unwrap()
        .into_iter()
        .map(|s| s.group)
        .filter(|g| wired(g))
        .collect();
    let table: BTreeSet<String> = INDUSTRY_GROUPS.iter().map(|g| g.name.to_owned()).collect();
    assert_eq!(on_disk, table);
}

#[test]
fn default_items_gain_exactly_the_shard_items_after_the_old_table() {
    let all_items = wired_entries("item");
    let unique: BTreeSet<&String> = all_items.iter().collect();
    assert_eq!(unique.len(), all_items.len(), "分片物品标识须唯一");
    // 与旧表重复的 11 个分片物品登记为别名，不占新编号。
    let (aliased, items): (Vec<_>, Vec<_>) = all_items
        .into_iter()
        .partition(|id| mw_content::shard_alias::is_alias(item_key(id)));
    assert_eq!(aliased.len(), 11);
    // 归属玩法包的 5 个物品条目（milk、egg、fodder、seed_wheat、produce_wheat）不由分片追加，由玩法包登记。
    let (owned, items): (Vec<_>, Vec<_>) = items
        .into_iter()
        .partition(|id| is_pack_owned(item_key(id)));
    assert_eq!(owned.len(), 5);
    // 浆果和遗迹材料在底座里已经有了，分片里的同名条目不再占新编号。
    let core = core_catalog().0;
    let (shared, items): (Vec<_>, Vec<_>) = items
        .into_iter()
        .partition(|id| core.id(item_key(id)).is_some());
    let shared_keys: BTreeSet<_> = shared.iter().map(|k| item_key(k)).collect();
    let expected: BTreeSet<_> = [
        "berry",
        "tool_probe_rod",
        "stone_powder",
        "mat_backfill_binder",
        "backfill",
        "drill_fluid",
        "ruin_map_item",
        "tool_rock_saw_t1",
        "tool_rock_saw_t2",
        "tool_rock_saw_t3",
        "ruin_scrap_gear",
        "ruin_scrap_motor",
        "ruin_scrap_board",
        "ruin_scrap_coil",
        "ruin_scrap_valve",
        "ruin_scrap_casing",
    ]
    .into_iter()
    .collect();
    assert_eq!(shared_keys, expected);
    let (reg, recipes) = mw_content::default_items().unwrap();
    for key in declared_items() {
        assert!(reg.id(&key).is_some(), "登记过的 {key} 没有装进物品表");
    }
    // 分片物品紧接在底座、地区、机器、库网之后。
    let old = core_catalog().0.len();
    let mut keys = BTreeSet::new();
    for (i, id) in items.iter().enumerate() {
        let key = item_key(id);
        assert!(keys.insert(key.to_owned()));
        let got = reg.id(key).unwrap_or_else(|| panic!("缺少 {key}"));
        assert_eq!(
            got.0 as usize,
            old + i,
            "{key} 应接在旧表之后并保持分片顺序"
        );
    }
    for (alias, target) in mw_content::shard_alias::SHARD_ALIASES {
        let (a, t) = (reg.id(alias), reg.id(target));
        assert!(t.is_some() && a == t, "{alias} 应解析为旧物品 {target}");
        assert!(t.unwrap().0 < old as u32, "{target} 应是旧表物品");
    }
    assert!(recipes.all().iter().all(|r| !r.id.is_empty()));
}

#[test]
fn report_counts_match_independent_tallies() {
    let known = core_catalog().0;
    let mut c = Catalog::default();
    mw_sandbox::append_items(&mut c).unwrap();
    mw_content::append_region_items(&mut c).unwrap();
    mw_machine::append_items(&mut c).unwrap();
    mw_vault::append_items(&mut c).unwrap();
    let r = append_shard_items(&mut c, &known, INDUSTRY_GROUPS).unwrap();
    assert_eq!(r.aliased, 11);
    // 物品条目 = 全部 item 条目 - 11 个别名 - 5 个归属玩法包的条目（milk、egg、fodder、seed_wheat、produce_wheat）
    // - 底座已有的浆果和 15 件遗迹材料。
    assert_eq!(r.items_added, wired_entries("item").len() - 11 - 5 - 16);
    // 方块的放置物品：分片前没有同名物品的机器壳和物流方块各一个，重名的只登记一次。
    let mut taken: BTreeSet<String> = wired_entries("item")
        .iter()
        .map(|id| item_key(id).to_owned())
        .collect();
    let mut fresh = |key: &String| known.id(key).is_none() && taken.insert(key.clone());
    let shells = mw_content::shard_blocks::shell_blocks().unwrap();
    let shells = shells.iter().filter(|b| fresh(&b.key)).count();
    assert_eq!(r.shell_items_added, shells);
    let logistics = mw_content::logistics_blocks::logistics_blocks();
    let logistics = logistics.iter().filter(|b| fresh(&b.key)).count();
    assert_eq!(r.logistics_items_added, logistics);
    assert_eq!(r.materials_skipped, wired_entries("material").len());
    assert_eq!(r.blocks_skipped, wired_entries("block").len());
    // 分片里写的配方一条不落：不是接进来就是按原因记为跳过；钨的板、齿轮、杆改由铸造厂热成形，不接。
    // 总数直接读分片，加配方不用改这里；删了哪条由 known_recipes.txt 核对。
    let skipped: usize = r.recipes_skipped.values().sum();
    assert_eq!(r.recipes_added + skipped + 3, wired_recipes());
    assert!(r.recipes_added > 0);
    // 每个新机器壳一条配方，创造电源、天然矿石和炼钢中间态不给。走工作台的是哪些，见 shell_machines 测试。
    // 其余各类配方有没有少，由 known_recipes.txt 核对。
    assert_eq!(
        r.shell_recipes.workbench + r.shell_recipes.assembler,
        shells - mw_content::shard_items::NOT_CRAFTED.len()
    );
    // 工位无暂定平衡：三代晶片各 1 条。
    assert_eq!(r.recipes_skipped.get("工位无暂定平衡").copied(), Some(3));
    assert_eq!(r.recipes_skipped.get("配方格式不符").copied(), Some(1));
    c.build().unwrap();
}
