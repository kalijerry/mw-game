//! 多方块结构模组接线集成测试：分片去重与蓝图装配、命令与存档编解码校验、步长确定性与远坐标隔离。

use mw_content::{Shard, ShardEntry};
use mw_mod_structure::{
    kiln_blueprint_json, kiln_bricks, process_sample_blueprint, register_shards,
    smelter_blueprint_parts, StructureChanged, StructureModule, StructureSite, StructureSnapshot,
    KILN_BLOCKS, MANIFEST, MINI_KILN, STANDARD_KINDS, STRUCTURE_ID,
};
use mw_runtime::{
    BuildError, Builder, Context, MemoryStore, Module, ModuleSet, RawCmd, Reader, Stage, System,
    Wake, World as RuntimeWorld, WorldConfig, Writer,
};
use mw_structure::PortKind;
use mw_world::{
    BlockAccess, BlockDef, BlockPos, BlockRegistry, Chunk, Registry, World as VoxelWorld, AIR,
};
use std::sync::{Arc, Mutex};

const FAR_A: BlockPos = BlockPos::new(1_000_000_000_006, 20, -2_000_000_000_000);
const FAR_B: BlockPos = BlockPos::new(-1_500_000_000_005, -64, 3_000_000_000_007);

#[derive(Clone, Default)]
struct Obs(Arc<Mutex<Vec<(usize, usize)>>>, Option<Shard>);
impl System for Obs {
    type Snapshot = ();
    fn name(&self) -> &'static str {
        "base:structure_wiring_obs"
    }
    fn stage(&self) -> Stage {
        Stage::Snapshot
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let evs = ctx.events::<StructureChanged>();
        self.0
            .lock()
            .unwrap()
            .extend(evs.map(|(_, e)| (e.formed, e.tracked)));
        Wake::EveryTick
    }
    fn snapshot(&self) {}
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self::default())
    }
}
impl Module for Obs {
    fn id(&self) -> &'static str {
        "base:structure_wiring_obs"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        if let Some(shard) = &self.1 {
            let c = register_shards(b, std::slice::from_ref(shard))?;
            assert!(c.total == 7 && STANDARD_KINDS.iter().all(|k| c.by_kind.get(*k) == Some(&1)));
        }
        b.system(self.clone())
    }
}
fn kiln_mod(bp: &str) -> StructureModule {
    StructureModule::new(
        vec![bp.into()],
        KILN_BLOCKS.map(str::to_owned).into(),
        vec![],
    )
}
fn cmd(w: &RuntimeWorld, op: u64, text: &str) -> RawCmd {
    let expected_revision = w.revision(STRUCTURE_ID).unwrap();
    let payload = text.into();
    RawCmd {
        target: STRUCTURE_ID.into(),
        player: 1,
        op,
        expected_revision,
        payload,
    }
}
fn place(p: BlockPos, b: &str) -> String {
    format!("place {} {} {} {b}", p.x, p.y, p.z)
}
fn snap(w: &RuntimeWorld) -> &StructureSnapshot {
    w.snapshot_of(STRUCTURE_ID).unwrap().1
}
fn mini(o: BlockPos) -> [(BlockPos, &'static str); 3] {
    [
        (o, KILN_BLOCKS[0]),
        (o.offset([1, 0, 0]), KILN_BLOCKS[1]),
        (o.offset([-1, 0, 0]), KILN_BLOCKS[2]),
    ]
}
fn put_mini(w: &mut RuntimeWorld, op: u64, o: BlockPos) {
    for (i, (p, n)) in mini(o).into_iter().enumerate() {
        w.submit(cmd(w, op + i as u64, &place(p, n))).unwrap();
    }
}
fn sid(k: &str) -> String {
    if k == "block" {
        KILN_BLOCKS[0].into()
    } else {
        format!("base:w_{k}")
    }
}

#[test]
fn manifest_shard_dedup_and_blueprint_helpers() {
    assert!(MANIFEST.id == "structure" && MANIFEST.domains == [STRUCTURE_ID]);
    let (smelter, mut blocks) = smelter_blueprint_parts();
    blocks.extend(KILN_BLOCKS.map(str::to_owned));
    blocks.sort();
    blocks.dedup();
    let entries = STANDARD_KINDS
        .into_iter()
        .map(|k| ShardEntry {
            id: sid(k),
            kind: k.into(),
            tier: None,
            provisional: false,
            fields: Default::default(),
        })
        .collect();
    let shard = Shard {
        group: "wiring".into(),
        entries,
    };
    let m = StructureModule::new(vec![MINI_KILN.into(), smelter], blocks, vec![shard.clone()]);
    let w = ModuleSet::new()
        .add(m)
        .build(WorldConfig::default())
        .unwrap();
    for k in STANDARD_KINDS {
        assert!(w.handle(k, &sid(k)).is_some());
    }
    assert!(w.handle("block", KILN_BLOCKS[1]).is_some());
    let probe = Obs(Default::default(), Some(shard));
    ModuleSet::new()
        .add(probe)
        .build(WorldConfig::default())
        .unwrap();
    assert!(process_sample_blueprint(&Registry::new()).is_none());
}

#[test]
fn command_reply_codec_and_invalid_payloads() {
    let mut sys = kiln_mod(MINI_KILN).create_system().unwrap();
    let mut reply = Vec::new();
    for (p, n) in mini(BlockPos::new(0, 8, 0)) {
        reply = sys.command(0, place(p, n).as_bytes()).unwrap();
    }
    let mut r = Reader::new(&reply);
    assert!(
        r.u32().unwrap() == 1 && r.u32().unwrap() == 1 && r.u32().unwrap() >= 1 && r.is_empty()
    );
    for p in [
        &[0xff, 0xfe][..],
        b"",
        b"place x 0 0 base:kiln_ctrl",
        b"place 0 0",
        b"place 0 0 0",
        b"place 0 0 0 base:kiln_ctrl extra",
        b"remove 0 0 0 extra",
        b"flip 0 0 0",
        b"place 0 0 0 base:none",
    ] {
        assert!(sys.command(0, p).is_err(), "应拒收: {p:?}");
    }
}

#[test]
fn save_restore_rejects_corrupt_truncated_and_preserves_pending_emit() {
    let mut sys = kiln_mod(MINI_KILN).create_system().unwrap();
    for (p, n) in mini(BlockPos::new(2, 6, -3)) {
        sys.command(0, place(p, n).as_bytes()).unwrap();
    }
    let (saved, ver) = (sys.save(), sys.version());
    let mut tail = saved.clone();
    tail.push(0xaa);
    let mut ghost = Writer::new();
    ghost.u8(0).u32(1).pos(BlockPos::new(0, 0, 0)).str("x");
    let ghost = ghost.finish();
    assert!(sys.restore(ver + 1, &saved).is_err());
    assert!(sys.restore(ver - 1, &saved).is_err());
    for b in [&b""[..], &[2], &[0, 1, 0], &tail, &ghost] {
        assert!(sys.restore(ver, b).is_err());
    }
    let mut w = ModuleSet::new()
        .add(kiln_mod(MINI_KILN))
        .build(WorldConfig::default())
        .unwrap();
    put_mini(&mut w, 1, BlockPos::new(0, 10, 0));
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let obs = Obs::default();
    let mut fresh = ModuleSet::new()
        .add(kiln_mod(MINI_KILN))
        .add(obs.clone())
        .build(WorldConfig::default())
        .unwrap();
    fresh.load(&mut store).unwrap();
    fresh.step().unwrap();
    assert_eq!(obs.0.lock().unwrap().last().copied(), Some((1, 1)));
}

#[test]
fn step_size_independence_and_far_coord_isolation() {
    let run = |tick_ms| {
        let cfg = WorldConfig {
            tick_ms,
            threads: 1,
            seed: 42,
        };
        let mut w = ModuleSet::new()
            .add(kiln_mod(MINI_KILN))
            .build(cfg)
            .unwrap();
        put_mini(&mut w, 1, BlockPos::new(0, 5, 0));
        w.advance(1_000).unwrap();
        (w.digest(), *snap(&w))
    };
    let (r25, r50, r100) = (run(25), run(50), run(100));
    assert!(r50.1.formed == 1 && r25 == r50 && r50 == r100);

    let m = kiln_mod(MINI_KILN);
    let mut w = ModuleSet::new()
        .add(kiln_mod(MINI_KILN))
        .build(WorldConfig::default())
        .unwrap();
    put_mini(&mut w, 1, FAR_A);
    put_mini(&mut w, 10, FAR_B);
    w.step().unwrap();
    let s = snap(&w);
    assert_eq!((s.formed, s.tracked, s.blocks), (2, 2, 6));
    let rm = format!("remove {} {} {}", FAR_A.x - 1, FAR_A.y, FAR_A.z);
    w.submit(cmd(&w, 20, &rm)).unwrap();
    w.step().unwrap();
    assert_eq!((snap(&w).formed, snap(&w).tracked), (1, 2));

    let mut sys = m.create_system().unwrap();
    for (p, n) in mini(FAR_A).into_iter().chain(mini(FAR_B)) {
        sys.command(0, place(p, n).as_bytes()).unwrap();
    }
    let bytes = sys.save();
    let rs = m
        .create_system()
        .unwrap()
        .restore(sys.version(), &bytes)
        .unwrap();
    assert_eq!((rs.snapshot().formed, rs.snapshot().tracked), (2, 2));
    assert_eq!(rs.save(), bytes);
}

#[test]
fn site_filtered_apply_remembered_view_ports_and_recall() {
    let (mut reg, bp) = (Registry::new(), kiln_blueprint_json());
    for n in KILN_BLOCKS {
        reg.register(BlockDef::solid(n, 0)).unwrap();
    }
    let [c, b, p] = KILN_BLOCKS.map(|n| reg.lookup(n).unwrap());
    let (mut w, mut site) = (VoxelWorld::new(), StructureSite::new(&reg, &[&bp]).unwrap());
    assert!(site.is_controller(c) && !site.has_hall(c));

    let o = BlockPos::new(4_000_000_000_000, 14, -4_000_000_000_008);
    let port = o.offset([-1, 0, 0]);
    let cells = [(o, c), (port, p)]
        .into_iter()
        .chain(kiln_bricks().into_iter().map(|d| (o.offset(d), b)));
    for (pos, id) in cells {
        if !w.is_loaded(pos.chunk()) {
            w.insert_chunk(pos.chunk(), Chunk::filled(AIR));
        }
        w.set_block(pos, id);
    }
    let ev = w.drain_events();
    assert!(site.apply(&w, &ev) && !site.formed(o));
    let chimney = o.offset([0, 2, 0]);
    w.insert_chunk(chimney.chunk(), Chunk::filled(AIR));
    assert_ne!(port.chunk(), chimney.chunk());
    let ev = w.drain_events();
    assert!(!site.apply_filtered(&w, &[], &ev) && !site.formed(o));
    assert!(site.apply(&w, &ev) && site.formed(o));
    assert_eq!(site.blueprint_id(o), Some("base:kiln"));
    assert!(site.formed_facing(o).is_some() && site.hall_cells(o, &reg).is_none());
    let ports = site.formed_ports(o, &w).unwrap();
    assert_eq!(ports, vec![(port, PortKind::Power, 0)]);

    let shapes: Vec<_> = site.shapes().collect();
    w.remove_chunk(port.chunk());
    let ev = w.drain_events();
    assert!(!site.apply(&w, &ev));
    assert_eq!(site.view(&w).block(port), Some(p));
    assert_eq!(site.formed_ports(o, &w).unwrap(), ports);
    let mut fresh = StructureSite::new(&reg, &[&bp]).unwrap();
    let read = |ps: &[BlockPos]| Ok::<_, ()>(ps.iter().map(|q| site.view(&w).block(*q)).collect());
    assert_eq!(fresh.recall(&shapes, read).unwrap(), vec![(o, c)]);
    assert_eq!(fresh.followed(), vec![(o, Some("base:kiln".into()))]);
    assert!(fresh.report(o).is_none() && fresh.plan(o).is_none());
}
