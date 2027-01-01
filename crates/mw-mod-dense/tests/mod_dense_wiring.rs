//! `mw-mod-dense` 集成接线测试：清单与编号解析、邻格计数、64 位远坐标、
//! 压机/烧结炉生命周期、停机原因、步长无关确定性、区块加载与存读档容错。

use mw_endgame::dense_works::{Aim, MATERIALS};
use mw_machine::{CableKind, Factory, MachineKind, Plant, SiteKind, SiteSpec};
use mw_mod_dense::{
    DenseIds, DenseSite, Wait, FURNACE, FURNACE_POWER, HOT_SLEEVE, MANIFEST, OVEN, POWER_TIER,
    PRESS, PRESS_POWER, SENSITIVE, SHIELD, SLEEVE,
};
use mw_power::{FlowAllocator, Grid, GridSpec, SourceKind};
use mw_world::{
    BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, Coord, Face, Registry, World, WorldEvent,
    AIR,
};
use std::collections::BTreeMap;

const FAR_X: Coord = 50_000_000_000;
const FAR_Z: Coord = -40_000_000_000;
const WIRE_NAME: &str = "base:test_hv_wire";

const fn far(dx: Coord, dy: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(FAR_X + dx, 64 + dy, FAR_Z + dz)
}

fn build_item_map() -> (BTreeMap<String, u32>, DenseIds) {
    let mut map = BTreeMap::new();
    let mut put = |k: String| {
        let id = map.len() as u32 + 1;
        map.entry(k).or_insert(id);
    };
    for m in &MATERIALS {
        put(DenseIds::ordinary(m));
        put(DenseIds::powder(m, true));
        put(DenseIds::blank(m));
        for aim in Aim::ALL {
            if m.takes(aim) {
                put(DenseIds::core(m, aim));
            }
        }
    }
    put(SLEEVE.to_owned());
    put(HOT_SLEEVE.to_owned());
    let ids = DenseIds::resolve(|k| map.get(k).copied()).expect("全部致密核物品编号应可解析");
    (map, ids)
}

struct Rig {
    reg: Registry,
    world: World,
    factory: Factory,
    site: DenseSite,
    items: BTreeMap<String, u32>,
    wire: BlockId,
}

impl Rig {
    fn new() -> Self {
        let (mut reg, world) = (Registry::new(), World::new());
        let alloc = Box::new(FlowAllocator);
        let mut factory = Factory::new(Plant::new(Grid::new(GridSpec::default()), alloc));
        let (tanks_in, tanks_out) = (vec![], vec![]);
        let kind = MachineKind {
            tier: POWER_TIER,
            slots: 1,
            width: 1,
            input_cap: 2_000,
            output_cap: 64,
            tanks_in,
            tanks_out,
        };
        for name in [PRESS, FURNACE] {
            let id = reg.register(BlockDef::solid(name, 0)).unwrap();
            factory.machines.register(id, kind.clone());
        }
        for name in [OVEN, SHIELD, SENSITIVE[0]] {
            reg.register(BlockDef::solid(name, 0)).unwrap();
        }
        let wire = reg.register(BlockDef::solid(WIRE_NAME, 0)).unwrap();
        let cable = CableKind {
            rated_tier: POWER_TIER,
            capacity: 20_000,
        };
        factory.cables.register(wire, cable);
        let (items, ids) = build_item_map();
        let site = DenseSite::install(&mut factory, &reg, Some(ids));
        Self {
            reg,
            world,
            factory,
            site,
            items,
            wire,
        }
    }

    fn ensure_chunk(&mut self, pos: BlockPos) {
        let c = pos.chunk();
        if !self.world.is_loaded(c) {
            self.world.insert_chunk(c, Chunk::filled(AIR));
            self.world.drain_events();
        }
    }

    fn place(&mut self, pos: BlockPos, id: BlockId) {
        self.ensure_chunk(pos);
        self.world.set_block(pos, id);
        let events = self.world.drain_events();
        self.factory.on_events(&self.world, &events);
        self.site.apply(&mut self.factory, &self.world, &events);
        self.site.relink(&self.factory);
    }

    fn place_named(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(name).unwrap();
        self.place(pos, id);
    }

