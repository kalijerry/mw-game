//! 发射场模组接线集成测试：清单与组装联动、点火控制、编解码校验、步长确定性与远坐标隔离。

use mw_mod_launch::{
    Blocks, Cargo, LaunchIo, LaunchSite, Model, Phase, SiteStall, CLIMB_MS, COUNT_MS, IDLE_POWER,
    LAUNCH_POWER, MANIFEST, TICK_MS,
};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, CHUNK_SIZE};
use std::collections::BTreeMap;

const ROCKET: u32 = 11;
const CAN: u32 = 12;
const SAMPLE: u32 = 13;
const ZERO: BlockPos = BlockPos::new(0, 0, 0);
const PAD: BlockPos = BlockPos::new(40, 8, 40);
const DOCK: BlockPos = BlockPos::new(10, 8, 40);
const TOWER: BlockPos = BlockPos::new(50, 8, 40);
const DESK: BlockPos = BlockPos::new(4, 8, 4);
const FAR: i64 = 1_000_000_000_000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Slots {
    inp: BTreeMap<(BlockPos, u32), u64>,
    out: BTreeMap<(BlockPos, u32), u64>,
}

impl LaunchIo for Slots {
    fn take(&mut self, at: BlockPos, item: u32, n: u64) -> u64 {
        let have = self.inp.entry((at, item)).or_default();
        let got = n.min(*have);
        *have -= got;
        got
    }

    fn put(&mut self, at: BlockPos, item: u32, n: u64) -> u64 {
        *self.out.entry((at, item)).or_default() += n;
        n
    }
}

const PARTS: [([i64; 3], &str); 4] = [
    ([40, 8, 40], "pad"),
    ([10, 8, 40], "dock"),
    ([50, 8, 40], "tower"),
    ([4, 8, 4], "desk"),
];

fn registry() -> Registry {
    let mut reg = Registry::new();
    for name in ["pad", "dock", "tower", "desk", "stone"] {
        reg.register(BlockDef::solid(&format!("base:{name}"), 1))
            .unwrap();
    }
    reg
}

fn fresh(reg: &Registry) -> LaunchSite {
    let names = Blocks {
        pad: "pad",
        dock: "dock",
        tower: "tower",
        desk: "desk",
    };
    let model = Model {
        cargo: None,
        rocket: ROCKET,
        cans: 4,
        mission_ms: 60_000,
        gains: vec![(SAMPLE, 3)],
        booster: None,
        batches: 1,
        batch_gap_ms: 0,
    };
    LaunchSite::new(reg, names, Some(CAN), vec![model])
}

fn insert_area(world: &mut World, base: BlockPos) {
    let o = base.chunk();
    for (cx, cz) in (0..6).flat_map(|x| (0..4).map(move |z| (x, z))) {
        world.insert_chunk(
            ChunkPos::new(o.x + cx, o.y, o.z + cz),
            Chunk::filled(mw_world::AIR),
        );
    }
    world.drain_events();
}

fn shift(base: BlockPos, d: [i64; 3]) -> BlockPos {
    BlockPos::new(base.x + d[0], base.y + d[1], base.z + d[2])
}

fn build_site(site: &mut LaunchSite, world: &mut World, reg: &Registry, base: BlockPos) {
    for (off, name) in PARTS {
        let id = reg.lookup(&format!("base:{name}")).unwrap();
        world.set_block(shift(base, off), id);
    }
    let events = world.drain_events();
    site.apply(world, &events);
    site.set_power(shift(base, [4, 8, 4]), true);
}

fn stock_site(slots: &mut Slots, base: BlockPos, cans: u64) {
    slots.inp.insert((shift(base, [10, 8, 40]), ROCKET), 1);
    slots.inp.insert((shift(base, [40, 8, 40]), CAN), cans);
}
fn setup(reg: &Registry, cans: u64) -> (World, LaunchSite, Slots) {
    let (mut world, mut site, mut slots) = (World::new(), fresh(reg), Slots::default());
    insert_area(&mut world, ZERO);
    build_site(&mut site, &mut world, reg, ZERO);
    stock_site(&mut slots, ZERO, cans);
    (world, site, slots)
}
fn step_ticks(site: &mut LaunchSite, slots: &mut Slots, ticks: u64) {
    for _ in 0..ticks {
        site.advance(TICK_MS, slots);
    }
}

