use super::HusbandryServer;
use crate::authority::state::AuthorityState;
use crate::authority::TerrainModule;
use mw_mod_containers::{supply_stock, Chest, Containers};
use mw_mod_husbandry::host::*;
use mw_runtime::local::Interval;
use mw_runtime::{MemoryStore, ModuleSet, PackPlan, WorldConfig};
use mw_world::{BlockId, Chunk, ChunkPos, Coord, LocalPos, NameTable};
use std::collections::BTreeMap;
use std::sync::Arc;

const TROUGH: [Coord; 3] = [3, 5, 5];
const FEED_BOX: [Coord; 3] = [5, 5, 5];
const OUT_BOX: [Coord; 3] = [1, 5, 5];

/// 只给出一头待认领乳牛的宿主，用来造出有牲畜的畜栏。
struct OneCow;
impl PastureHost for OneCow {
    fn loaded(&self, _: PenPos) -> bool {
        true
    }
    fn seed(&self) -> u64 {
        1
    }
    fn cell(&self, _: PenPos) -> Option<Cell> {
        Some(Cell::Other)
    }
    fn strays(&self) -> Vec<Stray> {
        vec![Stray {
            id: 1,
            species: ANIMAL_DAIRY_KIND.into(),
            pos_mm: [3_500, 5_000, 5_500],
        }]
    }
    fn spawn(&mut self, _: &str, _: [Coord; 3]) -> Option<u64> {
        None
    }
    fn drop_item(&mut self, _: PenPos, _: &str, _: u32) {}
    fn auto_collect(&self) -> bool {
        false
    }
}

fn rig() -> AuthorityState {
    let names = ["base:air", TROUGH_BLOCK, FEEDER_BLOCK, COLLECTOR_BLOCK];
    let names = Arc::new(NameTable::from_names(
        names.iter().map(|s| s.to_string()).collect(),
    ));
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(3, 5, 5), BlockId(1));
    chunk.set(LocalPos::new(4, 5, 5), BlockId(2));
    chunk.set(LocalPos::new(2, 5, 5), BlockId(3));
    let mut set = ModuleSet::new();
    let chunks = BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]);
    set.add(TerrainModule::new((*names).clone(), chunks));
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names.clone(),
        Default::default(),
        Default::default(),
    );
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    catalog.append(ITEMS_JSON, RECIPES_JSON).unwrap();
    catalog
        .append(
            r#"{"items":[{"key":"feed_mix","name":"配合饲料","category":"material"}]}"#,
            r#"{"recipes":[]}"#,
        )
        .unwrap();
    if !catalog.has_item(FLEECE_ITEM) {
        catalog
            .append(FLEECE_ITEM_JSON, r#"{"recipes":[]}"#)
            .unwrap();
    }
    let items = Arc::new(catalog.build().unwrap().0);
    let ordered = mw_packs::builtin().manifests().into_iter();
    let ordered = ordered
        .filter(|m| m.id == mw_mod_husbandry::MANIFEST.id)
        .collect();
    let mut store = MemoryStore::default();
    st.husbandry = HusbandryServer::open(
        &PackPlan { ordered },
        &mut store,
        &items,
        names.names(),
        1,
        0,
    )
    .unwrap();
    st.chests.containers = Containers::new(items.clone());
    for at in [FEED_BOX, OUT_BOX] {
        let empty = Chest::from_slots(vec![None; 9], items.clone());
        st.chests.containers.insert(at, empty);
    }
    let mut host = HusbandryHost::new();
    host.use_idle(TROUGH, 0);
    host.step(0, &[], Interval { from: 0, to: 0 }, &mut OneCow);
    st.husbandry.as_mut().unwrap().host = host;
    st
}

fn stock(st: &AuthorityState, at: [Coord; 3], key: &str) -> u32 {
    let found = supply_stock(&st.chests.containers, &[at]);
    found.get(key).copied().unwrap_or(0)
}

#[test]
fn a_feeder_draws_from_its_chest_and_a_collector_fills_its_chest() {
    let mut st = rig();
    for key in ["fodder", "feed_mix"] {
        let boxes = &[FEED_BOX];
        let put = mw_mod_containers::supply_put(&st.chests.containers, boxes, key, 1);
        st.chests.commit(put.unwrap(), 0);
    }
    st.tend_pens().unwrap();
    assert_eq!(stock(&st, FEED_BOX, "feed_mix"), 0, "配合饲料先用");
    assert_eq!(stock(&st, FEED_BOX, "fodder"), 1);
    // 槽里还有料时不再取。
    st.tend_pens().unwrap();
    assert_eq!(stock(&st, FEED_BOX, "fodder"), 1);

    let pens = st.husbandry.as_mut().unwrap();
    pens.host.step(
        60_000,
        &[],
        Interval {
            from: 0,
            to: 60_000,
        },
        &mut OneCow,
    );
    let made = pens.host.produced(TROUGH);
    assert_eq!(made[0].0, "milk");
    st.tend_pens().unwrap();
    assert_eq!(stock(&st, OUT_BOX, "milk"), made[0].1);
    assert!(st
        .husbandry
        .as_ref()
        .unwrap()
        .host
        .produced(TROUGH)
        .is_empty());
}
