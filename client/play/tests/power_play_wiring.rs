//! 玩法层电力接线集成测试：
//! 覆盖远坐标 64 位 `Coord` 下水车储能、锅炉与水磨接线、缺料/过载/断开/非法载荷拒收、
//! 步长无关确定性及联机电力信息卡回显契约。
#![cfg(feature = "factory")]

mod power_support;

use mw_factory_host::{CoolingCard, GridCard, LineCard, StorageCard, SwitchCard};
use mw_machine::Tie;
use mw_play::{is_look_only, Industry, PackConfig, VoxelGame};
use mw_player::Hit;
use mw_stream::StreamConfig;
use mw_world::{
    coord, BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, Coord, Registry, World, AIR,
};
use power_support::{blocks, Mem};
use std::sync::Arc;

const FAR_X: Coord = coord(1_000_000_003);
const FAR_Z: Coord = coord(-1_000_000_005);
const WATER: u32 = 1;
const STEAM: u32 = 16;

fn far(dx: Coord, y: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(FAR_X + dx, y, FAR_Z + dz)
}

fn put(reg: &Registry, world: &mut World, pos: BlockPos, name: &str) {
    let cp = pos.chunk();
    if world.chunk(cp).is_none() {
        world.insert_chunk(cp, Chunk::filled(AIR));
    }
    world.set_block(
        pos,
        reg.lookup(name).unwrap_or_else(|| panic!("缺少 {name}")),
    );
}

fn tick(ind: &mut Industry, frames: u32, dt: f32) {
    for _ in 0..frames {
        ind.tick(dt);
    }
}

struct Empty;
impl ChunkSource for Empty {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

fn open_remote() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..Default::default()
    };
    VoxelGame::open_remote(
        &Default::default(),
        Arc::new(Empty),
        glam::Vec3::ZERO,
        cfg,
        PackConfig::default(),
    )
    .unwrap()
}

fn hit_at(pos: BlockPos) -> Hit {
    Hit {
        cell: mw_player::CellVec::new(pos.x, pos.y, pos.z),
        normal: mw_player::CellVec::new(0, 1, 0),
        distance: 2.0,
    }
}

#[test]
fn far_coord_waterwheel_charges_battery_and_disconnect_stops_flow() {
    let reg = blocks();
    let mut ind = Industry::new(&reg).unwrap();
    let mut world = World::new();
    let (wheel, cable, battery) = (far(3, 1, 1), far(4, 1, 1), far(5, 1, 1));
    put(&reg, &mut world, wheel, "base:waterwheel_t1");
    put(&reg, &mut world, cable, "base:cable_t1");
    put(&reg, &mut world, battery, "base:battery");
    for (dx, y, dz) in [
        (3, 2, 1),
        (3, 0, 1),
        (3, 1, 0),
        (3, 1, 2),
        (2, 1, 1),
        (2, 2, 1),
        (2, 0, 1),
        (3, 2, 2),
    ] {
        put(&reg, &mut world, far(dx, y, dz), "base:water");
    }
    let events = world.drain_events();
    ind.apply(&world, &events);
    tick(&mut ind, 100, 0.1);
    assert_eq!(ind.storage_status(battery).unwrap().stored, 120_000);

    // 断开线缆后储能柜不再继续充电。
    world.set_block(cable, AIR);
    let events = world.drain_events();
    ind.apply(&world, &events);
    let before = ind.storage_status(battery).unwrap().stored;
    tick(&mut ind, 50, 0.1);
    assert_eq!(ind.storage_status(battery).unwrap().stored, before);

    // 焚烧炉拒收非废料燃料，接收可燃废料。
    let inc = far(0, 1, 4);
    put(&reg, &mut world, inc, "base:incinerator_t1");
    let events = world.drain_events();
    ind.apply(&world, &events);
    assert_eq!(ind.add_fuel(inc, "coal", 5), 0);
    assert!(ind.add_fuel(inc, "straw", 5) > 0);
}