#[test]
fn manifest_and_chunk_load_wiring() {
    assert_eq!(MANIFEST.id, "launch");
    assert_eq!(MANIFEST.namespaces, &["launch"]);
    assert_eq!(MANIFEST.domains, &["workshop_launch"]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());

    let reg = registry();
    let missing = Blocks {
        pad: "x",
        dock: "y",
        tower: "z",
        desk: "w",
    };
    let mut empty_site = LaunchSite::new(&reg, missing, Some(CAN), vec![]);
    let mut world = World::new();
    insert_area(&mut world, ZERO);
    build_site(&mut empty_site, &mut world, &reg, ZERO);
    assert_eq!(empty_site.pads().count(), 0);
    assert!(!empty_site.is_part(PAD));

    // 先把方块写进区块再触发 ChunkLoaded，模组应能完整发现并配成一套。
    let mut loaded = World::new();
    let size = CHUNK_SIZE as i64;
    for (cx, cz) in (0..6).flat_map(|x| (0..4).map(move |z| (x, z))) {
        let mut chunk = Chunk::filled(mw_world::AIR);
        for (off, name) in PARTS {
            let pos = shift(ZERO, off);
            if pos.chunk() == ChunkPos::new(cx, 0, cz) {
                let id = reg.lookup(&format!("base:{name}")).unwrap();
                let lx = (pos.x - cx * size) as u8;
                let lz = (pos.z - cz * size) as u8;
                chunk.set(mw_world::LocalPos::new(lx, pos.y as u8, lz), id);
            }
        }
        loaded.insert_chunk(ChunkPos::new(cx, 0, cz), chunk);
    }
    let mut site = fresh(&reg);
    let events = loaded.drain_events();
    site.apply(&loaded, &events);
    site.set_power(DESK, true);
    assert!(site.is_part(PAD) && site.pad_of(TOWER) == Some(PAD));
    assert_eq!(
        (site.pad_of(DOCK), site.pad_of(DESK)),
        (Some(PAD), Some(PAD))
    );
    assert_eq!(site.view(PAD).unwrap().stall, Some(SiteStall::NoRocket));

    // 区块流出后不丢失已注册发射场。
    loaded.remove_chunk(PAD.chunk());
    let unload_events = loaded.drain_events();
    site.apply(&loaded, &unload_events);
    assert_eq!(site.pads().collect::<Vec<_>>(), vec![PAD]);
    assert_eq!(site.view(DESK).unwrap().stall, Some(SiteStall::NoRocket));
}

#[test]
fn hold_ignition_power_cut_and_orbital_supply() {
    let reg = registry();
    let (_world, mut site, mut slots) = setup(&reg, 2);

    assert!(!site.set_hold(BlockPos::new(99, 8, 99), true));
    assert!(site.set_hold(DOCK, true));
    assert!(!site.go(TOWER));
    assert_eq!(site.demands(), vec![(DESK, 0, IDLE_POWER)]);

    // 转运 15s 后开始加注；仅 2 罐推进剂会停在 NoFuel。
    step_ticks(&mut site, &mut slots, 300);
    assert_eq!(site.demands(), vec![(DESK, 0, LAUNCH_POWER)]);
    step_ticks(&mut site, &mut slots, 60);
    assert_eq!(site.view(PAD).unwrap().stall, Some(SiteStall::NoFuel));
    assert!(!site.go(DESK));

    // 补足推进剂并加满后进入 Held；断电优先报 Power，复电回到 Held。
    slots.inp.insert((PAD, CAN), 4);
    step_ticks(&mut site, &mut slots, 60);
    assert_eq!(site.view(PAD).unwrap().stall, Some(SiteStall::Held));
    site.set_power(DESK, false);
    assert_eq!(site.view(PAD).unwrap().stall, Some(SiteStall::Power));
    site.set_power(DESK, true);
    assert_eq!(site.view(PAD).unwrap().stall, Some(SiteStall::Held));

    assert!(site.go(TOWER));
    step_ticks(&mut site, &mut slots, (COUNT_MS + CLIMB_MS) / TICK_MS + 2);
    assert_eq!(site.view(PAD).unwrap().state.flights.len(), 1);

    // 在轨飞行不依赖控制台供电，断电仍照常返航交付。
    site.set_power(DESK, false);
    step_ticks(&mut site, &mut slots, 60_000 / TICK_MS);
    assert_eq!(slots.out.get(&(DOCK, SAMPLE)), Some(&3));

    // 轨道站直供：未齐备时拒绝 Process，齐备并有电氧后扣减两次。
    assert!(!site.supply(Cargo::Process));
    for c in [
        Cargo::Hub,
        Cargo::Grid,
        Cargo::Air,
        Cargo::Lab,
        Cargo::Batteries,
        Cargo::Water,
    ] {
        assert!(site.supply(c));
    }
    assert!(site.supply(Cargo::Process));
    assert!(site.supply(Cargo::Process));
    assert!(!site.supply(Cargo::Process));
}

