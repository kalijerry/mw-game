//! 模组层低温/冷却站点联动、编解码拒收、步长无关确定性与 64 位远坐标隔离测试。

use mw_cold::{Grade, Short};
use mw_machine::{Factory, FluidIo, MachineKind, Mode, Plant, Recipe};
use mw_mod_cold::{ColdReading, ColdSite, CATALOG, SLICE_MS};
use mw_power::{GreedyAllocator, Grid, GridSpec};
use mw_world::{
    BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, LocalPos, Registry, World,
    WorldEvent, AIR,
};

const FAR_X: Coord = 10_000_000_000;
const FAR_Z: Coord = -8_000_000_000;
const fn pos(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}
const fn at(x: Coord, z: Coord) -> BlockPos {
    pos(x, 64, z)
}
const fn far(dx: Coord, dz: Coord) -> BlockPos {
    at(FAR_X + dx, FAR_Z + dz)
}

struct Rig {
    reg: Registry,
    world: World,
    fac: Factory,
    site: ColdSite,
}

impl Rig {
    fn new(chunks: &[ChunkPos]) -> Self {
        let (mut reg, mut world) = (Registry::new(), World::new());
        let alloc = Box::new(GreedyAllocator);
        let mut fac = Factory::new(Plant::new(Grid::new(GridSpec::default()), alloc));
        let (ti, to) = (vec![], vec![]);
        let kind = MachineKind {
            tier: 6,
            slots: 1,
            width: 1,
            input_cap: 16,
            output_cap: 16,
            tanks_in: ti,
            tanks_out: to,
        };
        for (name, _) in CATALOG {
            let full: &'static str = Box::leak(format!("base:{name}").into_boxed_str());
            let id = reg.register(BlockDef::solid(full, 0)).unwrap();
            fac.machines.register(id, kind.clone());
        }
        for &c in chunks {
            world.insert_chunk(c, Chunk::filled(AIR));
        }
        world.drain_events();
        let site = ColdSite::new(&reg);
        Self {
            reg,
            world,
            fac,
            site,
        }
    }
    fn id(&self, name: &str) -> BlockId {
        if name.is_empty() {
            AIR
        } else {
            self.reg.lookup(&format!("base:{name}")).unwrap()
        }
    }
    fn mid(&self, p: BlockPos) -> usize {
        self.fac.machines.machine_at(p).unwrap()
    }
    fn set(&mut self, p: BlockPos, name: &str) {
        if self.world.chunk(p.chunk()).is_none() {
            self.world.insert_chunk(p.chunk(), Chunk::filled(AIR));
            self.world.drain_events();
        }
        self.world.set_block(p, self.id(name));
        let ev = self.world.drain_events();
        self.fac.machines.sync(&mut self.fac.plant, |_| 0, &ev);
        self.site.apply(&mut self.fac, &self.world, &ev);
    }
    fn start(&mut self, p: BlockPos) {
        let modes = vec![Mode {
            duration_ms: 10_000,
            power: 0,
        }];
        let (inputs, outputs, fluids) = (vec![], vec![], FluidIo::default());
        let r = Recipe {
            id: 1,
            min_tier: 0,
            inputs,
            outputs,
            fluids,
            modes,
        };
        let id = self.mid(p);
        self.fac.plant.machine_mut(id).set_order(r, 100, 0).unwrap();
    }
    fn stop(&mut self, p: BlockPos) {
        let id = self.mid(p);
        self.fac.plant.machine_mut(id).cancel_order();
    }
    fn set_cold(&mut self, p: BlockPos, v: u16) {
        let id = self.mid(p);
        self.fac.plant.machine_mut(id).set_cold(v);
    }
    fn tick(&mut self, ms: u64) {
        self.site.tick(&mut self.fac, ms);
    }
    fn read(&self, p: BlockPos) -> ColdReading {
        self.site.reading(p).unwrap()
    }
    fn pm(&self, p: BlockPos) -> u16 {
        self.read(p).permille
    }
    fn cold(&self, p: BlockPos) -> u16 {
        self.fac.plant.machine(self.mid(p)).cold()
    }
    fn cable(&self, p: BlockPos) -> u64 {
        self.site.cables().find(|&(at, _)| at == p).unwrap().1
    }
    fn chain(&mut self, o: BlockPos) {
        let parts = [
            "cooling_tower_wet_t4",
            "cooling_water_main",
            "chiller_water_t4",
            "cold_pipe_lagged",
            "jacket_reactor_t4",
        ];
        for (dx, name) in parts.into_iter().enumerate() {
            self.set(pos(o.x + dx as Coord, o.y, o.z), name);
        }
    }
}

