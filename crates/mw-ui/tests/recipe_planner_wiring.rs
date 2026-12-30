//! 配方查询与产线算料规划器跨模块集成测试。
//! 串联书签增删/折叠/剪枝、多步原料/流体/工时/耗电汇总、环路与非法输入拒绝及看板同步。

use std::collections::{BTreeMap, BTreeSet};

use mw_items::bom::{IngredientPool, StockSource};
use mw_ui::recipe_planner::{
    build_plan_tree, build_target_board, prune_stale_bookmark_paths, summarize_ledger,
    validate_bookmark_store, BoardError, PlanBookmark, PlanBookmarkError, PlanBookmarkStore,
    PlanOptions, PlannerCatalog, PlannerRecipe, PlannerRes, StoreIssue, TargetBoard,
    MAX_BOARD_NAME_BYTES, MAX_PLAN_BOOKMARKS, MAX_TARGET_BOARD_BYTES, PLAN_BOOKMARK_VERSION,
    TARGET_BOARD_VERSION,
};

fn item(k: &str) -> PlannerRes {
    PlannerRes::Item(k.to_owned())
}

fn parse_res(tok: &str) -> (PlannerRes, u64) {
    let (key, amt) = tok.split_once('*').expect("key*amt");
    let res = match key.strip_prefix("f:") {
        Some(f) => PlannerRes::Fluid(f.into()),
        None => item(key),
    };
    (res, amt.parse().expect("u64"))
}

fn parse_catalog(spec: &str) -> PlannerCatalog {
    let mut cat = PlannerCatalog::default();
    for line in spec.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let f: Vec<&str> = line.split('|').collect();
        let list = |s: &str| {
            s.split(',')
                .filter(|t| !t.is_empty())
                .map(parse_res)
                .collect()
        };
        cat.push_recipe(PlannerRecipe {
            id: f[0].into(),
            station: f[1].into(),
            min_tier: f[2].parse().unwrap(),
            inputs: list(f[3]),
            output: (item(f[4]), 1),
            byproducts: list(f[5]),
            time_ms: f[6].parse().unwrap(),
            energy: f[7].parse().unwrap(),
        });
    }
    cat
}

const MAIN_SPEC: &str = "
r_ingot_std|smelter|1|ore*2|ingot||2000|40
r_ingot_wet|wash_mill|2|ore*1,f:coolant*100|ingot|slag*1|1000|120
r_plate|press|1|ingot*2|plate||1500|60
r_frame|assembler|2|plate*3|frame||3000|90
r_module|assembler|3|frame*2|module||4000|200
";

#[test]
fn bookmark_store_upsert_remove_collapse_and_override_prune() {
    let (cat, pool) = (parse_catalog(MAIN_SPEC), IngredientPool::new());
    let mut store = PlanBookmarkStore::default();
    let mut bm = PlanBookmark::new("模块产线", item("module"), 0);
    assert_eq!(bm.count, 1);
    bm.pinned_hud = true;
    assert!(bm.toggle_collapsed("module/0:frame"));
    assert!(bm.toggle_checked("module/0:frame/0:plate"));
    assert!(bm.toggle_checked("stale/node"));
    store.upsert(bm).unwrap();
    store
        .upsert(PlanBookmark::new("临时", item("plate"), 2))
        .unwrap();
    assert_eq!(store.bookmarks.len(), 2);
    assert!(store.remove("临时") && !store.remove("临时"));

    let mut updated = store.bookmarks[0].clone();
    updated.count = 2;
    updated.set_recipe_override("ingot", "r_ingot_wet");
    store.upsert(updated).unwrap();
    let opts = PlanOptions {
        recipe_overrides: store.bookmarks[0].recipe_overrides.clone(),
        ..Default::default()
    };
    let tree = build_plan_tree(&cat, item("module"), 2, &pool, &opts);
    let b = &mut store.bookmarks[0];
    assert_eq!(prune_stale_bookmark_paths(b, &tree), 1);
    assert!(b.collapsed_nodes.contains("module/0:frame"));
    assert!(b.checked_steps.contains("module/0:frame/0:plate"));
    assert!(!b.checked_steps.contains("stale/node"));

    let j1 = store.encode_json().unwrap();
    assert_eq!(j1, store.encode_json().unwrap());
    assert_eq!(PlanBookmarkStore::decode_json(&j1).unwrap(), store);
}

