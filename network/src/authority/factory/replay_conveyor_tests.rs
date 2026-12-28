//! 服务端的传送带与机械臂：风轮带动，货从源箱经带进目的箱，各检查点上现场运行与
//! “存档状态 + 日志重放”得到同一份账，且三处相加始终是最初的件数。

use super::domain_tests::{host_state_with, plan, registry};
use super::FactoryHost;
use crate::authority::chests::ChestHost;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use crate::authority::pack_wire;
use crate::authority::terrain::TerrainSnapshot;
use mw_coord::Coord;
use mw_items::ItemStack;
use mw_mod_containers::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

const SRC: BlockPos = BlockPos::new(10, 1, 1);
const DEST: BlockPos = BlockPos::new(15, 1, 1);
const COUNT: u32 = 8;
const CHECKPOINTS: [u64; 4] = [1_300, 1_700, 2_900, 9_000];

const fn at(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

const LAYOUT: [(&str, BlockPos); 7] = [
    ("base:chest", SRC),
    ("base:robot_arm:west", at(11, 1, 1)),
    ("base:conveyor:west", at(12, 1, 1)),
    ("base:conveyor:west", at(13, 1, 1)),
    ("base:robot_arm:west", at(14, 1, 1)),
    ("base:chest", DEST),
    ("base:wind_hub", at(12, 1, 2)),
];

fn arr(p: BlockPos) -> [Coord; 3] {
    [p.x, p.y, p.z]
}

fn line_host() -> FactoryHost {
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    FactoryHost::open(&registry(), items, &recipes, 1, None, 0).expect("factory")
}

fn snapshot() -> TerrainSnapshot {
    let reg = registry();
    let mut chunk = Chunk::filled(AIR);
    for (name, pos) in LAYOUT {
        let block = reg.lookup(name).unwrap_or_else(|| panic!("缺少 {name}"));
        chunk.set(pos.local(), block);
    }
    TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    }
}

fn server_chests() -> Containers {
    let items = Arc::new(pack_wire::build(&plan()).unwrap().0);
    let dust = items.id("copper_dust").unwrap();
    let mut c = Containers::new(items);
    let mut src = vec![None; 27];
    src[0] = Some(ItemStack::new(dust, COUNT));
    c.set_slots(arr(SRC), src);
    c.set_slots(arr(DEST), vec![None; 27]);
    c
}

/// （源箱，目的箱，带上和爪里）。
fn totals(host: &mut FactoryHost, chests: &Containers) -> (u32, u32, u32) {
    let dust = host
        .state_mut()
        .industry
        .items()
        .id("copper_dust")
        .unwrap()
        .0;
    let count = |p: BlockPos| chests.get(arr(p)).unwrap().count_of(dust);
    (count(SRC), count(DEST), host.pipe_cargo().len() as u32)
}

#[test]
fn a_server_line_delivers_and_replays_to_the_same_ledger() {
    let mut server = server_chests();
    let mut live = line_host();
    let mut seen = BTreeMap::new();
    let terrain = snapshot();
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    for now in (0..=9_000).step_by(100) {
        live.step_chests(&terrain, &revs, now, &mut server).unwrap();
        if CHECKPOINTS.contains(&now) {
            let t = totals(&mut live, &server);
            assert_eq!(t.0 + t.1 + t.2, COUNT, "{now} 毫秒：不丢不复制");
            seen.insert(now, t);
        }
    }
    assert!(seen[&1_700].2 > 0, "有货在带上");
    assert_eq!(seen[&9_000], (0, COUNT, 0), "最后全部到目的箱");

    for (&when, &want) in &seen {
        let dir = tempfile::tempdir().unwrap();
        let mut log = HandoffLog::open(dir.path()).unwrap();
        log.beat(when).unwrap();
        let mut st = host_state_with(Some(line_host()), &LAYOUT);
        let items = pack_wire::build(&plan()).unwrap().0;
        st.chests = ChestHost::new(Arc::new(items));
        let fresh = server_chests();
        for p in [SRC, DEST] {
            let slots = fresh.get(arr(p)).unwrap().slots().to_vec();
            st.chests.containers.set_slots(arr(p), slots);
        }
        st.sync_factory().unwrap();
        st.storage.handoff = Some(log);
        recover(&mut st, 0).unwrap();
        let host = st.dim.factory.as_mut().unwrap();
        assert_eq!(totals(host, &st.dim.chests.containers), want, "{when} 毫秒");
    }
}

#[test]
fn a_cobble_maker_fills_a_chest_without_any_drive() {
    let dest = arr(DEST);
    let terrain = {
        let reg = registry();
        let mut chunk = Chunk::filled(AIR);
        for (name, pos) in [
            ("base:cobble_maker:west", at(14, 1, 1)),
            ("base:chest", DEST),
        ] {
            let block = reg.lookup(name).unwrap_or_else(|| panic!("缺少 {name}"));
            chunk.set(pos.local(), block);
        }
        TerrainSnapshot {
            log: Default::default(),
            placements: 0,
            chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
        }
    };
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    let mut chests = server_chests();
    let mut live = line_host();
    let cobble = live.state_mut().industry.items().id("cobble").unwrap().0;
    for now in (0..=20_000).step_by(100) {
        live.step_chests(&terrain, &revs, now, &mut chests).unwrap();
        // 刷石机不改地形。
        assert!(live.take_looks().is_empty());
    }
    // 每两秒一块，头一个间隔和最后在手里的那块不算整数，只核对大致产量。
    let got = chests.get(dest).unwrap().count_of(cobble);
    assert!((8..=10).contains(&got), "20 秒进箱 {got} 块");
}

#[test]
fn a_cobble_maker_feeds_any_touching_chest_and_prefers_its_nozzle() {
    let reg = registry();
    let run = |chests_at: &[BlockPos]| -> Vec<u32> {
        let mut chunk = Chunk::filled(AIR);
        let maker = reg.lookup("base:cobble_maker:west").unwrap();
        chunk.set(at(14, 1, 1).local(), maker);
        for pos in chests_at {
            chunk.set(pos.local(), reg.lookup("base:chest").unwrap());
        }
        let terrain = TerrainSnapshot {
            log: Default::default(),
            placements: 0,
            chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
        };
        let revs = BTreeMap::from([([0, 0, 0], 1)]);
        let items = pack_wire::build(&plan()).unwrap().0;
        let mut chests = Containers::new(Arc::new(items));
        let mut live = line_host();
        let cobble = live.state_mut().industry.items().id("cobble").unwrap().0;
        for now in (0..=20_000).step_by(100) {
            live.step_chests(&terrain, &revs, now, &mut chests).unwrap();
            live.take_looks();
        }
        let got = |p: &BlockPos| chests.get(arr(*p)).map_or(0, |c| c.count_of(cobble));
        chests_at.iter().map(got).collect()
    };
    // 出料口在 +x；放置者那一侧（-x）和头顶也要出货。
    assert!(run(&[at(13, 1, 1)])[0] >= 8);
    assert!(run(&[at(14, 2, 1)])[0] >= 8);
    let both = run(&[at(13, 1, 1), at(15, 1, 1)]);
    assert_eq!(both[0], 0);
    assert!(both[1] >= 8);
}
