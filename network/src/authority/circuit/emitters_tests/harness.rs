//! `emitters_tests` 共用的权威世界测试脚手架。

use crate::authority::policy::BlastAccess;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use mw_circuit::Piece;
use mw_coord::Coord;
use mw_items::{Catalog, ItemRegistry, ItemStack};
use mw_mod_containers::dispenser::EMITTER_SLOTS;
use mw_mod_containers::{Chest, Containers};
use mw_mod_drops::{DropsModule, DropsSnapshot, DROPS_ID};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, NameTable};
use std::sync::Arc;

pub(super) fn build_items() -> Arc<ItemRegistry> {
    let data = r#"{
        "items": [
            {"key": "cobble", "name": "圆石", "category": "block", "max_stack": 64},
            {"key": "bucket", "name": "空桶", "category": "tool", "max_stack": 1},
            {"key": "bucket_water", "name": "水桶", "category": "tool", "max_stack": 1},
            {"key": "torch", "name": "火把", "category": "block", "max_stack": 64},
            {"key": "rift_igniter", "name": "裂隙引燃器", "category": "tool", "max_stack": 1},
            {"key": "boat", "name": "船", "category": "tool", "max_stack": 1},
            {"key": "cart", "name": "矿车", "category": "tool", "max_stack": 1},
            {"key": "arrow_flint", "name": "燧石箭", "category": "other", "max_stack": 64}
        ],
        "recipes": []
    }"#;
    let mut cat = Catalog::default();
    cat.append(data, data).unwrap();
    Arc::new(cat.build().unwrap().0)
}

fn block_names() -> Arc<NameTable> {
    let mut all = vec![
        "base:air".to_owned(),
        "base:stone".to_owned(),
        "base:cobble".to_owned(),
        "base:water".to_owned(),
        "base:rail".to_owned(),
        "base:chest".to_owned(),
        "base:tnt_lit".to_owned(),
    ];
    for p in Piece::all() {
        let name = p.name();
        if !all.contains(&name) {
            all.push(name);
        }
    }
    Arc::new(NameTable::from_names(all))
}

pub(super) fn make_host() -> (AuthorityState, Arc<ItemRegistry>) {
    let names = block_names();
    let item_reg = build_items();
    let item_names = Arc::new(NameTable::from_names(
        item_reg
            .ids()
            .map(|id| item_reg.get(id).key.clone())
            .collect(),
    ));
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), Chunk::default())].into(),
    ));
    set.add(DropsModule);
    let world = set
        .build(WorldConfig {
            tick_ms: 50,
            ..Default::default()
        })
        .unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names,
        item_names,
        Default::default(),
        Default::default(),
    );
    st.catalog.explicit_items = true;
    st.chests.containers = Containers::new(item_reg.clone());
    st.grants
        .grant(
            crate::authority::hash_ticket(&[1; 32]),
            mw_session::PlayerId(1),
            1,
            ChunkPos::new(0, 0, 0),
        )
        .unwrap();
    st.grants.set_blast_access(BlastAccess::Everyone);
    (st, item_reg)
}

pub(super) fn bid(st: &AuthorityState, name: &str) -> BlockId {
    let idx = st
        .catalog
        .block_names
        .iter()
        .position(|n| n == name)
        .unwrap_or_else(|| panic!("missing block {name}"));
    BlockId(idx as u32)
}

pub(super) fn set_blocks(st: &mut AuthorityState, list: &[([Coord; 3], &str)]) {
    let edits = list
        .iter()
        .map(|&([x, y, z], n)| (BlockPos::new(x, y, z), bid(st, n)))
        .collect();
    assert!(st.land_block_edits(edits));
}

pub(super) fn block_at(st: &AuthorityState, [x, y, z]: [Coord; 3]) -> String {
    let snap = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .unwrap()
        .1;
    let p = BlockPos::new(x, y, z);
    st.catalog.block_names[snap.chunks[&p.chunk()].get(p.local()).0 as usize].clone()
}

pub(super) fn drop_count(st: &AuthorityState) -> usize {
    st.world
        .snapshot_of::<DropsSnapshot>(DROPS_ID)
        .map_or(0, |(_, s)| s.drop_count)
}

pub(super) fn step(st: &mut AuthorityState, ticks: usize) {
    for _ in 0..ticks {
        st.step_world().unwrap();
        st.step_circuit().unwrap();
        st.step_emitters().unwrap();
    }
}

pub(super) fn put_emitter(
    st: &mut AuthorityState,
    reg: &Arc<ItemRegistry>,
    pos: [Coord; 3],
    block: &str,
    slots: &[(usize, &str, u32)],
) {
    set_blocks(st, &[(pos, block)]);
    let mut raw = vec![None; EMITTER_SLOTS];
    for &(i, key, count) in slots {
        raw[i] = Some(ItemStack::new(reg.id(key).unwrap(), count));
    }
    st.chests
        .containers
        .insert(pos, Chest::from_slots(raw, reg.clone()));
}

pub(super) fn slot_key(
    st: &AuthorityState,
    reg: &ItemRegistry,
    pos: [Coord; 3],
    slot: usize,
) -> Option<String> {
    let item = st.chests.containers.get(pos)?.slots()[slot]?.item;
    Some(reg.get(item).key.clone())
}

pub(super) fn slot_count(st: &AuthorityState, pos: [Coord; 3], slot: usize) -> u32 {
    st.chests
        .containers
        .get(pos)
        .and_then(|c| c.slots()[slot])
        .map_or(0, |s| s.count)
}
