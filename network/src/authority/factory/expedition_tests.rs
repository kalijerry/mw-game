//! 废城探险固定地图在服务端：显式预设建图、点灯排水开闸、重启持久与世界泵异常边界。

use super::FactoryHost;
use crate::authority::{new_world, service::loader::Loader, terrain::TerrainSnapshot};
use mw_coord::{coord3, Coord};
use mw_packs::expedition as exp;
use mw_packs::expedition::map::{self, DEPOT_AT, LAMPS, LAMP_ON, LOCKER_AT, PUMP_AT};
use mw_packs::expedition::rules::{DRAINAGE, LIGHTING};
use mw_runtime::sites::SiteViews;
use mw_save::{ChunkStore as _, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, AIR};
use std::collections::BTreeMap;

mod edges;

/// 通过权威建图接口显式创建废城固定地图存档，返回目录与方块表。
fn district_save() -> (tempfile::TempDir, Registry) {
    let dir = tempfile::tempdir().unwrap();
    new_world::create_expedition_world(dir.path(), 11).unwrap();
    let meta = mw_save::read_world_meta(dir.path()).unwrap();
    let reg =
        crate::save_read::block_registry(meta.names.names().iter().map(String::as_str)).unwrap();
    (dir, reg)
}

pub(super) struct District {
    pub(super) dir: tempfile::TempDir,
    pub(super) host: FactoryHost,
    pub(super) reg: Registry,
    pub(super) plan: mw_runtime::PackPlan,
    pub(super) snap: TerrainSnapshot,
    pub(super) revs: BTreeMap<[Coord; 3], u64>,
    pub(super) now_ms: u64,
}

pub(super) fn at(p: [i32; 3]) -> BlockPos {
    let [x, y, z] = coord3(p);
    BlockPos::new(x, y, z)
}

pub(super) fn read_receipt(bytes: &[u8]) -> (u32, u32, bool, bool, u64) {
    assert_eq!(bytes.len(), 18, "交付回执长度应为 18 字节");
    (
        u32::from_le_bytes(bytes[0..4].try_into().unwrap()),
        u32::from_le_bytes(bytes[4..8].try_into().unwrap()),
        bytes[8] != 0,
        bytes[9] != 0,
        u64::from_le_bytes(bytes[10..18].try_into().unwrap()),
    )
}

impl District {
    pub(super) fn open() -> Self {
        let (dir, reg) = district_save();
        let loader = Loader::open(dir.path().to_path_buf()).unwrap();
        let mut chunks: BTreeMap<ChunkPos, Chunk> = BTreeMap::new();
        let cells = map::passage().into_iter().map(|c| c.0);
        let probes = [
            DEPOT_AT,
            LOCKER_AT,
            PUMP_AT,
            [map::WALL_X - 2, map::GROUND, 0],
            [map::WALL_X + 2, map::GROUND, 0],
            [map::WALL_X, map::GROUND - 1, 0],
        ];
        for p in probes.into_iter().chain(LAMPS).chain(cells) {
            let c = at(p).chunk();
            chunks.entry(c).or_insert_with(|| loader.load(c).unwrap());
        }
        let mut store = DirStore::open(dir.path(), &reg).unwrap();
        let manifests = mw_packs::builtin().manifests();
        let plan = mw_runtime::resolve_packs(mw_runtime::ENGINE_VERSION, &manifests).unwrap();
        let host = FactoryHost::for_plan(&plan, &reg, (11, 0), &mut store)
            .unwrap()
            .unwrap();
        let mut out = Self {
            dir,
            host,
            reg,
            plan,
            revs: chunks.keys().map(|c| ([c.x, c.y, c.z], 1)).collect(),
            snap: TerrainSnapshot {
                log: Default::default(),
                placements: 1,
                chunks,
            },
            now_ms: 0,
        };
        out.run(2);
        out
    }

    pub(super) fn name(&self, p: [i32; 3]) -> String {
        let id = self.snap.chunks[&at(p).chunk()].get(at(p).local());
        self.reg
            .def(id)
            .map_or_else(String::new, |d| d.name.clone())
    }

    pub(super) fn set_block(&mut self, p: [i32; 3], name: &str) {
        let id = self
            .reg
            .lookup(name)
            .unwrap_or_else(|| panic!("缺少 {name}"));
        let pos = at(p);
        let c = pos.chunk();
        self.snap.chunks.get_mut(&c).unwrap().set(pos.local(), id);
        *self.revs.get_mut(&[c.x, c.y, c.z]).unwrap() += 1;
    }

    pub(super) fn passage_open(&self) -> bool {
        map::passage()
            .into_iter()
            .all(|c| self.snap.chunks[&at(c.0).chunk()].get(at(c.0).local()) == AIR)
    }

    /// 推进 `seconds` 秒，把站点要改的格子写回地形。
    pub(super) fn run(&mut self, seconds: u64) {
        for _ in 0..seconds {
            self.now_ms += 1000;
            self.host.step(&self.snap, &self.revs, self.now_ms).unwrap();
            for (p, id) in self.host.take_looks() {
                let c = p.chunk();
                self.snap.chunks.get_mut(&c).unwrap().set(p.local(), id);
                *self.revs.get_mut(&[c.x, c.y, c.z]).unwrap() += 1;
            }
        }
    }

    pub(super) fn deliver(&mut self, target: &str, p: [i32; 3], needs: &[(&str, u32)]) {
        let sites = self.host.state_mut().sites.as_mut().unwrap();
        for (item, n) in needs {
            sites
                .command(target, "store", at(p), &format!("{item} {n}"))
                .unwrap();
        }
    }