#[test]
fn multistep_tree_ledger_with_fluids_byproducts_energy_and_time() {
    let cat = parse_catalog(MAIN_SPEC);
    let mut pool = IngredientPool::new();
    pool.add_item(StockSource::PlayerMain, "frame", 1);
    pool.add_item(StockSource::VaultStock, "ore", 10);
    pool.add_fluid(StockSource::VaultStock, "coolant", 200);
    let mut opts = PlanOptions::default();
    opts.recipe_overrides
        .insert("ingot".into(), "r_ingot_wet".into());

    // 复用中间产物：1 module -> 2 frame(扣1) -> 1 frame -> 3 plate -> 6 ingot
    let tree = build_plan_tree(&cat, item("module"), 1, &pool, &opts);
    let l = summarize_ledger(&tree, &pool);
    assert!(!tree.has_cycle && !l.has_cycle);
    assert_eq!(
        (l.raw_items[0].gross_need, l.raw_items[0].net_shortage),
        (6, 0)
    );
    assert_eq!(
        (l.fluids[0].gross_need, l.fluids[0].net_shortage),
        (600, 400)
    );
    assert_eq!(l.byproducts, vec![(item("slag"), 6)]);
    assert_eq!(l.shortage_count, 1);
    assert_eq!(
        (l.total_time_ms, l.total_energy, l.peak_power),
        (17_500, 1_190, 210)
    );
    assert_eq!(l.stations["assembler"].max_tier, 3);
    assert_eq!(l.stations["wash_mill"].runs, 6);

    opts.reuse_held_stock = false;
    let f = summarize_ledger(
        &build_plan_tree(&cat, item("module"), 1, &pool, &opts),
        &pool,
    );
    assert_eq!(
        (f.raw_items[0].gross_need, f.raw_items[0].net_shortage),
        (12, 2)
    );
    opts.max_depth = 1;
    let shallow = build_plan_tree(&cat, item("module"), 1, &pool, &opts);
    assert!(shallow.nodes.iter().any(|n| n.depth_limited));
}

