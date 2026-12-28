use super::*;
use crate::authority::chests::ChestHost;
use crate::authority::state::AuthorityState;
use mw_coord::coord;
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_containers::Chest;
use mw_session::PlayerId;
use mw_sites::{CHEST_AQUEDUCT_VAULT, CHEST_BEACON_SUPPLY, CHEST_FISHERY_MAIN, FRONTIER_PRESET};
use mw_world::NameTable;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

fn chest_registry(keys: impl IntoIterator<Item = &'static str>) -> Arc<ItemRegistry> {
    let mut unique = BTreeSet::new();
    for key in keys {
        unique.insert(key);
    }
    unique.insert("stone");
    let items: Vec<serde_json::Value> = unique
        .into_iter()
        .map(|key| {
            serde_json::json!({
                "key": key,
                "name": key,
                "category": "material",
                "max_stack": 64
            })
        })
        .collect();
    let text = serde_json::json!({ "items": items }).to_string();
    Arc::new(ItemRegistry::from_json(&text).unwrap())
}

fn state_for_loot(seed: i64, pos: [Coord; 3], kind: FrontierChestKind) -> AuthorityState {
    let ext = mw_sites::SitePackExt::default();
    let site_id = chest_site_id(seed, pos);
    let keys = resolve_frontier_loot(FRONTIER_PRESET, seed, site_id, kind, &ext)
        .into_iter()
        .map(|e| e.item);
    let items = chest_registry(keys);
    let world = mw_runtime::ModuleSet::new()
        .build(mw_runtime::WorldConfig {
            tick_ms: 50,
            threads: 1,
            ..Default::default()
        })
        .unwrap();
    let blocks = Arc::new(NameTable::from_names(Vec::new()));
    let item_names = Arc::new(NameTable::from_names(Vec::new()));
    let pubs = Arc::new(RwLock::new(BTreeMap::new()));
    let mut st = AuthorityState::for_test(world, blocks, item_names, pubs, BTreeMap::new());
    st.server.world_info = (seed, mw_sites::SITE_VERSION, FRONTIER_PRESET.to_owned());
    st.chests = ChestHost::new(items);
    st
}

#[test]
fn maybe_fill_on_open_fills_once_marks_dirty_and_is_idempotent() {
    let seed = 2026_i64;
    let pos = [coord(16), coord(64), coord(32)];
    let kind = FrontierChestKind::Tower {
        chest_tag: CHEST_BEACON_SUPPLY,
    };
    let mut st = state_for_loot(seed, pos, kind);
    assert!(st.chests.clone_clean());

    let first = maybe_fill_on_open(&mut st, pos, kind).unwrap();
    assert!(matches!(first, LootFillOutcome::Filled(n) if n > 0));
    assert!(!st.chests.clone_clean(), "首次填充后应标脏以便落盘");
    let filled_snapshot = st.chests.containers.get(pos).unwrap().keyed();

    let second = maybe_fill_on_open(&mut st, pos, kind).unwrap();
    assert_eq!(second, LootFillOutcome::AlreadyFilled);
    assert_eq!(
        st.chests.containers.get(pos).unwrap().keyed(),
        filled_snapshot
    );

    // 清空后再次打开也不得二次刷物。
    st.chests.containers.set_slots(pos, vec![None; CHEST_SLOTS]);
    let third = maybe_fill_on_open(&mut st, pos, kind).unwrap();
    assert_eq!(third, LootFillOutcome::AlreadyFilled);
    assert!(st
        .chests
        .containers
        .get(pos)
        .unwrap()
        .slots()
        .iter()
        .all(Option::is_none));
}

#[test]
fn maybe_fill_on_open_does_not_overwrite_player_items() {
    let seed = 99_i64;
    let pos = [coord(32), coord(48), coord(64)];
    let kind = FrontierChestKind::Hut {
        chest_tag: CHEST_FISHERY_MAIN,
    };
    let mut st = state_for_loot(seed, pos, kind);
    let items = Arc::clone(st.chests.items());
    let stone_id = items.id("stone").unwrap();

    let mut chest = Chest::new(CHEST_SLOTS, items);
    chest.set_slot(0, Some(ItemStack::new(stone_id, 7)));
    st.chests.containers.insert(pos, chest);
    let before = st.chests.containers.get(pos).unwrap().keyed();

    let out = maybe_fill_on_open(&mut st, pos, kind).unwrap();
    assert_eq!(out, LootFillOutcome::AlreadyOccupied);
    assert!(st.chests.loot_ledger.is_filled(pos));
    assert_eq!(st.chests.containers.get(pos).unwrap().keyed(), before);
}

#[test]
fn chest_query_answer_fills_registered_frontier_chest_once() {
    let seed = 42_i64;
    let pos = [coord(8), coord(64), coord(8)];
    let kind = FrontierChestKind::Dungeon {
        archetype: 1,
        room_tag: CHEST_AQUEDUCT_VAULT,
    };
    let mut st = state_for_loot(seed, pos, kind);
    st.chests.loot_chests.insert(pos, kind);

    let ticket = [7u8; 32];
    let chunk = crate::authority::command::chunk_of_block(&pos);
    st.grants
        .grant(
            crate::authority::grants::hash_ticket(&ticket),
            PlayerId(1),
            1,
            chunk,
        )
        .unwrap();

    let first_snap = crate::authority::chest_query::answer(&mut st, &ticket, pos).unwrap();
    assert!(
        first_snap.data.is_some(),
        "首次开箱查询应返回已填充的战利品容器"
    );
    assert!(st.chests.loot_ledger.is_filled(pos));
    assert!(!st.chests.loot_chests.contains_key(&pos));
    assert!(!st.chests.clone_clean());
    let filled_snapshot = st.chests.containers.get(pos).unwrap().keyed();

    // 重复查询不刷物、不改变容器内容。
    let second_snap = crate::authority::chest_query::answer(&mut st, &ticket, pos).unwrap();
    assert_eq!(second_snap, first_snap);
    assert_eq!(
        st.chests.containers.get(pos).unwrap().keyed(),
        filled_snapshot
    );
}