    pub(super) fn cmd_as(
        &mut self,
        target: &str,
        player: u64,
        op: &str,
        p: [i32; 3],
        args: &str,
    ) -> Result<Vec<u8>, String> {
        let pos = at(p);
        let text = format!("{op} {} {} {} {args}", pos.x, pos.y, pos.z);
        self.host
            .state_mut()
            .sites
            .as_mut()
            .unwrap()
            .system_command(target, player, text.trim_end())
    }

    pub(super) fn pump_view(&self) -> Option<exp::PumpView> {
        let [x, y, z] = coord3(PUMP_AT);
        self.host
            .state
            .sites
            .as_ref()?
            .snapshot::<SiteViews<exp::PumpView>>()?
            .get(&mw_runtime::BlockPos::new(x, y, z))
            .map(|v| (**v).clone())
    }

    pub(super) fn depot_view(&self) -> Option<exp::DepotView> {
        let [x, y, z] = coord3(DEPOT_AT);
        self.host
            .state
            .sites
            .as_ref()?
            .snapshot::<SiteViews<exp::DepotView>>()?
            .get(&mw_runtime::BlockPos::new(x, y, z))
            .map(|v| (**v).clone())
    }

    /// 模拟关服重启 / 断线重连：保存全部工厂域到磁盘并重新打开宿主。
    pub(super) fn restart(&mut self) {
        let mut store = DirStore::open(self.dir.path(), &self.reg).unwrap();
        self.host.save(&mut store).unwrap();
        store.flush().unwrap();
        drop(store);
        let mut store = DirStore::open(self.dir.path(), &self.reg).unwrap();
        self.host = FactoryHost::for_plan(&self.plan, &self.reg, (11, self.now_ms), &mut store)
            .unwrap()
            .unwrap();
        self.host.sync_world(&self.snap, &self.revs);
    }
}

#[test]
fn explicit_expedition_preset_creates_valid_save_and_keeps_default_unchanged() {
    let exp_dir = tempfile::tempdir().unwrap();
    let spawn = new_world::create_expedition_world(exp_dir.path(), 11).unwrap();
    assert_eq!(spawn, [0, mw_worldgen::FLAT_SURFACE, 0]);
    let meta = mw_save::read_world_meta(exp_dir.path()).unwrap();
    assert_eq!(
        meta.records.get("generator.preset").map(String::as_str),
        Some(exp::EXPEDITION_PRESET)
    );
    for name in exp::STAGE_BLOCKS {
        assert!(
            meta.names.names().iter().any(|n| n == name),
            "缺少废城方块 {name}"
        );
    }
    assert!(Loader::open(exp_dir.path().to_path_buf()).is_ok());

    // 缺少 blocks 包时显式选 expedition 预设应在建图阶段拒绝，不留半成品存档。
    let bad_dir = tempfile::tempdir().unwrap();
    let bad = new_world::NewWorldSpec {
        packs: Some(Vec::new()),
        ..new_world::NewWorldSpec::expedition(11)
    };
    assert!(new_world::create_world_with(bad_dir.path(), &bad).is_err());
    assert!(!bad_dir.path().join("world.txt").exists());

    // 默认建图仍生成普通世界，不受废城预设影响。
    let std_dir = tempfile::tempdir().unwrap();
    new_world::create_world(std_dir.path(), 11).unwrap();
    let std_meta = mw_save::read_world_meta(std_dir.path()).unwrap();
    assert_eq!(
        std_meta.records.get("generator.preset").map(String::as_str),
        Some(mw_worldgen::versioning::DEFAULT_PRESET)
    );
    assert!(Loader::open(std_dir.path().to_path_buf()).is_ok());
}

#[test]
fn the_district_lights_up_and_drains_on_the_server() {
    let mut d = District::open();
    assert_eq!(d.name(DEPOT_AT), "base:exp_depot");
    let page = d.host.window_for(coord3(LOCKER_AT), |_| true).unwrap();
    let page = mw_packs::SitePage::decode(&page).unwrap();
    assert!(page
        .actions
        .iter()
        .any(|a| mw_packs::parse_take(&a.key).is_some()));

    d.deliver(exp::DEPOT_ID, DEPOT_AT, &LIGHTING);
    d.run(5);
    assert!(LAMPS.iter().all(|&l| d.name(l) == LAMP_ON));

    d.deliver(exp::PUMP_ID, PUMP_AT, &DRAINAGE);
    d.run(600);
    assert!(d.passage_open(), "检修道应已开通");
    assert_eq!(d.pump_view().unwrap().state, exp::PumpState::Open);

    // 重启后再推进，路灯与检修道保持开通不回关。
    d.restart();
    d.run(30);
    assert!(LAMPS.iter().all(|&l| d.name(l) == LAMP_ON));
    assert!(d.passage_open(), "重启后检修道应保持开通");
    assert_eq!(d.pump_view().unwrap().state, exp::PumpState::Open);
}

#[test]
fn quest_tally_turns_one_when_a_work_order_is_filled() {
    let mut d = District::open();
    let pos = coord3(DEPOT_AT);
    let tally = |d: &District| d.host.quest_tally(pos, Err("iron_ingot"));
    assert_eq!(tally(&d), Some(("expedition:order_done".to_owned(), 0)));
    d.deliver(exp::DEPOT_ID, DEPOT_AT, &LIGHTING);
    assert_eq!(tally(&d).map(|t| t.1), Some(1));
}
