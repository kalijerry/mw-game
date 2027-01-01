//! 量子机模组层接线测试：清单解析、建塔识别、电网供电、作业流转、存读档校验与步长确定性。

use mw_machine::{CableKind, Factory, MachineKind, Plant, SiteKind, SiteSpec};
use mw_mod_quantum::{
    Block, Distance, QuantumIds, QuantumSite, Task, CABINETS, CARDS_PER_JOB, INSTALLED, MANIFEST,
    MOUNT, POWER, POWER_TIER, RATIO_CARD, SHIELD, STAGE, TAPE,
};
use mw_power::{FlowAllocator, Grid, GridSpec, SourceKind};
use mw_world::{
    BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, Coord, Registry, World, WorldEvent, AIR,
};

const FAR_X: Coord = 10_000_000_000;
const FAR_Y: Coord = 32;
const FAR_Z: Coord = -8_000_000_000;
const NOISY_BLOCK: &str = "base:plant_pump";
const CABLE_BLOCK: &str = "base:cable_t7";
const OUTPUT_CAP: u32 = 2;

const fn far(dx: Coord, dy: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(FAR_X + dx, FAR_Y + dy, FAR_Z + dz)
}

fn item_id(key: &str) -> Option<u32> {
    INSTALLED
        .iter()
        .position(|&k| k == key)
        .map(|i| i as u32 + 1)
        .or_else(|| (key == TAPE).then_some(10))
        .or_else(|| (key == RATIO_CARD).then_some(11))
}

struct Lab {
    reg: Registry,
    world: World,
    fac: Factory,
    site: QuantumSite,
    cable: BlockId,
}

impl Lab {
    fn open(ids: Option<QuantumIds>, output_cap: u32) -> Self {
        let (mut reg, grid) = (Registry::new(), Grid::new(GridSpec::default()));
        let mut fac = Factory::new(Plant::new(grid, Box::new(FlowAllocator)));
        let kind = MachineKind {
            tier: POWER_TIER,
            slots: 1,
            width: 1,
            input_cap: 64,
            output_cap,
            tanks_in: vec![],
            tanks_out: vec![],
        };
        for &(name, _) in &CABINETS {
            let id = reg.register(BlockDef::solid(name, 0)).unwrap();
            fac.machines.register(id, kind.clone());
        }
        for name in [STAGE, MOUNT, SHIELD, NOISY_BLOCK] {
            reg.register(BlockDef::solid(name, 0)).unwrap();
        }
        let cable = reg.register(BlockDef::solid(CABLE_BLOCK, 0)).unwrap();
        let ck = CableKind {
            rated_tier: POWER_TIER + 1,
            capacity: 5_000,
        };
        fac.cables.register(cable, ck);
        let site = QuantumSite::install(&mut fac, &reg, ids);
        Self {
            reg,
            world: World::new(),
            fac,
            site,
            cable,
        }
    }

    fn ensure_chunk(&mut self, pos: BlockPos) {
        let cp = pos.chunk();
        if !self.world.is_loaded(cp) {
            self.world.insert_chunk(cp, Chunk::filled(AIR));
            self.world.drain_events();
        }
    }

    fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(name).unwrap();
        self.set(pos, id);
    }

    fn set(&mut self, pos: BlockPos, id: BlockId) {
        self.ensure_chunk(pos);
        self.world.set_block(pos, id);
        let events = self.world.drain_events();
        self.fac.on_events(&self.world, &events);
        self.site.apply(&mut self.fac, &self.world, &events);
    }

    fn build_general_tower(&mut self, cab: BlockPos) {
        self.put(cab, CABINETS[0].0);
        for n in 1..=4 {
            self.put(cab.offset([0, -n, 0]), STAGE);
        }
        for n in 5..=6 {
            self.put(cab.offset([0, -n, 0]), MOUNT);
        }
        self.site.relink(&self.fac);
    }

    fn wire_power(&mut self, cab: BlockPos, tier: u8, max_output: u64) {
        let (wire_pos, gen_pos) = (cab.offset([0, 1, 0]), cab.offset([0, 2, 0]));
        self.set(wire_pos, self.cable);
        self.ensure_chunk(gen_pos);
        let kind = SiteKind::Source {
            kind: SourceKind::Fuel,
            max_output,
        };
        let spec = SiteSpec {
            tier,
            width: 1,
            priority: 1,
            kind,
        };
        self.fac.set_site_terminals(&[(gen_pos, spec)]);
        let idx = self.fac.power.site_source(gen_pos).unwrap();
        self.fac.plant.grid_mut().add_fuel(idx, 1_000_000_000);
        self.site.apply(&mut self.fac, &self.world, &[]);
    }

    fn tray<R>(&self, cab: BlockPos, f: impl FnOnce(&mut mw_machine::Machine) -> R) -> R {
        let mid = self.fac.machines.machine_at(cab).unwrap();
        let h = self.fac.plant.machine_handle(mid).unwrap();
        let h = h.upgrade().unwrap();
        let mut m = h.write().unwrap();
        f(&mut m)
    }

    fn load_standard_rig(&mut self, cab: BlockPos) {
        for (key, n) in [
            ("qubit_pair", 4),
            ("control_harness_mux", 4),
            ("helium3_charge", 4),
            (TAPE, 2),
        ] {
            let item = item_id(key).unwrap();
            self.tray(cab, |m| assert_eq!(m.input.insert(item, n), n));
        }
        self.site.set_cooling(|_| 1_000);
    }
}

