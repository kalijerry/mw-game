//! 集成测试：`mw-mod-haul` 的清单、方块登记、路格重测、发运生命周期、存档恢复与确定性。

use std::collections::BTreeMap;

use mw_mod_haul::{
    Delivery, HaulSite, Limit, Stall, YardIo, CRADLE, JOBS, KEYS, MANIFEST, MAX_PARTS,
};
use mw_runtime::Coord;
use mw_world::{
    BlockDef, BlockId, BlockPos, Chunk, ChunkPos, LocalPos, Registry, World, AIR, CHUNK_SIZE,
};

const FAR_X: Coord = 1_000_000_000_000;
const BASE_Y: Coord = 64;
const FAR_Z: Coord = -2_000_000_000_000;

struct TestBlocks {
    reg: Registry,
    stone: BlockId,
    yard: BlockId,
    road: BlockId,
    pad: BlockId,
    crane_heavy: BlockId,
}

impl TestBlocks {
    fn new() -> Self {
        let mut reg = Registry::new();
        let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        let mut ids = BTreeMap::new();
        for key in KEYS {
            let def = BlockDef::solid(&format!("base:{key}"), 2);
            ids.insert(key, reg.register(def).unwrap());
        }
        Self {
            reg,
            stone,
            yard: ids["haul_yard"],
            road: ids["haul_road"],
            pad: ids["haul_pad"],
            crane_heavy: ids["haul_crane_heavy"],
        }
    }
}

#[derive(Default)]
struct MockIo {
    stock: BTreeMap<(BlockPos, &'static str), u32>,
    delivered: Vec<(BlockPos, Vec<(String, u32)>)>,
    reject_delivery: bool,
}

impl MockIo {
    fn stock_job(&mut self, yard: BlockPos, job_idx: usize, carrier: &'static str) {
        for &(key, n) in JOBS[job_idx].inputs {
            *self.stock.entry((yard, key)).or_default() += n;
        }
        *self.stock.entry((yard, carrier)).or_default() += 1;
    }

    fn stock_of(&self, yard: BlockPos, key: &'static str) -> u32 {
        self.stock.get(&(yard, key)).copied().unwrap_or(0)
    }
}

impl YardIo for MockIo {
    fn stock(&mut self, yard: [Coord; 3], key: &str) -> u32 {
        let pos = BlockPos::new(yard[0], yard[1], yard[2]);
        self.stock
            .iter()
            .find_map(|((p, k), &n)| (*p == pos && *k == key).then_some(n))
            .unwrap_or(0)
    }

    fn take(&mut self, yard: [Coord; 3], key: &str, n: u32) {
        let pos = BlockPos::new(yard[0], yard[1], yard[2]);
        if let Some((_, c)) = self
            .stock
            .iter_mut()
            .find(|((p, k), _)| *p == pos && *k == key)
        {
            *c = c.saturating_sub(n);
        }
    }

