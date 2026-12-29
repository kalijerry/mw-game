//! 算料书签序列化与配方筛选反查单元测试。

use super::tests::{item, sample_catalog};
use super::{
    filter_recipes, recipes_using_item, PlanBookmark, PlanBookmarkError, PlanBookmarkStore,
    RecipeFilter, MAX_PLAN_BOOKMARKS, PLAN_BOOKMARK_VERSION,
};

#[test]
fn bookmark_store_roundtrip_and_limits() {
    let mut store = PlanBookmarkStore::default();
    let mut bm = PlanBookmark::new("核心产线", item("core"), 4);
    bm.set_recipe_override("ingot", "r_ingot_wet");
    bm.pinned_hud = true;
    assert!(bm.toggle_collapsed("core/0:frame"));
    assert!(bm.toggle_checked("core/0:frame/0:plate"));
    store.upsert(bm).expect("upsert");

    let json = store.encode_json().expect("encode");
    let decoded = PlanBookmarkStore::decode_json(&json).expect("decode");
    assert_eq!(decoded, store);
    assert_eq!(decoded.pinned().len(), 1);
    assert!(decoded.bookmarks[0]
        .collapsed_nodes
        .contains("core/0:frame"));
    assert!(decoded.bookmarks[0]
        .checked_steps
        .contains("core/0:frame/0:plate"));

    // 切换取消勾选
    let mut bm2 = decoded.bookmarks[0].clone();
    assert!(!bm2.toggle_checked("core/0:frame/0:plate"));

    // 不受支持的版本号报错
    let bad_ver = serde_json::json!({
        "version": PLAN_BOOKMARK_VERSION + 1,
        "bookmarks": []
    })
    .to_string();
    assert!(matches!(
        PlanBookmarkStore::decode_json(&bad_ver),
        Err(PlanBookmarkError::UnsupportedVersion { .. })
    ));

    // 超出条数上限报错
    let mut full = PlanBookmarkStore::default();
    for i in 0..MAX_PLAN_BOOKMARKS {
        full.upsert(PlanBookmark::new(format!("p{i}"), item("ore"), 1))
            .expect("within limit");
    }
    assert!(matches!(
        full.upsert(PlanBookmark::new("overflow", item("ore"), 1)),
        Err(PlanBookmarkError::TooManyBookmarks { .. })
    ));
}

#[test]
fn filter_and_reverse_use_lookup() {
    let cat = sample_catalog();
    let fluid_filter = RecipeFilter {
        has_fluid: Some(true),
        has_byproduct: Some(true),
        min_tier: Some(2),
        ..Default::default()
    };
    let found = filter_recipes(&cat, &fluid_filter);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, "r_ingot_wet");

    let ore_uses = recipes_using_item(&cat, "ore", &RecipeFilter::default());
    assert_eq!(ore_uses.len(), 2);

    let smelter_uses = recipes_using_item(
        &cat,
        "ore",
        &RecipeFilter {
            station: Some("smelter".to_owned()),
            ..Default::default()
        },
    );
    assert_eq!(smelter_uses.len(), 1);
    assert_eq!(smelter_uses[0].id, "r_ingot_std");
}