#[test]
fn manifest_ids_and_terminal_blocks_wiring() {
    assert_eq!(MANIFEST.id, "quantum");
    assert_eq!(MANIFEST.namespaces, &["quantum"]);
    assert_eq!(MANIFEST.domains, &["workshop_quantum"]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert!(QuantumIds::resolve(item_id).is_some());
    for missing in INSTALLED.into_iter().chain([TAPE, RATIO_CARD]) {
        assert!(QuantumIds::resolve(|k| (k != missing).then(|| item_id(k)).flatten()).is_none());
    }
    assert!(QuantumSite::terminal_blocks(&Registry::new()).is_empty());
    let mut disabled = Lab::open(None, 16);
    let cab = far(0, 0, 0);
    disabled.put(cab, CABINETS[0].0);
    assert!(disabled.site.reading(cab, 0).is_none());
    assert_eq!(QuantumSite::terminal_blocks(&disabled.reg).len(), 2);
}

#[test]
fn tower_survey_shield_noise_and_far_coords() {
    let ids = QuantumIds::resolve(item_id).unwrap();
    let mut lab = Lab::open(Some(ids), 16);
    let cab = far(0, 0, 0);
    lab.build_general_tower(cab);
    let chip = cab.offset([0, -5, 0]);
    let r = lab.site.reading(cab, 0).unwrap();
    assert_eq!(
        (r.rig.stages, r.rig.mounts, r.rig.shields, r.rig.noisy),
        (4, 2, 0, 0)
    );
    // 切比雪夫距离 8 内算噪声，9 不算。
    lab.put(chip.offset([8, 0, -8]), NOISY_BLOCK);
    lab.put(chip.offset([9, 0, 0]), NOISY_BLOCK);
    assert_eq!(lab.site.reading(cab, 0).unwrap().rig.noisy, 1);
    let (s1, s2) = (chip.offset([1, 0, 0]), chip.offset([-1, 0, 1]));
    lab.put(s1, SHIELD);
    lab.put(s2, SHIELD);
    assert_eq!(lab.site.reading(cab, 0).unwrap().rig.shields, 2);
    lab.set(s1, AIR);
    assert_eq!(lab.site.reading(cab, 0).unwrap().rig.shields, 1);
    // 拆掉一级制冷后，下面芯片座不再计入。
    lab.set(cab.offset([0, -2, 0]), AIR);
    let broken = lab.site.reading(cab, 0).unwrap();
    assert_eq!((broken.rig.stages, broken.rig.mounts), (1, 0));
}

#[test]
fn chunk_loaded_and_settings_validation() {
    let ids = QuantumIds::resolve(item_id).unwrap();
    let mut lab = Lab::open(Some(ids), 16);
    let (gen, spec) = (far(0, 0, 0), far(4, 0, 0));
    lab.ensure_chunk(gen);
    lab.ensure_chunk(spec);
    let gen_id = lab.reg.lookup(CABINETS[0].0).unwrap();
    let spec_id = lab.reg.lookup(CABINETS[1].0).unwrap();
    lab.world.set_block(gen, gen_id);
    lab.world.set_block(spec, spec_id);
    lab.site.apply(
        &mut lab.fac,
        &lab.world,
        &[WorldEvent::ChunkLoaded(gen.chunk())],
    );
    assert!(lab.site.reading(gen, 0).is_some() && lab.site.reading(spec, 0).is_some());
    assert!(lab.site.set_task(gen, Task::Route) && !lab.site.set_task(gen, Task::Route));
    assert!(
        lab.site.set_distance(gen, Distance::Five) && !lab.site.set_distance(gen, Distance::Five)
    );
    assert!(!lab.site.set_task(spec, Task::Topic) && !lab.site.set_distance(spec, Distance::Seven));
    assert!(lab.site.set_task(spec, Task::Schedule));
}

#[test]
fn lifecycle_power_cooling_owed_and_save_roundtrip() {
    let ids = QuantumIds::resolve(item_id).unwrap();
    let mut lab = Lab::open(Some(ids), OUTPUT_CAP);
    let (cab, card) = (far(0, 0, 0), item_id(RATIO_CARD).unwrap());
    lab.build_general_tower(cab);
    lab.wire_power(cab, POWER_TIER, POWER[0] * 2);
    lab.load_standard_rig(cab);
    let before = lab.site.reading(cab, 0).unwrap();
    assert_eq!((before.wait, before.tapes), (Some(Block::Power), 2));
    for s in 1..=220 {
        lab.fac.tick_to(s * 1_000).unwrap();
    }
    let now = lab.fac.plant.now_ms();
    let after = lab.site.reading(cab, now).unwrap();
    assert!(after.full && after.tapes == 0);
    assert_eq!(lab.tray(cab, |m| m.output.count(card)), OUTPUT_CAP);
    let done = lab.site.take_done();
    assert_eq!((done.tasks[Task::Ratio as usize], done.calibrated), (1, 1));
    let bytes = lab.site.save(&lab.fac);
    let (mut bad_ver, mut extra) = (bytes.clone(), bytes.clone());
    bad_ver[0] = 99;
    extra.push(0);
    for bad in [&bad_ver[..], &bytes[..bytes.len() - 1], &extra[..]] {
        assert!(lab.site.load(bad).is_err());
    }
    assert!(lab.site.reading(cab, now).unwrap().full);
    // 读回存档至新站点，先放 pending 再认领并补发欠卡。
    let mut fresh = Lab::open(Some(ids), OUTPUT_CAP);
    fresh.site.load(&bytes).unwrap();
    fresh.build_general_tower(cab);
    fresh.wire_power(cab, POWER_TIER, POWER[0] * 2);
    fresh.load_standard_rig(cab);
    assert!(fresh.site.reading(cab, 0).unwrap().full);
    fresh.fac.tick_to(now + 1_000).unwrap();
    assert_eq!(
        fresh.tray(cab, |m| m.output.count(card)),
        CARDS_PER_JOB - OUTPUT_CAP
    );
    let restored = fresh.site.reading(cab, now + 1_000).unwrap();
    assert!(!restored.full && restored.runner.running == Some(Task::Ratio) && restored.tapes == 1);
}

#[test]
fn step_granularity_determinism() {
    let (ids, cab) = (QuantumIds::resolve(item_id).unwrap(), far(0, 0, 0));
    let run = |steps: &[u64]| {
        let mut lab = Lab::open(Some(ids), 16);
        lab.build_general_tower(cab);
        lab.wire_power(cab, POWER_TIER, POWER[0] * 2);
        lab.load_standard_rig(cab);
        let mut t = 0;
        for &dt in steps {
            t += dt;
            lab.fac.tick_to(t).unwrap();
        }
        (
            lab.site.reading(cab, t),
            lab.site.take_done(),
            lab.site.save(&lab.fac),
        )
    };
    let fine = vec![1_000; 240];
    let coarse = [
        7_000, 13_000, 20_000, 35_000, 45_000, 50_000, 30_000, 40_000,
    ];
    assert_eq!(run(&fine), run(&coarse));
}