    fn power_near(&mut self, pos: BlockPos) {
        let wire_pos = pos.neighbor(Face::PosY);
        let gen_pos = wire_pos.neighbor(Face::PosX);
        self.place(wire_pos, self.wire);
        self.ensure_chunk(gen_pos);
        let kind = SiteKind::Source {
            kind: SourceKind::Fuel,
            max_output: 10_000,
        };
        let spec = SiteSpec {
            tier: POWER_TIER,
            width: 1,
            priority: 3,
            kind,
        };
        self.factory
            .set_site_terminals_for("dense_gen", &[(gen_pos, spec)]);
        let idx = self.factory.power.site_source(gen_pos).expect("测试电源");
        self.factory.plant.grid_mut().add_fuel(idx, 50_000_000_000);
    }

    fn machine(&self, pos: BlockPos) -> std::sync::Arc<std::sync::RwLock<mw_machine::Machine>> {
        let id = self.factory.machines.machine_at(pos).expect("机器");
        let weak = self.factory.plant.machine_handle(id).unwrap();
        weak.upgrade().unwrap()
    }
    fn stock(&self, pos: BlockPos, key: &str, count: u32) {
        let m = self.machine(pos);
        let added = m.write().unwrap().input.insert(self.items[key], count);
        assert_eq!(added, count, "投料应全部放入 {key}");
    }
    fn out_count(&self, pos: BlockPos, key: &str) -> u32 {
        self.machine(pos)
            .read()
            .unwrap()
            .output
            .count(self.items[key])
    }
    fn advance(&mut self, target_ms: u64) {
        self.factory.plant.advance_to(target_ms).unwrap();
    }
}

#[test]
fn manifest_and_ids_resolution() {
    assert_eq!(MANIFEST.id, "dense");
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert_eq!(
        (MANIFEST.namespaces, MANIFEST.domains),
        (&["dense"][..], &["workshop_dense_works"][..])
    );
    assert_eq!(DenseIds::ordinary(&MATERIALS[0]), "iron_dust");
    let red = MATERIALS.iter().find(|m| m.key == "red_crystal").unwrap();
    assert_eq!(DenseIds::ordinary(red), "red_crystal");
    let (map, _) = build_item_map();
    for drop_key in [SLEEVE, HOT_SLEEVE, "clean_iron"] {
        let miss = |k: &str| (k != drop_key).then(|| map.get(k).copied()).flatten();
        assert!(DenseIds::resolve(miss).is_none());
    }
}

#[test]
fn terminal_blocks_and_install_without_ids() {
    let mut reg = Registry::new();
    let press = reg.register(BlockDef::solid(PRESS, 0)).unwrap();
    let furnace = reg.register(BlockDef::solid(FURNACE, 0)).unwrap();
    assert_eq!(DenseSite::terminal_blocks(&reg), vec![press, furnace]);
    let mut factory = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ));
    let mut site = DenseSite::install(&mut factory, &reg, None);
    let mut world = World::new();
    let p = far(0, 0, 0);
    world.insert_chunk(p.chunk(), Chunk::filled(AIR));
    world.set_block(p, press);
    let events = world.drain_events();
    site.apply(&mut factory, &world, &events);
    assert!(site.devices().is_empty());
    assert!(site.reading(p).is_none());
    let saved = site.save(&factory);
    assert!(site.load(&saved).is_ok());
}

