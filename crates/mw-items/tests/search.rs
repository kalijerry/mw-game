//! 配方图鉴纯规则检索语法、安全有界正则、可合成筛选缓存与变体折叠单测。

use std::collections::{BTreeMap, BTreeSet};

use mw_items::search::{
    build_catalog_slots, build_meta_table, collect_groups, filter_and_sort, BoundedRegex,
    CatalogSlot, CatalogSort, CraftabilityCache, CraftableFilter, RegexError, SearchQuery,
    MAX_REGEX_LEN,
};
use mw_items::{Inventory, ItemRegistry, ItemStack, RecipeRegistry};

fn sample_catalog() -> (ItemRegistry, RecipeRegistry) {
    let items_json = r#"{
        "items": [
            {"key": "iron_ore", "name": "铁矿石", "category": "material"},
            {"key": "iron_ingot", "name": "铁锭", "category": "material"},
            {"key": "iron_gear", "name": "铁齿轮", "category": "material"},
            {"key": "factory:motor", "name": "工业马达", "category": "device"},
            {"key": "vault:disk_t1", "name": "一级存储盘", "category": "device"},
            {"key": "vault:disk_t2", "name": "二级存储盘", "category": "device"},
            {"key": "iron_pickaxe", "name": "铁镐", "category": "tool", "max_stack": 1,
                "tool": {"kind": "pickaxe", "tier": 2, "speed_pct": 250, "max_durability": 200}},
            {"key": "brick_red", "name": "红砖", "category": "block"},
            {"key": "brick_blue", "name": "蓝砖", "category": "block"},
            {"key": "brick_green", "name": "绿砖", "category": "block"}
        ]
    }"#;
    let recipes_json = r#"{
        "recipes": [
            {"id": "smelt_iron", "station": "smelter", "inputs": [["iron_ore", 1]], "output": ["iron_ingot", 1], "time_ms": 1000, "energy": 10},
            {"id": "make_gear", "station": "workbench", "shapeless": ["iron_ingot", "iron_ingot"], "output": ["iron_gear", 1]},
            {"id": "make_motor", "station": "workbench", "shapeless": ["iron_gear", "iron_ingot"], "output": ["factory:motor", 1]},
            {"id": "make_pick", "station": "hand", "shapeless": ["iron_ingot"], "output": ["iron_pickaxe", 1]}
        ]
    }"#;
    let items = ItemRegistry::from_json(items_json).expect("valid items");
    let recipes = RecipeRegistry::from_json(&items, recipes_json).expect("valid recipes");
    (items, recipes)
}

fn sample_meta(items: &ItemRegistry, recipes: &RecipeRegistry) -> Vec<mw_items::ItemSearchMeta> {
    build_meta_table(
        items,
        recipes,
        &[],
        |id| match items.get(id).key.as_str() {
            "iron_ingot" => "Iron Ingot / 铁锭".into(),
            "factory:motor" => "Heavy Duty Motor".into(),
            _ => items.get(id).name.clone(),
        },
        |id| match items.get(id).key.as_str() {
            "factory:motor" => "High torque rotary drive".into(),
            "iron_pickaxe" => "Mines hard stone quickly".into(),
            _ => String::new(),
        },
    )
}

fn keys(reg: &ItemRegistry, ids: &[mw_items::ItemId]) -> Vec<String> {
    ids.iter().map(|&id| reg.get(id).key.clone()).collect()
}

#[test]
fn query_supports_all_prefixes_boolean_ops_phrases_and_bilingual_names() {
    let (items, recipes) = sample_catalog();
    let meta = sample_meta(&items, &recipes);
    let inv = Inventory::new(9);
    let mut cache = CraftabilityCache::default();
    let run = |raw: &str, cache: &mut CraftabilityCache| {
        let q = SearchQuery::parse(raw);
        keys(
            &items,
            &filter_and_sort(
                &items,
                &recipes,
                &inv,
                &meta,
                &q,
                CraftableFilter::All,
                CatalogSort::Registry,
                &[],
                cache,
            ),
        )
    };

    assert_eq!(run("铁锭", &mut cache), vec!["iron_ingot"]);
    assert_eq!(run("IRON INGOT", &mut cache), vec!["iron_ingot"]);
    assert_eq!(run("@factory", &mut cache), vec!["factory:motor"]);
    assert_eq!(
        run("@vault", &mut cache),
        vec!["vault:disk_t1", "vault:disk_t2"]
    );
    assert_eq!(run("#pickaxe", &mut cache), vec!["iron_pickaxe"]);
    assert_eq!(run("$torque", &mut cache), vec!["factory:motor"]);
    assert_eq!(run("=smelter", &mut cache), vec!["iron_ingot"]);
    assert_eq!(run("=hand", &mut cache), vec!["iron_pickaxe"]);
    assert_eq!(
        run("=workbench", &mut cache),
        vec!["factory:motor", "iron_gear"]
    );
    assert_eq!(
        run("iron -ore -pickaxe", &mut cache),
        vec!["iron_gear", "iron_ingot"]
    );
    assert_eq!(
        run("@factory | =smelter", &mut cache),
        vec!["factory:motor", "iron_ingot"]
    );
    assert_eq!(run("\"heavy duty\"", &mut cache), vec!["factory:motor"]);
    assert_eq!(
        run("/^brick_(red|blue)$/", &mut cache),
        vec!["brick_blue", "brick_red"]
    );
}

