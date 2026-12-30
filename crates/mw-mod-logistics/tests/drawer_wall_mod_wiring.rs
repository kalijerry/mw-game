//! 模组层大宗存储墙与抽屉枢纽联动、守恒、溢出隔离、编解码拒收与远坐标确定性测试。

use mw_logistics::storage_wall::*;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_machine::{register_machine_blocks, Factory, Plant};
use mw_mod_logistics::site::{ChestAccess, Conduits, Containers, Pipes};
use mw_mod_logistics::{LogisticsModule, LogisticsSnapshot, LogisticsSystem, LOGISTICS_ID};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_runtime::*;
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, Coord, Registry, World, AIR};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

const NUGGET: u32 = 101;
const INGOT: u32 = 102;
const BLOCK: u32 = 103;
const OTHER: u32 = 199;

fn st(item: u32, count: u32) -> Stack {
    Stack { item, count }
}
fn give_at(c: &mut Containers, w: &World, p: BlockPos, item: u32, n: u32) -> u32 {
    c.chest_at(w, p).unwrap().write().unwrap().give(st(item, n))
}
fn count_at(c: &mut Containers, w: &World, p: BlockPos, item: u32) -> u32 {
    c.chest_at(w, p).unwrap().read().unwrap().count_of(item)
}
fn blk(reg: &mut Registry, name: &str) -> mw_world::BlockId {
    if let Some(id) = reg.lookup(name) {
        return id;
    }
    reg.register(BlockDef::solid(name, 1)).unwrap()
}

fn setup_world(origin: BlockPos, with_relay: bool) -> (Registry, World) {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    let mut world = World::new();
    for (dx, dz) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
        world.insert_chunk(
            origin.offset([dx * 16, 0, dz * 16]).chunk(),
            Chunk::filled(AIR),
        );
    }
    let [chest, pipe, hub, drawer, conv] = [
        "base:chest",
        "base:pipe_t0",
        "base:drawer_hub",
        "base:drawer_1",
        "base:drawer_convert",
    ]
    .map(|n| blk(&mut reg, n));
    for (x, id) in [chest, pipe, pipe, pipe, hub, drawer, drawer, conv]
        .into_iter()
        .enumerate()
    {
        world.set_block(BlockPos::new(origin.x + x as Coord, origin.y, origin.z), id);
    }
    if with_relay {
        let relay = blk(&mut reg, "base:drawer_hub_relay");
        world.set_block(origin.offset([4, 1, 0]), relay);
    }
    (reg, world)
}

fn submit(w: &mut mw_runtime::World, op: u64, body: &str) {
    let cmd = RawCmd {
        target: LOGISTICS_ID.into(),
        player: 1,
        op,
        expected_revision: w.revision(LOGISTICS_ID).unwrap(),
        payload: body.as_bytes().to_vec(),
    };
    w.submit(cmd).unwrap();
}

fn make_wall(o: [Coord; 3], cap: u64) -> StorageWall {
    let ladder = CompressLadder::triad(NUGGET, INGOT, BLOCK).unwrap();
    let unit = WallUnit::Compress(CompressBarrel::new(ladder, cap).with_void_overflow(true));
    let mut wall = StorageWall::new(o).with_range(6);
    let cells = BTreeMap::from([([o[0] + 1, o[1], o[2]], unit)]);
    assert_eq!(wall.index_adjacent(&cells), 1);
    wall
}