#[test]
fn neighbors_far_coords_and_validation() {
    let mut rig = Rig::new();
    let (p, f) = (far(2, 0, 2), far(20, 0, 2));
    rig.place_named(p, PRESS);
    rig.place_named(f, FURNACE);
    assert_eq!(rig.site.devices(), vec![p, f]);
    assert_eq!(rig.site.reading(p).unwrap().wait, Some(Wait::Oven));
    rig.place_named(far(3, 0, 2), OVEN);
    rig.place_named(far(3, 0, 3), OVEN); // 斜对角不计
    let pr = rig.site.reading(p).unwrap();
    assert_eq!(pr.work.unwrap().rig.ovens, 1);
    assert_eq!(pr.wait, Some(Wait::Powder));
    rig.place_named(far(26, 0, 2), SENSITIVE[0]); // 刚好在半径 6
    rig.place_named(far(27, 0, 2), SENSITIVE[0]); // 超出半径 6
    rig.place_named(far(22, 0, 2), SHIELD); // 刚好在半径 2
    rig.place_named(far(23, 0, 2), SHIELD); // 超出半径 2
    let fr = rig.site.reading(f).unwrap().work.unwrap_err();
    assert_eq!((fr.rig.sensitive, fr.rig.shields), (1, 1));
    let bad = mw_mod_dense::PressSet {
        material: MATERIALS.len() as u8,
        ..Default::default()
    };
    assert!(!rig.site.set_press(p, bad));
    assert!(!rig.site.set_press(f, mw_mod_dense::PressSet::default()));
    assert!(!rig.site.set_aim(p, Aim::Bearing));
    assert!(!rig.site.set_aim(f, Aim::Storage));
    assert!(rig.site.set_aim(f, Aim::Bearing));
}

#[test]
fn press_lifecycle_and_step_determinism() {
    let run = |step_ms: u64| {
        let mut rig = Rig::new();
        let p = far(4, 0, 4);
        rig.power_near(p);
        rig.place_named(p, PRESS);
        rig.place_named(p.neighbor(Face::PosX), OVEN);
        rig.stock(
            p,
            &DenseIds::powder(&MATERIALS[0], true),
            MATERIALS[0].powder(true),
        );
        rig.stock(p, SLEEVE, 1);
        assert_eq!(rig.site.reading(p).unwrap().wait, Some(Wait::Power));
        let mut now = 0u64;
        while now < 320_000 {
            now = (now + step_ms).min(320_000);
            rig.advance(now);
            if rig.site.reading(p).unwrap().made >= 1 {
                break;
            }
        }
        let r = rig.site.reading(p).unwrap();
        let done = rig.site.take_done();
        assert_eq!(r.made, 1, "压机应完成 1 个坯 (step={step_ms}): {r:?}");
        assert_eq!(rig.out_count(p, &DenseIds::blank(&MATERIALS[0])), 1);
        assert_eq!(done.pressed[0], 1);
        assert!(PRESS_POWER > 0 && FURNACE_POWER[0] > FURNACE_POWER[1]);
        (r, done)
    };
    assert_eq!(run(1_000), run(5_000));
}

#[test]
fn furnace_cooling_wait_and_save_restore() {
    let mut rig = Rig::new();
    let f = far(6, 0, 6);
    rig.place_named(f, FURNACE);
    rig.power_near(f);
    assert_eq!(rig.site.reading(f).unwrap().wait, Some(Wait::Blank));
    rig.stock(f, &DenseIds::blank(&MATERIALS[0]), 1);
    assert_eq!(rig.site.reading(f).unwrap().wait, Some(Wait::Cooling));
    rig.site.set_cooling(|_| (1_000, true));
    assert_eq!(rig.site.reading(f).unwrap().wait, Some(Wait::Power));
    rig.advance(10_000);
    let mid = rig.site.save(&rig.factory);
    let (mut bad, mut trail) = (mid.clone(), mid.clone());
    bad[0] = 99;
    trail.push(0);
    for broken in [&bad[..], &trail[..], &mid[..mid.len() - 1]] {
        assert!(rig.site.load(broken).is_err());
    }
    let saved_reading = rig.site.reading(f).unwrap();
    rig.place(f, AIR);
    assert!(rig.site.reading(f).is_none());
    rig.place_named(f, FURNACE);
    rig.site.set_cooling(|_| (1_000, true));
    assert_eq!(rig.site.reading(f).unwrap().made, saved_reading.made);
    let c_pos = far(40, 0, 40);
    rig.ensure_chunk(c_pos);
    rig.world.set_block(c_pos, rig.reg.lookup(FURNACE).unwrap());
    rig.world.drain_events();
    let ev = [WorldEvent::ChunkLoaded(c_pos.chunk())];
    rig.site.apply(&mut rig.factory, &rig.world, &ev);
    assert!(rig.site.reading(c_pos).is_some());
    assert!(rig.site.load(&mid).is_ok());
}