#[test]
fn cycle_missing_recipe_and_invalid_inputs_are_rejected() {
    let cyc = parse_catalog(
        "r_a|reactor|3|beta*1,catalyst*1|alpha|beta*1|1000|100\n\
         r_b|reactor|3|alpha*1|beta||1000|100",
    );
    let pool = IngredientPool::new();
    let tree = build_plan_tree(&cyc, item("alpha"), 0, &pool, &PlanOptions::default());
    assert!(tree.nodes[0].gross_need == 1 && tree.has_cycle);
    assert_eq!(tree.cycle_paths, vec![vec!["alpha", "beta", "alpha"]]);
    assert!(summarize_ledger(&tree, &pool).has_cycle);

    let mut cyc_store = PlanBookmarkStore::default();
    let mut bm = PlanBookmark::new("回环测试", item("alpha"), 1);
    bm.pinned_hud = true;
    cyc_store.upsert(bm).unwrap();
    let b = build_target_board(&cyc_store, &cyc, &pool);
    assert!(b.has_cycle && !b.entries[0].is_ready() && !b.all_ready());

    let mut bad = PlanBookmarkStore::default();
    bad.bookmarks.push(PlanBookmark::new("   ", item("ore"), 1));
    bad.bookmarks.push(PlanBookmark {
        name: "x".repeat(MAX_BOARD_NAME_BYTES + 1),
        target: item("plate"),
        count: 0,
        recipe_overrides: BTreeMap::from([("ingot".into(), "missing".into())]),
        reuse_held_stock: true,
        pinned_hud: false,
        collapsed_nodes: BTreeSet::new(),
        checked_steps: BTreeSet::new(),
    });
    for _ in 0..2 {
        bad.bookmarks
            .push(PlanBookmark::new("dup", item("plate"), 1));
    }
    let issues = validate_bookmark_store(&bad, &parse_catalog(MAIN_SPEC));
    for ok in [
        issues
            .iter()
            .any(|i| matches!(i, StoreIssue::EmptyName { index: 0 })),
        issues
            .iter()
            .any(|i| matches!(i, StoreIssue::NameTooLong { index: 1, .. })),
        issues
            .iter()
            .any(|i| matches!(i, StoreIssue::UnknownTargetRecipe { .. })),
        issues
            .iter()
            .any(|i| matches!(i, StoreIssue::ZeroCount { .. })),
        issues
            .iter()
            .any(|i| matches!(i, StoreIssue::UnknownOverride { .. })),
        issues
            .iter()
            .any(|i| matches!(i, StoreIssue::DuplicateName { name } if name == "dup")),
    ] {
        assert!(ok);
    }

    let bv = format!(
        r#"{{"version":{},"bookmarks":[]}}"#,
        PLAN_BOOKMARK_VERSION + 1
    );
    let tv = format!(
        r#"{{"version":{},"entries":[],"total_shortages":[],"total_time_ms":0,"total_energy":0,"peak_power":0,"has_cycle":false}}"#,
        TARGET_BOARD_VERSION + 1
    );
    assert!(matches!(
        PlanBookmarkStore::decode_json("{bad"),
        Err(PlanBookmarkError::InvalidJson(_))
    ));
    assert!(matches!(
        PlanBookmarkStore::decode_json(&bv),
        Err(PlanBookmarkError::UnsupportedVersion { .. })
    ));
    assert!(matches!(
        TargetBoard::decode_json(&tv),
        Err(BoardError::UnsupportedVersion { .. })
    ));
    assert!(matches!(
        TargetBoard::decode_json(&" ".repeat(MAX_TARGET_BOARD_BYTES + 1)),
        Err(BoardError::PayloadTooLarge { .. })
    ));

    let mut full = PlanBookmarkStore::default();
    for i in 0..MAX_PLAN_BOOKMARKS {
        full.upsert(PlanBookmark::new(format!("bm-{i}"), item("ingot"), 1))
            .unwrap();
    }
    let ov = PlanBookmark::new("ov", item("ingot"), 1);
    assert!(matches!(
        full.upsert(ov),
        Err(PlanBookmarkError::TooManyBookmarks { .. })
    ));
}

#[test]
fn target_board_syncs_progress_shared_pool_and_roundtrip() {
    let cat = parse_catalog(MAIN_SPEC);
    let mut pool = IngredientPool::new();
    pool.add_item(StockSource::PlayerMain, "ore", 5);
    pool.add_fluid(StockSource::VaultStock, "coolant", 250);
    let mut store = PlanBookmarkStore::default();
    let mut a = PlanBookmark::new("湿法锭", item("ingot"), 2);
    a.pinned_hud = true;
    a.set_recipe_override("ingot", "r_ingot_wet");
    let mut b = PlanBookmark::new("压板", item("plate"), 1);
    b.pinned_hud = true;
    b.toggle_checked("plate");
    for bm in [a, b, PlanBookmark::new("未钉住", item("module"), 4)] {
        store.upsert(bm).unwrap();
    }

    let board = build_target_board(&store, &cat, &pool);
    assert_eq!(
        (board.entries.len(), board.entries[1].progress_percent()),
        (2, 50)
    );
    // 共享库存仅扣减一次：2 ore + 4 ore = 6 ore，库存 5 -> 缺 1
    assert_eq!(
        (
            board.shortage_count(),
            board.total_shortages[0].net_shortage
        ),
        (1, 1)
    );
    // 单项各自均被共享库存覆盖，但合并后 total_shortages 仍有净缺口 1
    assert!(board.all_ready());

    let j1 = board.encode_json().unwrap();
    let decoded = TargetBoard::decode_json(&j1).unwrap();
    assert_eq!(j1, board.encode_json().unwrap());
    assert_eq!(decoded, board);
    assert_eq!(decoded.encode_json().unwrap(), j1);

    store.bookmarks[0].pinned_hud = false;
    store.bookmarks[1].toggle_checked("plate/0:ingot");
    let synced = build_target_board(&store, &cat, &pool);
    assert_eq!(
        (synced.entries.len(), synced.entries[0].progress_percent()),
        (1, 100)
    );
    assert_eq!(synced.shortage_count(), 0);
    assert!(synced.all_ready());
}
