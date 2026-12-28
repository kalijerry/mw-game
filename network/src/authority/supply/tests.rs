//! 两个维度各一张真库网：胶囊送到、空壳回来；崩溃后按日志找回，货不多也不少。

use super::*;
use crate::authority::dim_route::tick_extra;
use crate::authority::factory::FactoryHost;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use crate::authority::pack_wire;
use crate::authority::state::refresh_publications;
use crate::authority::terrain::TerrainModule;
use mw_coord::Coord;
use mw_runtime::{ModuleSet, PackPlan, WorldConfig};
use mw_save::DirStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, NameTable, Registry, AIR};
use std::path::Path;
use std::sync::Arc;

const T5: &str = "bulk_capsule_t5";
const DEPOT: [Coord; 3] = [3, 1, 1];
const RACK: BlockPos = BlockPos::new(1, 1, 1);

/// 盘架、线、打包器或拆包器、网络核心，旁边几台不断电的电源。
fn layout(depot: &'static str) -> [(BlockPos, &'static str); 9] {
    [
        (RACK, "base:vault_rack"),
        (BlockPos::new(2, 1, 1), "base:vault_line_light"),
        (BlockPos::new(2, 2, 1), "base:vault_hub_core"),
        (BlockPos::new(3, 1, 1), depot),
        (BlockPos::new(4, 1, 1), "base:cable_t5"),
        (BlockPos::new(5, 1, 1), "base:creative_source"),
        (BlockPos::new(4, 2, 1), "base:creative_source"),
        (BlockPos::new(4, 1, 2), "base:creative_source"),
        (BlockPos::new(4, 1, 0), "base:creative_source"),
    ]
}

fn plan() -> PackPlan {
    let ids = "machine logistics structure power fluidfield blocks magic endgame vault";
    let all = mw_packs::builtin().manifests().into_iter();
    PackPlan {
        ordered: all.filter(|m| ids.split(' ').any(|i| i == m.id)).collect(),
    }
}

fn registry(plan: &PackPlan) -> Registry {
    let packs = mw_packs::builtin();
    let mut reg = Registry::new();
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        packs.register_blocks_at(plan, stage, &mut reg).unwrap();
    }
    reg
}

fn far() -> DimensionId {
    DimensionId::parse("base:nether").unwrap()
}

fn give(goods: &[(&str, u64)]) -> VaultOp {
    VaultOp::Supply(SupplyOp {
        give: goods.iter().map(|g| (g.0.to_owned(), g.1)).collect(),
        ..Default::default()
    })
}

/// 主维度放拆包器，另一个维度放打包器。
fn server(dir: &Path, fresh: bool) -> AuthorityState {
    let plan = plan();
    let reg = registry(&plan);
    let name = |i| reg.def(mw_world::BlockId(i as u32)).unwrap().name.clone();
    let names = NameTable::from_names((0..reg.len()).map(name).collect());
    let world = |depot| {
        let mut chunk = Chunk::filled(AIR);
        for (at, block) in layout(depot) {
            chunk.set(at.local(), reg.lookup(block).expect(block));
        }
        let mut set = ModuleSet::new();
        let chunks = [(ChunkPos::new(0, 0, 0), chunk)].into();
        set.add(TerrainModule::new(names.clone(), chunks));
        set.build(WorldConfig::default()).unwrap()
    };
    let mut st = AuthorityState::for_test(
        world("base:bulk_unpacker"),
        Arc::new(names.clone()),
        Arc::new(NameTable::from_names(vec!["base:plank".to_owned()])),
        Default::default(),
        Default::default(),
    );
    let (items, _) = pack_wire::build(&plan).unwrap();
    st.chests = crate::authority::chests::ChestHost::new(Arc::new(items));
    st.add_extra_dim_for_test(far(), world("base:bulk_packer"), Default::default());
    for dim in [DimensionId::main(), far()] {
        let mut store = open(&dir.join(dim.as_str().replace(':', "_")), &reg, fresh);
        if dim.is_main() {
            st.story.supply = SupplyHost::open(&mut store).unwrap();
        }
        let host = FactoryHost::for_plan(&plan, &reg, (1, 0), &mut store);
        let mut host = host.unwrap().expect("工厂");
        if fresh {
            host.plug_disk_for_test(RACK);
        }
        st.in_dim(&dim, |st| {
            st.factory = Some(host);
            st.chunk_revs.insert([0, 0, 0], 1);
            // 改一格再发布一次：区块登记为常驻。
            let line = reg.lookup("base:cable").unwrap();
            assert!(st.land_block_edits(vec![(BlockPos::new(15, 15, 15), line)]));
            refresh_publications(st).unwrap();
            st.sync_factory().unwrap();
        })
        .unwrap();
    }
    st
}

