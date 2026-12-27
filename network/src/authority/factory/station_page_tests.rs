//! 联机玩家右键发电站控制台和港口调度台：服务端按镜像世界认出它们，回各自的页面。

use super::domain_tests::{plan, registry_of, whole_plan};
use super::FactoryHost;
use crate::authority::{chests::ChestHost, pack_wire, terrain::TerrainSnapshot};
use mw_factory_host::MachineWindow;
use mw_packs::{SitePage, SiteValue};
use mw_runtime::PackPlan;
use mw_save::DirStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

const DESK: BlockPos = BlockPos::new(8, 8, 8);

/// 只在 [`DESK`] 放了一个 `block` 的服务端。
fn host_with(block: &str) -> FactoryHost {
    host_in(&plan(), block)
}

fn host_in(plan: &PackPlan, block: &str) -> FactoryHost {
    let reg = registry_of(plan);
    let items = Arc::new(pack_wire::build(plan).unwrap().0);
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    let mut host = FactoryHost::for_plan(plan, &reg, (1, 0), &mut store)
        .unwrap()
        .unwrap();
    let mut chests = ChestHost::new(items);
    let mut chunk = Chunk::filled(AIR);
    chunk.set(DESK.local(), reg.lookup(block).unwrap());
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 1,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    host.step_chests(&snap, &revs, 0, &mut chests.containers)
        .unwrap();

    host
}

#[test]
fn a_remote_player_opens_the_dock_office_and_sees_its_route_buttons() {
    let host = host_with("base:dock_office_t4");
    let page = SitePage::decode(&host.window_for([8, 8, 8], |_| true).unwrap()).unwrap();
    assert_eq!(page.kind, "dock");
    let state = SiteValue::Key("dock_no_route".into());
    assert_eq!(page.rows[0], ("dock_state".into(), state));
    let keys: Vec<_> = page.actions.iter().map(|a| &*a.key).collect();
    assert_eq!(keys, ["lane:1", "lane:10"]);
    assert!(mw_packs::has_site_page("base:dock_office_t4"));
}

#[test]
fn a_remote_player_opens_the_console_and_only_the_console() {
    let host = host_with("base:control_console");
    let bytes = host.window_for([8, 8, 8], |_| true).unwrap();
    let page = SitePage::decode(&bytes).unwrap();
    assert_eq!(page.kind, "station");
    let none = SiteValue::Key("station_none".into());
    assert_eq!(page.rows, [("station_state".into(), none)]);
    assert!(host.window_for([8, 9, 8], |_| true).is_none());
    assert!(mw_packs::has_site_page("base:control_console"));
}

/// 压机和跃迁门自己也是机器：窗口里要附着专用页面，否则玩家只看得到“没有配方”。
#[test]
fn a_remote_player_opens_the_press_and_the_gate_on_their_own_pages() {
    for (block, kind, put) in [
        (
            "base:gravity_press",
            "gravity_press",
            "put:compressed_ash:4",
        ),
        (
            "base:warp_gate_core",
            "warp_gate",
            "put:warp_sector_bearing_a:1",
        ),
    ] {
        let host = host_in(&whole_plan(), block);
        let bytes = host.window_for([8, 8, 8], |_| true).unwrap();
        let window = MachineWindow::decode(&bytes).unwrap();
        let page = SitePage::decode(&window.page).unwrap();
        assert_eq!(page.kind, kind);
        assert!(
            page.actions.iter().any(|a| a.key == put),
            "{block} 缺 {put}"
        );
    }
}

#[test]
fn a_remote_player_opens_a_launch_pad_and_sees_what_is_missing() {
    let host = host_in(&whole_plan(), "base:launch_pad_t6");
    let page = SitePage::decode(&host.window_for([8, 8, 8], |_| true).unwrap()).unwrap();
    assert_eq!(page.kind, "launch");
    let state = SiteValue::Key("launch_no_tower".into());
    assert_eq!(page.rows[0], ("launch_state".into(), state));
    let keys: Vec<_> = page.actions.iter().map(|a| &*a.key).collect();
    assert_eq!(keys, ["launch:hold"]);
    assert!(mw_packs::has_site_page("base:launch_pad_t6"));
}

