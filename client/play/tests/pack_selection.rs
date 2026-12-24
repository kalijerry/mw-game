//! 存档里记下的玩法包组合怎么读、默认物品按什么次序排。
//! 开档、记录、降级拒开与休眠的服务端用例在 `network/tests/authority_packs.rs` 与 `authority_pack_records.rs`。

use mw_pack_host::ACTIVE_KEY;
use mw_play::{read_saved_pack_config, resolve_pack_plan, SAVED_PACKS_RECORD_KEY};
use mw_save::{DirStore, WorldMeta};

#[test]
fn saved_selection_preview_honors_explicit_empty() {
    let path = std::env::temp_dir().join(format!("mw-select-preview-{}", std::process::id()));
    let mut meta = WorldMeta::default();
    meta.records.insert(ACTIVE_KEY.into(), String::new());
    meta.records.insert(
        SAVED_PACKS_RECORD_KEY.into(),
        "farm@9.0.0,other@0.1.0".into(),
    );
    DirStore::create(path.clone(), &mw_world::Registry::new(), meta).unwrap();
    assert!(resolve_pack_plan(&read_saved_pack_config(&path))
        .unwrap()
        .is_empty());
    std::fs::remove_dir_all(path).unwrap();
}

#[cfg(all(feature = "farm", feature = "combat", feature = "husbandry"))]
#[test]
fn default_items_keep_the_pack_order() {
    let (defaults, _) = mw_play::default_items().unwrap();
    let index = |key| {
        defaults
            .ids()
            .position(|id| defaults.get(id).key == key)
            .unwrap()
    };
    assert!(index(mw_play::WOODEN_HOE) < index(mw_play::FODDER_ITEM));
    assert!(index(mw_play::FODDER_ITEM) < index(mw_play::WOODEN_SWORD));
}