#[test]
fn far_coord_boiler_is_step_size_deterministic_and_persists_warm_state() {
    let reg = blocks();
    let pos = far(0, 1, 0);
    let setup = |water: u32| {
        let mut ind = Industry::new(&reg).unwrap();
        let mut world = World::new();
        put(&reg, &mut world, pos, "base:boiler_small_t0");
        let events = world.drain_events();
        ind.apply(&world, &events);
        assert_eq!(ind.fluid_key(STEAM), Some("steam"));
        let log = ind.items().id("log").unwrap().0;
        ind.with_machine(pos, |m| {
            m.tanks_in[0].write().unwrap().fill(WATER, water).unwrap();
            m.input.insert(log, 1)
        })
        .unwrap();
        (ind, world)
    };
    let steam = |ind: &Industry| {
        ind.read_machine(pos, |m| m.tanks_out[0].read().unwrap().amount())
            .unwrap()
    };
    let water_left = |ind: &Industry| {
        ind.read_machine(pos, |m| m.tanks_in[0].read().unwrap().amount())
            .unwrap()
    };

    // 缺水时不产汽。
    let (mut dry, _) = setup(100);
    tick(&mut dry, 300, 0.1);
    assert_eq!(steam(&dry), 0);

    // 步长无关确定性：细步长与大步长在相同游戏时间下结果完全一致。
    let (mut fine, _) = setup(1000);
    let (mut coarse, _) = setup(1000);
    tick(&mut fine, 1170, 0.1);
    tick(&mut coarse, 1, 117.0);
    assert_eq!((steam(&fine), steam(&coarse)), (0, 0));
    tick(&mut fine, 20, 0.1);
    tick(&mut coarse, 1, 2.0);
    assert_eq!((steam(&fine), steam(&coarse)), (360, 360));
    assert_eq!(water_left(&fine), water_left(&coarse));

    // 读档后仍保持热态，不再重新升温。
    let mut store = Mem::default();
    assert!(fine.save_state(&mut store).is_empty());
    let mut back = Industry::new(&reg).unwrap();
    assert!(back.load_state(&mut store).is_empty());
    let mut fresh = World::new();
    put(&reg, &mut fresh, pos, "base:boiler_small_t0");
    let events = fresh.drain_events();
    back.apply(&fresh, &events);
    let log = back.items().id("log").unwrap().0;
    back.with_machine(pos, |m| m.input.insert(log, 1)).unwrap();
    tick(&mut back, 190, 0.1);
    assert_eq!(steam(&back), 720);
}

#[test]
fn far_coord_water_mill_requires_adjacent_wheel() {
    let reg = blocks();
    let run = |with_wheel: bool| {
        let mut ind = Industry::new(&reg).unwrap();
        let mut world = World::new();
        let (wheel, mill) = (far(5, 1, 1), far(6, 1, 1));
        if with_wheel {
            put(&reg, &mut world, wheel, "base:waterwheel_t0");
            for (dx, y, dz) in [(5, 2, 1), (5, 0, 1), (5, 1, 0), (5, 1, 2), (4, 2, 1)] {
                put(&reg, &mut world, far(dx, y, dz), "base:water");
            }
        }
        put(&reg, &mut world, mill, "base:water_mill");
        let events = world.drain_events();
        ind.apply(&world, &events);
        tick(&mut ind, 1, 0.1);
        let ore = ind.items().id("iron_ore").unwrap().0;
        let dust = ind.items().id("iron_dust").unwrap().0;
        ind.with_machine(mill, |m| m.input.insert(ore, 8)).unwrap();
        tick(&mut ind, 100, 0.1);
        ind.read_machine(mill, |m| m.output.count(dust)).unwrap()
    };
    assert_eq!(run(true), 12);
    assert_eq!(run(false), 0);
}

