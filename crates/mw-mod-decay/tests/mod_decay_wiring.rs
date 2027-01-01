//! 超重核素热线模组层接线集成测试：清单与编号解析、设备/管道/冷却块联动、
//! 电网供电与生产里程碑、存档编解码与非法载荷拒收、步长无关确定性及 64 位远坐标隔离。

use mw_machine::{CableKind, Factory, Machine, MachineKind, Plant, SiteKind, SiteSpec};
use mw_mod_decay::{
    demand, DecaySite, HotIds, HotWait, Kind, Nuclide, Run, COOLER, DEVICES, HOT_ITEMS,
    HOT_POWER_TIER, MANIFEST, TARGET_ITEMS, TUBES,
};
use mw_power::{FlowAllocator, Grid, GridSpec, SourceKind};
use mw_runtime::Writer;
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, Coord, Registry, World, AIR};
use std::collections::BTreeSet;
use std::sync::{Arc, RwLock};

const FAR: (Coord, Coord) = (50_000_000_000, -75_000_000_000);
const WIRE: &str = "base:test_wire";
const GEN: &str = "base:test_gen";

fn at(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn all_items() -> Vec<&'static str> {
    TARGET_ITEMS.into_iter().chain(HOT_ITEMS).collect()
}

fn item_id(name: &str) -> Option<u32> {
    Some(all_items().iter().position(|&n| n == name)? as u32 + 1)
}

struct Rig(Registry, World, Factory, DecaySite);

impl Rig {
    fn new(with_ids: bool) -> Self {
        let (mut reg, world, g) = (
            Registry::new(),
            World::new(),
            Grid::new(GridSpec::default()),
        );
        let mut fac = Factory::new(Plant::new(g, Box::new(FlowAllocator)));
        let kind = MachineKind {
            tier: 7,
            slots: 1,
            width: 1,
            input_cap: 16,
            output_cap: 16,
            tanks_in: vec![],
            tanks_out: vec![],
        };
        for &(name, _) in &DEVICES {
            let id = reg.register(BlockDef::solid(name, 0)).unwrap();
            fac.machines.register(id, kind.clone());
        }
        for name in [TUBES[0].0, TUBES[1].0, COOLER, GEN, "base:stone"] {
            reg.register(BlockDef::solid(name, 0)).unwrap();
        }
        let wire = reg.register(BlockDef::solid(WIRE, 0)).unwrap();
        let ck = CableKind {
            rated_tier: 7,
            capacity: 100_000,
        };
        fac.cables.register(wire, ck);
        let ids = with_ids.then(|| HotIds::resolve(item_id).unwrap());
        let site = DecaySite::install(&mut fac, &reg, ids);
        Self(reg, world, fac, site)
    }

    fn blk(&self, name: &str) -> BlockId {
        self.0.lookup(name).unwrap()
    }

    fn drain_apply(&mut self) {
        let evs = self.1.drain_events();
        self.2.on_events(&self.1, &evs);
        self.3.apply(&mut self.2, &self.1, &evs);
        self.3.relink(&self.2);
    }

    fn put(&mut self, items: &[(BlockPos, &str)]) {
        for &(p, name) in items {
            if !self.1.is_loaded(p.chunk()) {
                self.1.insert_chunk(p.chunk(), Chunk::filled(AIR));
            }
            self.1.set_block(p, self.blk(name)).unwrap();
        }
        self.drain_apply();
    }

    fn power_line(&mut self, gen: BlockPos, devices: &[BlockPos]) {
        let mut ops: Vec<(BlockPos, &str)> = vec![(gen, GEN)];
        ops.extend(devices.iter().map(|&d| (at(d.x, d.y - 1, d.z), WIRE)));
        let xs = devices.iter().chain([&gen]).map(|p| p.x);
        let (lo, hi) = (xs.clone().min().unwrap(), xs.max().unwrap());
        ops.extend((lo..=hi).map(|x| (at(x, gen.y - 1, gen.z), WIRE)));
        let kind = SiteKind::Source {
            kind: SourceKind::Fuel,
            max_output: 100_000,
        };
        let spec = SiteSpec {
            tier: 7,
            width: 1,
            priority: 3,
            kind,
        };
        self.2.set_site_terminals_for("test_gen", &[(gen, spec)]);
        let src = self.2.power.site_source(gen).unwrap();
        self.2.plant.grid_mut().add_fuel(src, 100_000_000);
        self.put(&ops);
    }

    fn machine(&self, p: BlockPos) -> Arc<RwLock<Machine>> {
        let id = self.2.machines.machine_at(p).unwrap();
        self.2.plant.machine_handle(id).unwrap().upgrade().unwrap()
    }