#[test]
fn drawer_hub_pipe_wiring_conserves_items_and_isolates_wall_overflow() {
    let origin = BlockPos::new(0, 4, 0);
    let (reg, mut world) = setup_world(origin, true);
    let mut factory = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ));
    let conduits = Conduits::new(&reg);
    let (mut c, mut pipes) = (Containers::new(&reg, 64), Pipes::new(&mut factory, 4));
    let (src_p, hub_p) = (origin, origin.offset([4, 0, 0]));
    let [match_p, empty_p, other_p] = [5, 6, 7].map(|x| origin.offset([x, 0, 0]));
    assert!(c.is_collective(&world, hub_p));
    let (hub_id, _) = c.chest_endpoint(&world, hub_p).unwrap();
    assert_eq!(c.chest_identity(hub_p), Some(hub_id));

    give_at(&mut c, &world, src_p, INGOT, 30);
    give_at(&mut c, &world, match_p, INGOT, 2040);
    c.chest_at(&world, empty_p);
    give_at(&mut c, &world, other_p, OTHER, 5);

    let events = world.drain_events();
    c.on_events(&world, &events);
    pipes.note(&world, &conduits, &events);
    pipes.rebuild(&world, &conduits, &factory, &mut c);
    for step in 1..=80u64 {
        factory.tick_to(step * 50).unwrap();
    }

    let m = count_at(&mut c, &world, match_p, INGOT);
    let (e, o) = (
        count_at(&mut c, &world, empty_p, INGOT),
        count_at(&mut c, &world, other_p, OTHER),
    );
    assert_eq!(
        (m, e, o),
        (2048, 0, 5),
        "仅匹配抽屉柜收货，空柜与异种柜隔离"
    );
    assert!(
        m - 2040 + count_at(&mut c, &world, src_p, INGOT) < 30,
        "余量滞留在管内背压"
    );
    let m_store = c.chest_at(&world, match_p).unwrap();
    let freed = m_store.write().unwrap().take(40, &|_| true).unwrap().count;
    for step in 81..=200u64 {
        factory.tick_to(step * 50).unwrap();
    }
    let m_after = count_at(&mut c, &world, match_p, INGOT);
    assert_eq!(
        (
            m_after + freed - 2040,
            count_at(&mut c, &world, src_p, INGOT)
        ),
        (30, 0)
    );

    // 存储墙压缩桶与溢出销毁隔离：先填满空闲容量再销毁溢出，已有库存与异种物品不受影响。
    let mut wall = make_wall([origin.x, origin.y, origin.z], 180);
    let rep = wall.deposit_inventory(&[st(BLOCK, 2), st(INGOT, 4), st(OTHER, 7)]);
    assert_eq!(rep.stored, vec![st(BLOCK, 2), st(INGOT, 2)]);
    assert_eq!(rep.voided, vec![st(INGOT, 2)]);
    assert_eq!(rep.remaining, vec![st(OTHER, 7)]);
    assert_eq!(
        (wall.extract_item(BLOCK, 1), wall.total_available(INGOT)),
        (1, 11)
    );
    assert_eq!(wall.total_available(NUGGET), 99);

    let (shared, chest_id) = (
        Arc::new(RwLock::new(wall)),
        reg.lookup("base:chest").unwrap(),
    );
    c.set_device(chest_id, Box::new(move |_| shared.clone()));
    let dev = c.device_endpoint(&world, src_p).unwrap();
    assert_eq!(dev.read().unwrap().held(NUGGET), Some(99));
}

#[test]
fn codecs_roundtrip_and_reject_corrupt_truncated_or_illegal_payloads() {
    let origin = BlockPos::new(2, 4, 2);
    let (reg, world) = setup_world(origin, false);
    let mut c = Containers::new(&reg, 64);
    let (drawer_p, conv_p) = (origin.offset([5, 0, 0]), origin.offset([7, 0, 0]));
    give_at(&mut c, &world, drawer_p, INGOT, 120);
    give_at(&mut c, &world, conv_p, NUGGET, 500);

    let mut store = MemoryStore::default();
    assert!(c.save_state(&mut store).is_empty());
    let valid = store.read_state("chests").unwrap().unwrap();

    // 读档后重建容器并验证联柜器仍能直接索引恢复的抽屉柜。
    let mut restored = Containers::new(&reg, 64);
    assert!(restored.load_state(&mut store).is_empty());
    let (_, hub) = restored
        .chest_endpoint(&world, origin.offset([4, 0, 0]))
        .unwrap();
    assert_eq!(hub.write().unwrap().give(st(INGOT, 5)), 5);
    assert_eq!(count_at(&mut restored, &world, drawer_p, INGOT), 125);

    // 损坏、截断、非法版本与多余字节都应拒收且不破坏已加载状态。
    let (mut bad_ver, mut trailing) = (valid.clone(), valid.clone());
    bad_ver[0] = 99;
    trailing.push(0xAA);
    for bad in [
        &[][..],
        &bad_ver,
        &valid[..8],
        &valid[..valid.len() - 1],
        &trailing,
    ] {
        let mut s = MemoryStore::default();
        s.write_state("chests", bad).unwrap();
        assert!(!restored.load_state(&mut s).is_empty());
        assert_eq!(count_at(&mut restored, &world, drawer_p, INGOT), 125);
    }

    let mut sys = LogisticsSystem::empty();
    let cmds = "chest_add 0 0 0 4 64\nchest_add 3 0 0 4 64\nchest_put 0 0 0 1 12\nlink_item 0 0 0 3 0 0 2 1";
    for line in cmds.lines() {
        sys.command(0, line.as_bytes()).unwrap();
    }
    let blob = sys.save();
    assert_eq!(sys.restore(1, &blob).unwrap().save(), blob);
    let extra = [blob.as_slice(), &[0]].concat();
    assert!(sys.restore(0, &blob).is_err() && sys.restore(2, &blob).is_err());
    assert!(sys.restore(1, &[]).is_err() && sys.restore(1, &blob[..blob.len() / 2]).is_err());
    assert!(sys.restore(1, &extra).is_err());

    let lad = CompressLadder::triad(NUGGET, INGOT, BLOCK).unwrap();
    let lb = encode_compress_ladder(&lad).unwrap();
    assert_eq!(
        (lb[0], decode_compress_ladder(&lb).unwrap()),
        (WALL_CODEC_VERSION, lad)
    );
    assert_eq!(
        decode_compress_ladder(&lb[..3]),
        Err(WallCodecError::Truncated)
    );

    let snap = WallSnapshot::from_wall(&make_wall([10, 4, -10], 810));
    let wb = encode_wall_snapshot(&snap).unwrap();
    assert_eq!(decode_wall_snapshot(&wb).unwrap(), snap);
    let (mut w_bad, mut w_extra) = (wb.clone(), wb.clone());
    w_bad[0] = WALL_CODEC_VERSION + 1;
    w_extra.push(1);
    assert!(decode_wall_snapshot(&w_bad).is_err() && decode_wall_snapshot(&w_extra).is_err());
    assert!(decode_wall_snapshot(&wb[..wb.len() - 2]).is_err());
}