#[test]
fn two_stage_cooling_water_chiller_and_user_wiring() {
    let (tower, wp, ch, rx) = (at(0, 0), at(1, 0), at(2, 0), at(4, 0));
    let mut r = Rig::new(&[tower.chunk()]);
    r.chain(tower);
    r.tick(SLICE_MS);
    assert_eq!(r.read(ch).short, Some(Short::NoSource));
    assert_eq!((r.read(rx).short, r.cold(rx)), (Some(Short::NoSource), 0));

    // 仅启动凉水塔时，制冷机组得水但冷水段仍无冷源。
    r.start(tower);
    r.tick(2 * SLICE_MS);
    assert_eq!(
        (r.read(ch).grade, r.pm(ch), r.pm(rx)),
        (Grade::CoolingWater, 1000, 0)
    );

    // 启动制冷机组后，下游反应器获得满额冷水并更新机器系数。
    r.start(ch);
    r.tick(3 * SLICE_MS);
    assert_eq!(
        (r.read(rx).grade, r.pm(rx), r.cold(rx)),
        (Grade::Chilled, 1000, 1000)
    );

    // 错用冷管隔断冷却水时，制冷机组缺管停供；恢复后两拍内恢复下游供冷。
    r.set(wp, "cold_pipe");
    r.tick(3 * SLICE_MS);
    assert_eq!((r.read(ch).short, r.pm(rx)), (Some(Short::NoPipe), 0));
    r.set(wp, "cooling_water_main");
    r.tick(4 * SLICE_MS);
    assert_eq!(r.cold(ch), 1000);
    r.tick(5 * SLICE_MS);
    assert_eq!(r.cold(rx), 1000);
    r.set(rx, "");
    assert_eq!(r.site.reading(rx), None);
}

#[test]
fn cryo_helium_magnet_and_superconducting_cables() {
    let mut r = Rig::new(&[at(0, 0).chunk()]);
    let (tower, he, n2) = (at(0, 0), at(2, 0), at(2, 2));
    let (mag, c_he, c_n2) = (at(4, 0), at(3, 1), at(3, 3));
    for dz in 0..3 {
        r.set(at(1, dz), "cooling_water_main");
    }
    for (p, n) in [
        (tower, "river_intake_t4"),
        (he, "helium_refrigerator_t6"),
        (n2, "nitrogen_liquefier_t6"),
        (at(3, 0), "cryo_pipe_vacuum"),
        (mag, "sc_magnet"),
        (c_he, "sc_cable_lhe_t6"),
        (at(2, 3), "cryo_pipe"),
        (c_n2, "sc_cable_ln2_t6"),
    ] {
        r.set(p, n);
    }
    r.tick(SLICE_MS);
    assert_eq!(r.site.cryo(&[mag, at(5, 0)]), vec![false, false]);
    assert_eq!((r.cable(c_he), r.cable(c_n2)), (3_000, 3_000));

    // 先让冷站恢复冷却水解除断冷阻断，下一时间片即输出深冷。
    [tower, he, n2].into_iter().for_each(|p| r.start(p));
    r.tick(2 * SLICE_MS);
    r.tick(3 * SLICE_MS);
    let probes = [mag, at(5, 0), pos(4, 65, 0), pos(5, 65, 0)];
    assert_eq!(r.site.cryo(&probes), [true, true, true, false]);
    assert_eq!((r.cable(c_he), r.cable(c_n2)), (108_000, 54_000));
    r.set_cold(mag, 0);
    r.site.relink(&mut r.fac);
    assert_eq!(r.cold(mag), 1000);
}

