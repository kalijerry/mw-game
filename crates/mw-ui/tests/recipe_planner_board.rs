//! 产线算料规划器目标看板汇总、编解码与书签校验集成测试。

use mw_items::bom::{IngredientPool, StockSource};
use mw_ui::recipe_planner::{
    build_plan_tree, build_target_board, prune_stale_bookmark_paths, validate_bookmark_store,
    BoardError, PlanBookmark, PlanBookmarkStore, PlanOptions, PlannerCatalog, PlannerRecipe,
    PlannerRes, StoreIssue, TargetBoard, MAX_BOARD_NAME_BYTES, MAX_TARGET_BOARD_BYTES,
    TARGET_BOARD_VERSION,
};

fn item(key: &str) -> PlannerRes {
    PlannerRes::Item(key.to_owned())
}

fn fluid(key: &str) -> PlannerRes {
    PlannerRes::Fluid(key.to_owned())
}

fn test_catalog() -> PlannerCatalog {
    let mut cat = PlannerCatalog::default();
    cat.push_recipe(PlannerRecipe {
        id: "r_ingot_std".to_owned(),
        station: "smelter".to_owned(),
        min_tier: 1,
        inputs: vec![(item("ore"), 2)],
        output: (item("ingot"), 1),
        byproducts: vec![],
        time_ms: 1000,
        energy: 10,
    });
    cat.push_recipe(PlannerRecipe {
        id: "r_ingot_wet".to_owned(),
        station: "wash_mill".to_owned(),
        min_tier: 2,
        inputs: vec![(item("ore"), 1), (fluid("water"), 100)],
        output: (item("ingot"), 1),
        byproducts: vec![(item("slag"), 1)],
        time_ms: 2000,
        energy: 20,
    });
    cat.push_recipe(PlannerRecipe {
        id: "r_plate".to_owned(),
        station: "press".to_owned(),
        min_tier: 1,
        inputs: vec![(item("ingot"), 2)],
        output: (item("plate"), 1),
        byproducts: vec![],
        time_ms: 500,
        energy: 5,
    });
    cat.push_recipe(PlannerRecipe {
        id: "r_gear".to_owned(),
        station: "bench".to_owned(),
        min_tier: 1,
        inputs: vec![(item("plate"), 2)],
        output: (item("gear"), 1),
        byproducts: vec![],
        time_ms: 800,
        energy: 8,
    });
    cat
}

#[test]
fn target_board_aggregates_pinned_only_and_dedups_shared_pool() {
    let cat = test_catalog();
    let mut pool = IngredientPool::new();
    pool.add_item(StockSource::PlayerMain, "ore", 5);

    let mut store = PlanBookmarkStore::default();
    let mut p1 = PlanBookmark::new("锭计划", item("ingot"), 2);
    p1.pinned_hud = true;
    store.upsert(p1).expect("upsert p1");

    let mut p2 = PlanBookmark::new("板计划", item("plate"), 1);
    p2.pinned_hud = true;
    store.upsert(p2).expect("upsert p2");

    let unpinned = PlanBookmark::new("忽略项", item("gear"), 10);
    store.upsert(unpinned).expect("upsert unpinned");

    let board = build_target_board(&store, &cat, &pool);
    assert_eq!(board.version, TARGET_BOARD_VERSION);
    assert_eq!(board.entries.len(), 2);
    // p1 需要 4 ore（库存 5 -> 无缺口）；p2 需要 4 ore（库存 5 -> 单项无缺口）
    assert!(board.entries[0].is_ready());
    assert!(board.entries[1].is_ready());
    // 合并后总需求 8 ore，共享库存 5 -> 净缺口 3
    assert_eq!(board.shortage_count(), 1);
    assert_eq!(board.total_shortages[0].res, item("ore"));
    assert_eq!(board.total_shortages[0].gross_need, 8);
    assert_eq!(board.total_shortages[0].have, 5);
    assert_eq!(board.total_shortages[0].net_shortage, 3);
}