#[test]
fn far_coord_drawer_wall_and_system_are_deterministic() {
    let edge = Coord::try_from(mw_world::HORIZONTAL_LIMIT).unwrap() / 16 * 16 - 64;
    let origins = [
        BlockPos::new(0, 4, 0),
        BlockPos::new(edge, 4, -edge),
        BlockPos::new(-edge, 4, edge),
    ];

    let run_hub = |origin: BlockPos| {
        let (reg, world) = setup_world(origin, true);
        let mut c = Containers::new(&reg, 64);
        let in_reach = origin.offset([5, 0, 0]);
        give_at(&mut c, &world, in_reach, INGOT, 10);
        let (_, hub) = c.chest_endpoint(&world, origin.offset([4, 0, 0])).unwrap();
        let accepted = hub.write().unwrap().give(st(INGOT, 25));
        let mut store = MemoryStore::default();
        assert!(c.save_state(&mut store).is_empty());
        let mut back = Containers::new(&reg, 64);
        assert!(back.load_state(&mut store).is_empty());
        let snap = WallSnapshot::from_wall(&make_wall([origin.x, origin.y, origin.z], 810));
        let wb = encode_wall_snapshot(&snap).unwrap();
        assert_eq!(decode_wall_snapshot(&wb).unwrap(), snap);
        (accepted, count_at(&mut back, &world, in_reach, INGOT))
    };
    let expected = run_hub(origins[0]);
    assert_eq!(expected, (25, 35));
    for o in origins {
        assert_eq!(run_hub(o), expected, "far hub {o:?}");
    }

    let run_sys = |origin: BlockPos, threads: usize, step_mode: bool| {
        let cfg = WorldConfig {
            seed: 29,
            tick_ms: 50,
            threads,
        };
        let mut w = ModuleSet::new().add(LogisticsModule).build(cfg).unwrap();
        let (x, y, z, dx) = (origin.x, origin.y, origin.z, origin.x + 6);
        submit(&mut w, 1, &format!("chest_add {x} {y} {z} 4 64"));
        submit(&mut w, 2, &format!("chest_add {dx} {y} {z} 4 64"));
        submit(&mut w, 3, &format!("chest_put {x} {y} {z} {INGOT} 20"));
        submit(
            &mut w,
            4,
            &format!("link_item {x} {y} {z} {dx} {y} {z} 3 1"),
        );
        if step_mode {
            for _ in 0..40 {
                w.step().unwrap();
            }
        } else {
            w.advance(2_000).unwrap();
        }
        let s: &LogisticsSnapshot = w.snapshot().unwrap().1;
        (s.items_stored, s.items_in_transit, s.chests[1].total)
    };
    let base = run_sys(origins[0], 1, false);
    assert_eq!(base.0 + base.1, 20);
    for o in origins {
        assert_eq!(run_sys(o, 1, false), base, "advance {o:?}");
        assert_eq!(run_sys(o, 4, true), base, "segmented {o:?}");
    }
}
