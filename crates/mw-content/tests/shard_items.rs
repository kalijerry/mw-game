//! 工业分片装配：物品数、编号稳定、标识唯一、报告统计。预期数字由分片目录独立统计。

use std::collections::BTreeSet;
use std::path::Path;

use mw_content::shard::load_dir;
use mw_content::shard_items::{append_shard_items, item_key, INDUSTRY_GROUPS};
use mw_items::Catalog;

const PREFIXES: [&str; 4] = ["industry-", "power-", "logistics-", "world-"];

fn wired_entries(kind: &str) -> Vec<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/shards");
    let shards = load_dir(&dir).unwrap();
    // 接入顺序：按前缀 industry、power、logistics、world，组内按目录名升序。
    PREFIXES
        .iter()
        .flat_map(|p| shards.iter().filter(move |s| s.group.starts_with(p)))
        .flat_map(|s| s.entries.iter())
        .filter(|e| e.kind == kind)
        .map(|e| e.id.clone())
        .collect()
}

#[test]
fn group_table_matches_every_industry_directory() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/shards");
    let on_disk: BTreeSet<String> = load_dir(&dir)
        .unwrap()
        .into_iter()
        .map(|s| s.group)
        .filter(|g| PREFIXES.iter().any(|p| g.starts_with(p)))
        .collect();
    let table: BTreeSet<String> = INDUSTRY_GROUPS.iter().map(|g| g.name.to_owned()).collect();
    assert_eq!(on_disk, table);
}

#[test]
fn default_items_gain_exactly_the_shard_items_after_the_old_table() {
    let items = wired_entries("item");
    let unique: BTreeSet<&String> = items.iter().collect();
    assert_eq!(unique.len(), items.len(), "分片物品标识须唯一");
    let (reg, recipes) = mw_content::default_items().unwrap();
    // 旧表 354 项加遗迹登记的 2 项（见 legacy_catalog），再加分片物品。
    let old = 354 + 2;
    assert_eq!(reg.len(), old + items.len());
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
    assert!(recipes.all().len() > 261);
    assert!(recipes.all().iter().all(|r| !r.id.is_empty()));
}

#[test]
fn report_counts_match_independent_tallies() {
    let known = {
        let mut c = Catalog::default();
        mw_sandbox::append_items(&mut c).unwrap();
        mw_content::append_region_items(&mut c).unwrap();
        mw_machine::append_items(&mut c).unwrap();
        mw_vault::append_items(&mut c).unwrap();
        c.build().unwrap().0
    };
    let mut c = Catalog::default();
    mw_sandbox::append_items(&mut c).unwrap();
    mw_content::append_region_items(&mut c).unwrap();
    mw_machine::append_items(&mut c).unwrap();
    mw_vault::append_items(&mut c).unwrap();
    let r = append_shard_items(&mut c, &known, INDUSTRY_GROUPS).unwrap();
    assert_eq!(r.items_added, wired_entries("item").len());
    assert_eq!(r.materials_skipped, wired_entries("material").len());
    assert_eq!(r.blocks_skipped, wired_entries("block").len());
    assert_eq!(r.recipes_added, 30);
    c.build().unwrap();
}