#[test]
fn save_load_roundtrip_and_rejects_corrupt_payloads() {
    let (base, user) = (at(0, 0), at(4, 0));
    let mut r = Rig::new(&[base.chunk()]);
    r.chain(base);
    r.start(base);
    r.start(at(2, 0));
    r.tick(5 * SLICE_MS);
    let raw = r.site.save();

    let mut back = ColdSite::new(&r.reg);
    r.set_cold(user, 0);
    back.load(&mut r.fac, &raw).unwrap();
    assert_eq!((back.save(), r.cold(user)), (raw.clone(), 1000));

    let (mut ver, mut ext, mut len) = (raw.clone(), raw.clone(), vec![1u8]);
    (ver[0], _) = (2, ext.push(0xaa));
    len.extend(0u64.to_le_bytes());
    len.extend([0i64; 3].into_iter().flat_map(i64::to_le_bytes));
    len.push(250);
    let bad: [&[u8]; 6] = [&[], &ver, &raw[..4], &raw[..raw.len() - 1], &ext, &len];
    for b in bad {
        assert!(ColdSite::new(&r.reg).load(&mut r.fac, b).is_err());
    }
}

#[test]
fn step_size_independent_determinism_and_slice_left() {
    let base = at(0, 0);
    let build = || {
        let mut r = Rig::new(&[base.chunk()]);
        r.chain(base);
        r.start(base);
        r.start(at(2, 0));
        r
    };
    let (mut one, total) = (build(), 5 * SLICE_MS);
    one.tick(total);
    for step in [17u64, 133, 250, 500, 1000] {
        let (mut s, mut now) = (build(), 0u64);
        while now < total {
            now += step.min(s.site.slice_left(now)).min(total - now);
            s.tick(now);
        }
        assert_eq!(one.site.save(), s.site.save());
        assert_eq!(one.read(at(4, 0)), s.read(at(4, 0)));
    }
    let mut d = build();
    d.tick(total);
    d.stop(base);
    d.tick(total + 100);
    assert_eq!(d.pm(at(4, 0)), 1000);
    d.set(at(1, 0), "cold_pipe");
    d.tick(total + 100);
    assert_eq!(d.pm(at(4, 0)), 0);
}

#[test]
fn far_coord_64bit_isolation_and_chunk_events() {
    let near = at(0, 0);
    let (ft, fwp, fq) = (far(0, 0), far(1, 0), far(2, 0));
    let mut r = Rig::new(&[near.chunk(), ft.chunk()]);
    for (t, wp, q) in [(near, at(1, 0), at(2, 0)), (ft, fwp, fq)] {
        r.set(t, "cooling_tower_wet_t4");
        r.set(wp, "cooling_water_main");
        r.set(q, "quench_tank_t4");
        r.start(t);
    }
    r.tick(SLICE_MS);
    assert_eq!((r.pm(at(2, 0)), r.pm(fq)), (1000, 1000));
    r.set(near, "");
    r.tick(2 * SLICE_MS);
    assert_eq!((r.pm(at(2, 0)), r.pm(fq)), (0, 1000));

    let extra_c = far(64, 64).chunk();
    let mut chunk = Chunk::filled(AIR);
    chunk.set(LocalPos::new(1, 2, 3), r.id("sc_magnet"));
    let mag = extra_c.origin().offset([1, 2, 3]);
    r.world.insert_chunk(extra_c, chunk);
    let mut ev = r.world.drain_events();
    ev.push(WorldEvent::ChunkUnloaded(fq.chunk()));
    r.site.apply(&mut r.fac, &r.world, &ev);
    r.tick(3 * SLICE_MS);
    assert_eq!((r.pm(fq), r.read(mag).grade), (1000, Grade::Helium));

    let mut back = ColdSite::new(&r.reg);
    back.load(&mut r.fac, &r.site.save()).unwrap();
    let (rq, rm) = (back.reading(fq).unwrap(), back.reading(mag).unwrap());
    assert_eq!((rq.permille, rm.grade), (1000, Grade::Helium));
}