#[test]
fn save_load_rejects_corrupted_and_keeps_original_state() {
    let reg = registry();
    let (_world, mut site, mut slots) = setup(&reg, 6);
    assert!(site.set_hold(PAD, true));
    step_ticks(&mut site, &mut slots, 400);
    let bytes = site.save();
    let snap_view = site.view(PAD).unwrap();
    let snap_demands = site.demands();

    let mut bad_cases: Vec<Vec<u8>> =
        vec![vec![], bytes[..5].into(), bytes[..bytes.len() - 1].into()];
    for (idx, val) in [(0, 99), (8, 9), (9, 4)] {
        // 0=version, 8=tag, 9=turn（首条 DESK 变长 3B）
        let mut buf = bytes.clone();
        buf[idx] = val;
        bad_cases.push(buf);
    }
    let mut trailing = bytes.clone();
    trailing.push(0xAB);
    bad_cases.push(trailing);
    for bad in &bad_cases {
        assert!(site.load(bad).is_err());
    }
    assert_eq!(site.view(PAD).unwrap(), snap_view);
    assert_eq!(site.demands(), snap_demands);

    let mut restored = fresh(&reg);
    restored.load(&bytes).unwrap();
    assert_eq!(restored.save(), bytes);
    assert_eq!(restored.view(PAD).unwrap(), snap_view);
}

#[test]
fn step_size_determinism_and_far_coord_isolation() {
    let reg = registry();
    let total_ms: u64 = 90_000;
    let run = |steps: &[u64]| {
        let (_world, mut site, mut slots) = setup(&reg, 8);
        let (mut elapsed, mut idx) = (0_u64, 0_usize);
        while elapsed < total_ms {
            let dt = steps[idx % steps.len()].min(total_ms - elapsed);
            site.advance(dt, &mut slots);
            elapsed += dt;
            idx += 1;
        }
        (site.save(), site.view(PAD), site.demands(), slots)
    };
    let fixed = run(&[TICK_MS]);
    let mixed = run(&[17, 33, 50, 125, 25, 100, 1, 49, 200]);
    assert_eq!(fixed, mixed);

    // 两个远坐标发射场互不抢占配套，且存档往返保持 64 位坐标精度。
    let (a, b) = (BlockPos::new(FAR, 0, FAR), BlockPos::new(-FAR, 0, -FAR));
    let (mut world, mut site, mut slots) = (World::new(), fresh(&reg), Slots::default());
    for (base, cans) in [(a, 8), (b, 6)] {
        insert_area(&mut world, base);
        build_site(&mut site, &mut world, &reg, base);
        stock_site(&mut slots, base, cans);
    }

    let (pad_a, pad_b) = (shift(a, [40, 8, 40]), shift(b, [40, 8, 40]));
    assert_eq!(site.pad_of(shift(a, [50, 8, 40])), Some(pad_a));
    assert_eq!(site.pad_of(shift(b, [50, 8, 40])), Some(pad_b));
    assert_eq!(site.view(pad_a).unwrap().state.phase, Phase::Empty);
    step_ticks(&mut site, &mut slots, total_ms / TICK_MS);
    assert_eq!(slots.out.get(&(shift(a, [10, 8, 40]), SAMPLE)), Some(&3));
    assert_eq!(slots.out.get(&(shift(b, [10, 8, 40]), SAMPLE)), Some(&3));
    let mut loaded = fresh(&reg);
    loaded.load(&site.save()).unwrap();
    assert_eq!(loaded.pad_of(shift(a, [10, 8, 40])), Some(pad_a));
    assert_eq!(loaded.pad_of(shift(b, [10, 8, 40])), Some(pad_b));
    assert_eq!(loaded.view(pad_a), site.view(pad_a));
    assert_eq!(loaded.view(pad_b), site.view(pad_b));
}