#[test]
fn a_remote_player_sees_only_allowed_small_cores_on_the_console() {
    let plan = whole_plan();
    let reg = registry_of(&plan);
    let items = Arc::new(pack_wire::build(&plan).unwrap().0);
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    let mut host = FactoryHost::for_plan(&plan, &reg, (1, 0), &mut store)
        .unwrap()
        .unwrap();
    let mut chests = ChestHost::new(items);
    let mut chunks = BTreeMap::new();
    let mut put = |pos: BlockPos, block: &str| {
        let chunk = chunks
            .entry(pos.chunk())
            .or_insert_with(|| Chunk::filled(AIR));
        chunk.set(pos.local(), reg.lookup(block).unwrap());
    };
    let core = BlockPos::new(16, 8, 16);
    for x in -3i32..=3 {
        for y in -1..=1 {
            for z in 0..=6 {
                let ring = x.abs() == 3 || z == 0 || z == 6;
                if (y == -1 || ring)
                    && [x, y, z] != [0, 0, 0]
                    && !(x.abs() == 3 && y == 0 && z == 3)
                {
                    put(core.offset([x, y, z]), "base:fission_core_casing_t3");
                }
            }
        }
    }
    for x in [-3, 3] {
        for z in [0, 6] {
            put(core.offset([x, 2, z]), "base:fission_core_casing_t3");
        }
    }
    put(core, "base:fission_core_controller_t3");
    put(core.offset([3, 0, 3]), "base:port_energy_t3");
    put(core.offset([-3, 0, 3]), "base:port_energy_t3");
    put(DESK, "base:control_console");
    let revs = chunks
        .keys()
        .map(|c| ([c.x, c.y, c.z], 1u64))
        .collect::<BTreeMap<_, _>>();
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 1,
        chunks,
    };
    host.step_chests(&snap, &revs, 0, &mut chests.containers)
        .unwrap();

    let allowed = SitePage::decode(&host.window_for([8, 8, 8], |_| true).unwrap()).unwrap();
    let keys: Vec<_> = allowed.actions.iter().map(|a| &*a.key).collect();
    assert_eq!(keys, ["core:1:16 8 16:0"]);
    let denied = SitePage::decode(&host.window_for([8, 8, 8], |_| false).unwrap()).unwrap();
    assert!(denied.actions.is_empty());
    assert_eq!(
        denied.rows,
        [(
            "station_state".into(),
            SiteValue::Key("station_none".into())
        )]
    );
}

#[test]
fn a_remote_player_reads_stopped_machines_off_the_console() {
    let plan = plan();
    let reg = registry_of(&plan);
    let items = Arc::new(pack_wire::build(&plan).unwrap().0);
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    let mut host = FactoryHost::for_plan(&plan, &reg, (1, 0), &mut store)
        .unwrap()
        .unwrap();
    let mut chests = ChestHost::new(items);
    let mut chunk = Chunk::filled(AIR);
    chunk.set(DESK.local(), reg.lookup("base:control_console").unwrap());
    let beside = DESK.offset([2, 0, 0]);
    chunk.set(beside.local(), reg.lookup("base:crusher").unwrap());
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 1,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    host.step_chests(&snap, &revs, 0, &mut chests.containers)
        .unwrap();
    let page = SitePage::decode(&host.window_for([8, 8, 8], |_| true).unwrap()).unwrap();
    let keys: Vec<_> = page.rows.iter().map(|(k, _)| &**k).collect();
    assert_eq!(keys, ["station.machine", "station_idle.machine.1"]);
    let idle = SiteValue::Key("machine_empty".into());
    assert_eq!(page.rows[1].1, idle);
}