#[test]
fn remote_power_cards_reflect_overload_disconnect_and_reject_bad_payloads() {
    let mut game = open_remote();
    let pos = far(2, 3, 3);
    let mut chunk = Chunk::default();
    let battery = game.registry().lookup("base:battery").unwrap();
    chunk.set(pos.local(), battery);
    game.apply_remote_chunk(pos.chunk(), chunk);

    let storage = StorageCard {
        stored: 12_000,
        capacity: 50_000,
        charge_rate: 6,
        discharge_rate: 0,
    };
    let sw = |open, breaker, tie| SwitchCard { open, breaker, tie };
    let cool = |load, capacity| CoolingCard {
        station: false,
        load,
        capacity,
    };
    let (sw_open, sw_closed) = (
        sw(true, true, Tie::Wait { seconds: 80 }),
        sw(false, false, Tie::Free),
    );
    let (cool_ok, cool_over) = (cool(4, 4), cool(10, 4));
    let line = LineCard {
        length: 12,
        capacity: 180,
        rated: 270,
    };
    let grid_broken = GridCard {
        code: 5,
        ring: false,
        progress: 400,
        length: 64,
        towers: 3,
        at: [pos.x, pos.y, pos.z],
    };

    assert!(is_look_only(&storage.encode()) && is_look_only(&sw_open.encode()));
    assert!(!is_look_only(&cool_over.encode()) && !is_look_only(&line.encode()));
    assert!(!is_look_only(&grid_broken.encode()));
    assert_eq!(StorageCard::decode(&storage.encode()), Ok(storage));
    assert_eq!(SwitchCard::decode(&sw_open.encode()), Ok(sw_open));
    assert_eq!(CoolingCard::decode(&cool_over.encode()), Ok(cool_over));
    assert_eq!(LineCard::decode(&line.encode()), Ok(line));
    assert_eq!(GridCard::decode(&grid_broken.encode()), Ok(grid_broken));

    let look_len =
        |g: &mut VoxelGame, exp: bool| g.look_info(Some(hit_at(pos)), exp).unwrap().lines.len();
    let base_len = look_len(&mut game, false);
    game.install_looked_machine(pos, Some(&storage.encode()));
    let (brief_s, full_s) = (look_len(&mut game, false), look_len(&mut game, true));
    assert!(brief_s > base_len && full_s > brief_s);

    game.install_looked_machine(pos, Some(&cool_ok.encode()));
    let ok_len = look_len(&mut game, false);
    game.install_looked_machine(pos, Some(&cool_over.encode()));
    assert_eq!(look_len(&mut game, false), ok_len + 1);

    game.install_looked_machine(pos, Some(&sw_closed.encode()));
    let closed_len = look_len(&mut game, false);
    game.install_looked_machine(pos, Some(&sw_open.encode()));
    assert_eq!(look_len(&mut game, false), closed_len + 1);

    for payload in [line.encode(), grid_broken.encode()] {
        game.install_looked_machine(pos, Some(&payload));
        assert!(look_len(&mut game, false) > base_len);
    }

    // 非法载荷拒收并清掉旧卡片内容。
    let (mut bad_cool, mut bad_sw) = (cool_ok.encode(), sw_open.encode());
    bad_cool[1] = 2;
    bad_sw[3] = 4;
    for bad in [
        b"E".as_slice(),
        b"Q\0".as_slice(),
        bad_cool.as_slice(),
        b"W\x02\x00\x00\x00\x00".as_slice(),
        bad_sw.as_slice(),
        b"L\0\0".as_slice(),
        b"G\0\0".as_slice(),
    ] {
        assert!(StorageCard::decode(bad).is_err() && CoolingCard::decode(bad).is_err());
        assert!(SwitchCard::decode(bad).is_err() && LineCard::decode(bad).is_err());
        assert!(GridCard::decode(bad).is_err());
        game.install_looked_machine(pos, Some(&storage.encode()));
        game.install_looked_machine(pos, Some(bad));
        assert_eq!(look_len(&mut game, false), base_len);
    }
    game.install_looked_machine(pos, None);
    assert_eq!(look_len(&mut game, false), base_len);
}