fn open(dir: &Path, reg: &Registry, fresh: bool) -> DirStore {
    match fresh {
        true => DirStore::create(dir, reg, Default::default()).unwrap(),
        false => DirStore::open(dir, reg).unwrap(),
    }
}

fn save(dir: &Path, st: &mut AuthorityState) {
    let reg = registry(&plan());
    for dim in [DimensionId::main(), far()] {
        let mut store = open(&dir.join(dim.as_str().replace(':', "_")), &reg, false);
        if dim.is_main() {
            st.story.supply.save(&mut store).unwrap();
        }
        st.in_dim(&dim, |st| {
            st.factory.as_mut().unwrap().save(&mut store).unwrap();
        })
        .unwrap();
    }
}

fn run(st: &mut AuthorityState, seconds: u64) {
    let until = st.world.now_ms() + seconds * 1_000;
    while st.world.now_ms() < until {
        st.step_world().unwrap();
        st.step_factory().unwrap();
        tick_extra(st).unwrap();
        st.step_supply().unwrap();
    }
}

fn stock(st: &mut AuthorityState, dim: &DimensionId, item: &str) -> u32 {
    st.in_dim(dim, |st| {
        let all = st.factory.as_mut().unwrap().vault_stock(DEPOT).unwrap();
        all.get(item).copied().unwrap_or(0)
    })
    .unwrap()
}

/// 供料的一头备 3,000 块铁锭和一颗胶囊，要货的一头常备 1,000 块。
fn stocked(dir: &Path) -> AuthorityState {
    let mut st = server(dir, true);
    run(&mut st, 2);
    st.in_dim(&far(), |st| {
        let goods = give(&[("iron_ingot", 3_000), (T5, 1)]);
        assert!(st.factory.as_mut().unwrap().vault_apply(DEPOT, &goods));
    })
    .unwrap();
    let at = BlockPos::new(DEPOT[0], DEPOT[1], DEPOT[2]);
    let home = st.factory.as_mut().unwrap();
    home.keep_for_test(at, "iron_ingot", 1_000);
    st
}

#[test]
fn a_capsule_feeds_the_other_dimension_and_returns() {
    let dir = tempfile::tempdir().unwrap();
    let main = DimensionId::main();
    let mut st = stocked(dir.path());
    st.quests_for_test(&[LANDED]);
    run(&mut st, 10);
    assert!(!st.quest_done_for_test(LANDED), "还在路上不算送到");
    assert_eq!(stock(&mut st, &far(), "iron_ingot"), 2_000);
    assert_eq!(stock(&mut st, &main, "iron_ingot"), 0);
    run(&mut st, 60);
    assert_eq!(stock(&mut st, &main, "iron_ingot"), 1_000);
    assert!(st.quest_done_for_test(LANDED), "送到了任务书打勾");
    assert_eq!(stock(&mut st, &far(), T5), 0);
    run(&mut st, 65);
    assert_eq!(stock(&mut st, &far(), T5), 1);
    assert_eq!(stock(&mut st, &far(), "iron_ingot"), 2_000);
    assert!(st.story.supply.trips.all().is_empty());
}

#[test]
fn a_crash_in_flight_loses_and_copies_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let logs = tempfile::tempdir().unwrap();
    let main = DimensionId::main();
    let mut before = stocked(dir.path());
    save(dir.path(), &mut before);
    before.storage.handoff = Some(HandoffLog::open(logs.path()).unwrap());
    run(&mut before, 30);
    assert_eq!(before.story.supply.trips.all().len(), 1);
    let log = before.storage.handoff.take();

    // 存档还停在发车之前：货在路上这件事只在日志里。
    let mut after = server(dir.path(), false);
    after.storage.handoff = log;
    recover(&mut after, 0).unwrap();
    assert_eq!(
        after.story.supply.trips.all(),
        before.story.supply.trips.all()
    );
    assert_eq!(stock(&mut after, &far(), "iron_ingot"), 2_000);
    assert_eq!(stock(&mut after, &far(), T5), 0);
    run(&mut after, 180);
    assert_eq!(stock(&mut after, &main, "iron_ingot"), 1_000);
    assert_eq!(stock(&mut after, &far(), "iron_ingot"), 2_000);
    assert_eq!(stock(&mut after, &far(), T5), 1);

    // 正常关服再开：账跟着存档走。
    save(dir.path(), &mut after);
    let mut third = server(dir.path(), false);
    assert_eq!(third.story.supply.rev, after.story.supply.rev);
    assert_eq!(stock(&mut third, &main, "iron_ingot"), 1_000);
}
