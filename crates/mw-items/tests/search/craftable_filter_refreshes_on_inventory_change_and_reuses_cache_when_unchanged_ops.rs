//! 从 `search` 拆出：`craftable_filter_refreshes_on_inventory_change_and_reuses_cache_when_unchanged`、`variant_groups_fold_expand_and_auto_expand_on_search`。

use super::*;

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