#[test]
fn malformed_queries_and_adversarial_regex_degrade_gracefully_in_linear_time() {
    let (items, recipes) = sample_catalog();
    let meta = sample_meta(&items, &recipes);
    let inv = Inventory::new(9);
    let mut cache = CraftabilityCache::default();

    // 未闭合引号、空管道、孤立取反、空前缀均不 panic。
    for raw in [
        "",
        "   ",
        "| | |",
        "-",
        "@ # $ =",
        "\"heavy duty",
        "/iron",
        "iron |",
    ] {
        let q = SearchQuery::parse(raw);
        let _ = filter_and_sort(
            &items,
            &recipes,
            &inv,
            &meta,
            &q,
            CraftableFilter::All,
            CatalogSort::Registry,
            &[],
            &mut cache,
        );
    }
    assert!(SearchQuery::parse("\"heavy duty").matches(
        items.get(items.id("factory:motor").unwrap()),
        &meta[items.id("factory:motor").unwrap().0 as usize],
    ));

    // 超长正则拒绝编译并在查询中优雅降级。
    let too_long = "a".repeat(MAX_REGEX_LEN + 1);
    assert_eq!(BoundedRegex::compile(&too_long), Err(RegexError::TooLong));
    let long_q = SearchQuery::parse(&format!("/{too_long}/"));
    assert!(filter_and_sort(
        &items,
        &recipes,
        &inv,
        &meta,
        &long_q,
        CraftableFilter::All,
        CatalogSort::Registry,
        &[],
        &mut cache,
    )
    .is_empty());

    // 灾难性回溯攻击模式在 Thompson NFA + 步数上限下立即返回。
    let evil = BoundedRegex::compile("(a+)+b").expect("bounded nfa compiles");
    let stress = "a".repeat(200);
    assert!(!evil.is_match(&stress));
    assert!(evil.is_match(&format!("{stress}b")));
}

#[test]
fn craftable_filter_refreshes_on_inventory_change_and_reuses_cache_when_unchanged() {
    let (items, recipes) = sample_catalog();
    let meta = sample_meta(&items, &recipes);
    let ore = items.id("iron_ore").unwrap();
    let mut inv = Inventory::new(9);
    let mut cache = CraftabilityCache::default();
    let empty_q = SearchQuery::parse("");

    // 背包只有 3 块铁矿石：铁锭可一步直做；铁齿轮(需2铁锭)和铁镐(需1铁锭)与工业马达(需3铁锭)均可连锁做出。
    inv.set(0, Some(ItemStack::new(ore, 3)));
    let direct = filter_and_sort(
        &items,
        &recipes,
        &inv,
        &meta,
        &empty_q,
        CraftableFilter::DirectOnly,
        CatalogSort::Registry,
        &[],
        &mut cache,
    );
    assert_eq!(keys(&items, &direct), vec!["iron_ingot"]);
    let count1 = cache.recomputes();

    // 背包未变化，再次查询直接复用缓存。
    let direct2 = filter_and_sort(
        &items,
        &recipes,
        &inv,
        &meta,
        &empty_q,
        CraftableFilter::DirectOnly,
        CatalogSort::Registry,
        &[],
        &mut cache,
    );
    assert_eq!(direct, direct2);
    assert_eq!(cache.recomputes(), count1);

    // 切换到连锁可做：能做出铁锭、铁镐、铁齿轮、工业马达。
    let chain = filter_and_sort(
        &items,
        &recipes,
        &inv,
        &meta,
        &empty_q,
        CraftableFilter::ChainOnly,
        CatalogSort::Registry,
        &[],
        &mut cache,
    );
    assert_eq!(
        keys(&items, &chain),
        vec!["iron_pickaxe", "factory:motor", "iron_gear", "iron_ingot"]
    );
    let count2 = cache.recomputes();
    let _ = filter_and_sort(
        &items,
        &recipes,
        &inv,
        &meta,
        &empty_q,
        CraftableFilter::ChainOnly,
        CatalogSort::Registry,
        &[],
        &mut cache,
    );
    assert_eq!(cache.recomputes(), count2, "连锁态背包未变不得重算");

    // 减少到 2 块铁矿石：立即刷新，工业马达(需 3 铁锭)不再满足，铁齿轮(需 2 铁锭)仍满足。
    inv.set(0, Some(ItemStack::new(ore, 2)));
    let chain_less = filter_and_sort(
        &items,
        &recipes,
        &inv,
        &meta,
        &empty_q,
        CraftableFilter::ChainOnly,
        CatalogSort::Registry,
        &[],
        &mut cache,
    );
    assert_eq!(
        keys(&items, &chain_less),
        vec!["iron_pickaxe", "iron_gear", "iron_ingot"]
    );
    assert!(cache.recomputes() > count2);
}

#[test]
fn variant_groups_fold_expand_and_auto_expand_on_search() {
    let (items, _) = sample_catalog();
    let all: Vec<_> = items.ids().collect();
    let explicit = BTreeMap::new();
    let groups = collect_groups(&items, &all, &explicit);
    assert_eq!(groups.len(), 2, "vault:disk 与 brick 应各自聚为一组");

    let mut expanded = BTreeSet::new();
    let collapsed = build_catalog_slots(&items, &all, &explicit, &expanded, false);
    assert!(collapsed.len() < all.len(), "折叠后格子数应缩减");
    assert!(collapsed.iter().any(|s| matches!(
        s,
        CatalogSlot::CollapsedGroup { group_key, count: 3, .. } if group_key == "brick"
    )));

    // 展开指定分组后，该组 3 个砖块全部展开。
    expanded.insert("brick".into());
    let opened = build_catalog_slots(&items, &all, &explicit, &expanded, false);
    assert_eq!(opened.len(), collapsed.len() + 2);
    assert_eq!(
        opened
            .iter()
            .filter(|s| s.group_key() == Some("brick"))
            .count(),
        3
    );

    // 搜索命中时自动展开，无需手动点击展开状态。
    let auto = build_catalog_slots(&items, &all, &explicit, &BTreeSet::new(), true);
    assert_eq!(auto.len(), all.len());
}