    fn deliver(&mut self, pad: [Coord; 3], items: &[(&str, u32)]) -> bool {
        if self.reject_delivery {
            return false;
        }
        let owned = items.iter().map(|&(k, n)| (k.to_string(), n)).collect();
        self.delivered
            .push((BlockPos::new(pad[0], pad[1], pad[2]), owned));
        true
    }
}

fn put(world: &mut World, pos: BlockPos, id: BlockId) {
    let cp = pos.chunk();
    if world.chunk(cp).is_none() {
        world.insert_chunk(cp, Chunk::filled(AIR));
    }
    world.set_block(pos, id);
}

fn flush(site: &mut HaulSite, world: &mut World) -> Vec<(BlockPos, Vec<(&'static str, u32)>)> {
    let events = world.drain_events();
    site.apply(world, &events)
}

fn build_line(world: &mut World, b: &TestBlocks, o: BlockPos) -> (BlockPos, BlockPos, BlockPos) {
    let (yard, road, pad, crane) = (
        o.offset([0, 0, 1]),
        o.offset([1, 0, 1]),
        o.offset([2, 0, 1]),
        o.offset([2, 0, 5]),
    );
    for p in [yard, pad, crane] {
        put(world, p.offset([0, -1, 0]), b.stone);
    }
    for dz in -1..=1 {
        let cell = road.offset([0, 0, dz]);
        put(world, cell.offset([0, -1, 0]), b.stone);
        put(world, cell, b.road);
    }
    put(world, yard, b.yard);
    put(world, pad, b.pad);
    put(world, crane, b.crane_heavy);
    (yard, road, pad)
}

#[test]
fn manifest_and_missing_registry_keys() {
    assert_eq!(MANIFEST.id, "haul");
    assert_eq!(MANIFEST.namespaces, &["haul"]);
    assert_eq!(MANIFEST.domains, &["workshop_haul"]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert_eq!(KEYS.len(), 8);

    let mut site = HaulSite::new(&Registry::new());
    let mut world = World::new();
    let pos = BlockPos::new(0, BASE_Y, 0);
    put(&mut world, pos, BlockId(1));
    assert!(flush(&mut site, &mut world).is_empty());
    assert!(site.view(pos).is_none());
}

#[test]
fn lifecycle_delivery_and_output_full_backpressure() {
    let blocks = TestBlocks::new();
    let mut world = World::new();
    let (yard, _road, pad) = build_line(&mut world, &blocks, BlockPos::new(FAR_X, BASE_Y, FAR_Z));
    let mut site = HaulSite::new(&blocks.reg);
    assert!(flush(&mut site, &mut world).is_empty());

    let mut io = MockIo {
        reject_delivery: true,
        ..MockIo::default()
    };
    io.stock_job(yard, 0, "haul_flatbed");
    site.advance(1000, &mut io);

    let view = site.view(yard).expect("yard registered");
    assert_eq!(view.stall, None);
    let run = view.run.expect("run started");
    assert_eq!((run.job, run.parts, run.pad), (0, 1, [pad.x, pad.y, pad.z]));
    assert_eq!(io.stock_of(yard, JOBS[0].inputs[0].0), 0);
    assert!(!site.set_job(yard, 1) && !site.set_parts(yard, 2));

    site.advance(run.total, &mut io);
    let blocked = site.view(yard).unwrap();
    assert_eq!(blocked.stall, Some(Stall::OutputFull));
    assert!(blocked.run.is_some() && site.take_done().is_empty());

    io.reject_delivery = false;
    site.advance(1000, &mut io);
    assert_eq!(site.view(yard).unwrap().run, None);
    let expected = vec![(JOBS[0].output.0.to_string(), JOBS[0].output.1)];
    assert_eq!(io.delivered, vec![(pad, expected)]);
    assert_eq!(
        site.take_done(),
        vec![Delivery {
            job: 0,
            split: false,
            water: false,
            tandem: false
        }]
    );
    assert!(site.take_done().is_empty());
}

#[test]
fn clearance_remeasure_and_validation_boundaries() {
    let blocks = TestBlocks::new();
    let mut world = World::new();
    let (yard, road, _pad) = build_line(&mut world, &blocks, BlockPos::new(0, BASE_Y, 0));
    let mut site = HaulSite::new(&blocks.reg);
    flush(&mut site, &mut world);

    assert!(!site.set_job(yard, JOBS.len() as u8));
    assert!(!site.set_parts(yard, 0));
    assert!(!site.set_parts(yard, (MAX_PARTS as u8).saturating_add(1)));
    assert!(!site.set_job(road, 0) && !site.set_parts(road, 1));

    let mut io = MockIo::default();
    site.advance(1000, &mut io);
    assert_eq!(
        site.view(yard).unwrap().stall,
        Some(Stall::Material(JOBS[0].inputs[0].0))
    );

    io.stock_job(yard, 0, "haul_flatbed");
    for dz in -1..=1 {
        put(&mut world, road.offset([0, 2, dz]), blocks.stone);
    }
    flush(&mut site, &mut world);
    site.advance(1000, &mut io);
    match site.view(yard).unwrap().stall {
        Some(Stall::Blocked(b, pos)) => {
            assert_eq!(b.limit, Limit::Clearance);
            assert!(pos.is_some_and(|p| p[0] == road.x && p[1] == road.y));
        }
        other => panic!("expected clearance block stall, got {other:?}"),
    }

    for dz in -1..=1 {
        put(&mut world, road.offset([0, 2, dz]), AIR);
    }
    flush(&mut site, &mut world);
    site.advance(1000, &mut io);
    assert!(site.view(yard).unwrap().run.is_some());
}

#[test]
fn chunk_scan_save_load_refund_and_determinism() {
    let blocks = TestBlocks::new();
    let mut world = World::new();
    let cp = ChunkPos::new(2, 4, -3);
    let cs = Coord::from(CHUNK_SIZE);
    let origin = BlockPos::new(cp.x * cs, cp.y * cs + 1, cp.z * cs + 1);
    let mut chunk = Chunk::filled(AIR);
    for (x, z) in [(0, 1), (1, 0), (1, 1), (1, 2), (2, 1), (2, 5)] {
        chunk.set(LocalPos::new(x, 0, z), blocks.stone);
    }
    chunk.set(LocalPos::new(0, 1, 1), blocks.yard);
    for z in 0..=2 {
        chunk.set(LocalPos::new(1, 1, z), blocks.road);
    }
    chunk.set(LocalPos::new(2, 1, 1), blocks.pad);
    chunk.set(LocalPos::new(2, 1, 5), blocks.crane_heavy);
    world.insert_chunk(cp, chunk);

    let mut site_a = HaulSite::new(&blocks.reg);
    flush(&mut site_a, &mut world);
    assert!(site_a.view(origin).is_some() && site_a.set_parts(origin, 1));

    let mut io_a = MockIo::default();
    io_a.stock_job(origin, 0, "haul_flatbed");
    site_a.advance(1000, &mut io_a);
    let total = site_a.view(origin).unwrap().run.unwrap().total;

    let saved = site_a.save();
    let mut restored = HaulSite::new(&blocks.reg);
    assert!(restored.load(b"corrupt").is_err());
    restored.load(&saved).expect("valid snapshot loads");
    assert_eq!(restored.view(origin), site_a.view(origin));

    let mut io_r = MockIo::default();
    site_a.advance(total, &mut io_a);
    for _ in 0..(total / 250) {
        restored.advance(250, &mut io_r);
    }
    restored.advance(total % 250, &mut io_r);
    assert_eq!(restored.view(origin), site_a.view(origin));
    assert_eq!(restored.take_done(), site_a.take_done());
    assert_eq!(io_r.delivered, io_a.delivered);

    io_a.stock_job(origin, 0, "haul_flatbed");
    site_a.advance(1000, &mut io_a);
    put(&mut world, origin, AIR);
    let shed = flush(&mut site_a, &mut world);
    assert_eq!(shed, vec![(origin, JOBS[0].inputs.to_vec())]);
    assert!(!shed[0].1.iter().any(|&(k, _)| k == CRADLE));
    assert!(site_a.view(origin).is_none());
}