    fn load_item(&mut self, p: BlockPos, name: &str, count: u32) {
        let got = self
            .machine(p)
            .write()
            .unwrap()
            .input
            .insert(item_id(name).unwrap(), count);
        assert_eq!(got, count);
    }

    fn output_count(&self, p: BlockPos, name: &str) -> u32 {
        self.machine(p)
            .read()
            .unwrap()
            .output
            .count(item_id(name).unwrap())
    }
}

fn setup_line(rig: &mut Rig, b: BlockPos) -> (BlockPos, BlockPos, BlockPos, BlockPos) {
    let (tgt, spl) = (b, at(b.x + 2, b.y, b.z));
    let (lat, fix) = (at(b.x + 2, b.y, b.z + 2), at(b.x + 4, b.y, b.z));
    rig.put(&[
        (tgt, DEVICES[0].0),
        (at(b.x + 1, b.y, b.z), TUBES[1].0),
        (spl, DEVICES[1].0),
        (at(b.x + 2, b.y, b.z + 1), TUBES[0].0),
        (lat, DEVICES[2].0),
        (at(b.x + 3, b.y, b.z), TUBES[1].0),
        (fix, DEVICES[3].0),
        // 斜角冷却块计入靶站周围 3x3x3。
        (at(b.x - 1, b.y + 1, b.z - 1), COOLER),
        (at(b.x - 1, b.y - 1, b.z + 1), COOLER),
    ]);
    (tgt, spl, lat, fix)
}

fn powered_rig() -> (Rig, BlockPos, BlockPos, BlockPos) {
    let mut rig = Rig::new(true);
    let (tgt, spl, _lat, fix) = setup_line(&mut rig, at(2, 64, 0));
    rig.power_line(at(0, 64, 0), &[tgt, spl, fix]);
    rig.3.set_beams(&BTreeSet::from([tgt]));
    rig.load_item(tgt, TARGET_ITEMS[0], 1);
    rig.load_item(tgt, HOT_ITEMS[0], 1);
    rig.3.set_run(tgt, Run::Short);
    (rig, tgt, spl, fix)
}