#[test]
fn target_board_json_roundtrip_and_version_limit() {
    let cat = test_catalog();
    let pool = IngredientPool::new();
    let mut store = PlanBookmarkStore::default();
    let mut bm = PlanBookmark::new("湿法锭", item("ingot"), 3);
    bm.pinned_hud = true;
    bm.set_recipe_override("ingot", "r_ingot_wet");
    bm.toggle_checked("ingot");
    store.upsert(bm).expect("upsert");

    let board = build_target_board(&store, &cat, &pool);
    assert_eq!(board.entries[0].progress_percent(), 100);
    let json = board.encode_json().expect("encode board");
    let decoded = TargetBoard::decode_json(&json).expect("decode board");
    assert_eq!(decoded, board);

    let bad_ver = serde_json::json!({
        "version": TARGET_BOARD_VERSION + 1,
        "entries": [],
        "total_shortages": [],
        "total_time_ms": 0,
        "total_energy": 0,
        "peak_power": 0,
        "has_cycle": false
    })
    .to_string();
    assert!(matches!(
        TargetBoard::decode_json(&bad_ver),
        Err(BoardError::UnsupportedVersion { .. })
    ));

    let too_big = " ".repeat(MAX_TARGET_BOARD_BYTES + 1);
    assert!(matches!(
        TargetBoard::decode_json(&too_big),
        Err(BoardError::PayloadTooLarge { .. })
    ));
}

#[test]
fn validate_store_reports_name_count_and_catalog_issues() {
    let cat = test_catalog();
    let mut store = PlanBookmarkStore::default();
    store
        .bookmarks
        .push(PlanBookmark::new("   ", item("ore"), 1));
    store.bookmarks.push(PlanBookmark {
        name: "a".repeat(MAX_BOARD_NAME_BYTES + 1),
        target: item("plate"),
        count: 0,
        recipe_overrides: std::collections::BTreeMap::from([(
            "ingot".to_owned(),
            "missing_recipe".to_owned(),
        )]),
        reuse_held_stock: true,
        pinned_hud: false,
        collapsed_nodes: std::collections::BTreeSet::new(),
        checked_steps: std::collections::BTreeSet::new(),
    });
    store
        .bookmarks
        .push(PlanBookmark::new("dup", item("plate"), 1));
    store
        .bookmarks
        .push(PlanBookmark::new("dup", item("plate"), 1));

    let issues = validate_bookmark_store(&store, &cat);
    assert!(issues
        .iter()
        .any(|i| matches!(i, StoreIssue::EmptyName { index: 0 })));
    assert!(issues
        .iter()
        .any(|i| matches!(i, StoreIssue::NameTooLong { index: 1, .. })));
    assert!(issues
        .iter()
        .any(|i| matches!(i, StoreIssue::UnknownTargetRecipe { .. })));
    assert!(issues
        .iter()
        .any(|i| matches!(i, StoreIssue::ZeroCount { .. })));
    assert!(issues
        .iter()
        .any(|i| matches!(i, StoreIssue::UnknownOverride { .. })));
    assert!(issues
        .iter()
        .any(|i| matches!(i, StoreIssue::DuplicateName { name } if name == "dup")));
}

#[test]
fn prune_stale_paths_keeps_only_live_tree_paths() {
    let cat = test_catalog();
    let pool = IngredientPool::new();
    let mut bm = PlanBookmark::new("齿轮", item("gear"), 1);
    bm.toggle_collapsed("gear/0:plate");
    bm.toggle_collapsed("gear/9:ghost");
    bm.toggle_checked("gear");
    bm.toggle_checked("old/path");

    let tree = build_plan_tree(
        &cat,
        bm.target.clone(),
        bm.count,
        &pool,
        &PlanOptions::default(),
    );
    let removed = prune_stale_bookmark_paths(&mut bm, &tree);
    assert_eq!(removed, 2);
    assert!(bm.collapsed_nodes.contains("gear/0:plate"));
    assert!(bm.checked_steps.contains("gear"));
    assert!(!bm.collapsed_nodes.contains("gear/9:ghost"));
    assert!(!bm.checked_steps.contains("old/path"));
}