#[test]
fn manifest_ids_and_terminal_blocks() {
    assert_eq!(MANIFEST.id, "decay");
    assert_eq!(MANIFEST.namespaces, &["decay"]);
    assert_eq!(MANIFEST.domains, &["workshop_hot_line"]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert_eq!(HOT_POWER_TIER, 6);
    assert_eq!(
        [Kind::Target, Kind::Splitter, Kind::Latch, Kind::Fixer].map(demand),
        [1_200, 400, 300, 900]
    );
    assert!(HotIds::resolve(item_id).is_some());
    for missing in all_items() {
        assert!(HotIds::resolve(|k| (k != missing).then(|| item_id(k)).flatten()).is_none());
    }
    let rig = Rig::new(true);
    let terms = DecaySite::terminal_blocks(&rig.0);
    assert_eq!(terms.len(), DEVICES.len());
    assert!(DEVICES.iter().all(|&(n, _)| terms.contains(&rig.blk(n))));
}

#[test]
fn install_without_ids_is_noop() {
    let (mut rig, tgt) = (Rig::new(false), at(0, 64, 0));
    rig.put(&[(tgt, DEVICES[0].0)]);
    assert_eq!(rig.3.targets(), vec![tgt]);
    assert!(rig.3.reading(tgt).is_none());
    let saved = rig.3.save(&rig.2);
    assert!(rig.3.load(&saved).is_ok());
    assert_eq!(rig.3.take_milestones(), Default::default());
}

#[test]
fn tubes_coolers_chunk_loaded_and_controls_wiring() {
    let mut rig = Rig::new(true);
    let (tgt, spl, lat, fix) = setup_line(&mut rig, at(0, 64, 0));
    let tr = rig.3.reading(tgt).unwrap();
    assert_eq!(
        (tr.coolers, tr.beam, tr.wait),
        (2, false, Some(HotWait::Beam))
    );
    assert_eq!(tr.next, vec![(Kind::Splitter, 1)]);
    let sr = rig.3.reading(spl).unwrap();
    assert!(sr.next.contains(&(Kind::Fixer, 1)) && sr.next.contains(&(Kind::Latch, 1)));
    // 设备本身不过路：仅经分离室相连时锁存柜到不了稳定器。
    assert!(rig.3.reading(lat).unwrap().next.is_empty());
    assert!(rig.3.reading(fix).unwrap().next.is_empty());
    assert!(rig.3.set_run(tgt, Run::Long) && !rig.3.set_run(tgt, Run::Long));
    assert!(!rig.3.set_run(spl, Run::Short));
    assert!(rig.3.set_pick(spl, Nuclide::Passing) && !rig.3.set_pick(spl, Nuclide::Passing));
    assert!(!rig.3.set_pick(tgt, Nuclide::Fresh));
    rig.3.set_beams(&BTreeSet::from([tgt]));
    assert!(rig.3.reading(tgt).unwrap().beam);
    assert_eq!(rig.3.reading(tgt).unwrap().wait, Some(HotWait::Target));
    rig.load_item(tgt, TARGET_ITEMS[0], 1);
    assert_eq!(rig.3.reading(tgt).unwrap().wait, Some(HotWait::Ions));
    rig.load_item(tgt, HOT_ITEMS[0], 1);
    assert_eq!(rig.3.reading(tgt).unwrap().wait, Some(HotWait::Power));

    let (mut rig2, p, mut ch) = (Rig::new(true), at(32, 64, 0), Chunk::filled(AIR));
    ch.set(p.local(), rig2.blk(DEVICES[0].0));
    rig2.1.insert_chunk(p.chunk(), ch);
    rig2.drain_apply();
    assert_eq!(rig2.3.targets(), vec![p]);
    assert!(rig2.3.reading(p).is_some());
}

#[test]
fn power_production_and_save_rejections_wiring() {
    let (mut rig, tgt, spl, fix) = powered_rig();
    rig.load_item(fix, HOT_ITEMS[1], 1);
    rig.3.set_pick(spl, Nuclide::Fresh);
    (1_000..=16_000)
        .step_by(1_000)
        .for_each(|t| rig.2.tick_to(t).unwrap());
    assert!(rig.3.take_milestones().shots >= 1);
    assert!(rig.output_count(tgt, HOT_ITEMS[2]) >= 1);
    rig.3.set_run(tgt, Run::Long);
    rig.1.set_block(tgt, AIR).unwrap();
    rig.drain_apply();
    assert!(rig.3.reading(tgt).is_none());
    rig.put(&[(tgt, DEVICES[0].0)]);
    assert_eq!(rig.3.reading(tgt).unwrap().cell.run, Run::Long);

    let (bytes, before) = (rig.3.save(&rig.2), rig.3.reading(tgt).unwrap());
    let (mut bad_ver, trailing) = (bytes.clone(), [bytes.clone(), vec![0]].concat());
    bad_ver[0] = 99;
    let mut dup = Writer::new();
    dup.u8(1).u64(0).u32(2);
    for _ in 0..2 {
        dup.pos(tgt).u8(0).u8(0).u8(0).u32(0).u8(0);
        (0..15).for_each(|_| {
            dup.u64(0);
        });
        dup.u64(0).u8(0).u64(0).u32(0);
    }
    for bad in [&[][..], &bad_ver, &trailing, dup.u32(0).finish().as_slice()] {
        assert!(rig.3.load(bad).is_err());
        assert_eq!(rig.3.reading(tgt).unwrap(), before);
    }
    let mut fresh = Rig::new(true);
    assert!(fresh.3.load(&bytes).is_ok());
    fresh.put(&[(tgt, DEVICES[0].0)]);
    assert_eq!(fresh.3.reading(tgt).unwrap().cell.run, Run::Long);
}

#[test]
fn determinism_and_far_coord_isolation_wiring() {
    let run = |steps: &[u64]| -> (Vec<u8>, u32) {
        let (mut rig, ..) = powered_rig();
        steps.iter().for_each(|&t| rig.2.tick_to(t).unwrap());
        (rig.3.save(&rig.2), rig.3.take_milestones().shots)
    };
    let even: Vec<u64> = (1_000..=15_000).step_by(1_000).collect();
    assert_eq!(run(&even), run(&[350, 1_750, 5_000, 10_250, 15_000]));

    let mut far = Rig::new(true);
    let (ft, fs, _, _) = setup_line(&mut far, at(FAR.0, 64, FAR.1));
    assert_eq!(far.3.targets(), vec![ft]);
    let fr = far.3.reading(ft).unwrap();
    assert_eq!((fr.coolers, fr.next), (2, vec![(Kind::Splitter, 1)]));
    assert!(far.3.reading(at(0, 64, 0)).is_none());
    assert!(far.3.set_pick(fs, Nuclide::Near));
    let (saved, mut restored) = (far.3.save(&far.2), Rig::new(true));
    assert!(restored.3.load(&saved).is_ok());
    restored.put(&[(fs, DEVICES[1].0)]);
    assert_eq!(restored.3.reading(fs).unwrap().cell.pick, Nuclide::Near);
}
