//! 冷却、分区断路器、线路开关与拆除回退的接线集成测试。
//! 覆盖：冷却架快照与步长确定性、通电冷却机断电暂停与流体守恒、断路器连续缺电计数/复位/存档、
//! 开关与断路器联动后的拆除物料守恒，以及 64 位远坐标 `Coord` 边界。

mod common;
use common::*;
use mw_logistics::client::Shared;
use mw_logistics::store::Tank;
use mw_machine::*;
use mw_power::restart::TRIP_SECONDS;
use mw_power::*;
use mw_save::Persist;
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Coord, Registry, World, AIR};
use std::sync::{Arc, RwLock};

const COOLANT: FluidId = 11;
const WARM: FluidId = 12;
const PRESS_DRAW: u64 = 60;
const FAR_X: Coord = 1_000_000_000_000;
const FAR_Y: Coord = 5;
const FAR_Z: Coord = -1_000_000_000_000;

struct SharedCooler(Arc<RwLock<Cooler>>);

impl PowerClient for SharedCooler {
    fn requests(&self, now: u64) -> Vec<LoadReq> {
        self.0.read().unwrap().requests(now)
    }

    fn next_event_ms(&self, now: u64) -> Option<u64> {
        self.0.read().unwrap().next_event_ms(now)
    }

    fn step(&mut self, now: u64, granted: &[Power]) {
        self.0.write().unwrap().step(now, granted);
    }
}

fn wire_two_zones(
    origin: BlockPos,
    output: Power,
) -> (Factory, World, BlockPos, BlockPos, BlockPos, BlockPos) {
    let mut reg = Registry::new();
    let mut blk = |name, n| reg.register(BlockDef::solid(name, n)).unwrap();
    let (burner, wire, switch, breaker, press) = (
        blk("base:gen_t2", 1),
        blk("base:cable_t2", 2),
        blk("base:line_switch", 3),
        blk("base:zone_breaker", 4),
        blk("base:press_t2", 5),
    );
    let mut world = World::new();
    let at = |dx: Coord, dz: Coord| BlockPos::new(origin.x + dx, origin.y, origin.z + dz);
    let chunks: std::collections::BTreeSet<_> = (-1..=6)
        .flat_map(|dx| (-1..=6).map(move |dz| at(dx, dz).chunk()))
        .collect();
    for c in chunks {
        world.insert_chunk(c, Chunk::filled(AIR));
    }
    world.drain_events();
    let mut f = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(GreedyAllocator),
    ));
    let fuel = Some(FuelSpec {
        tank: 1_000_000_000,
        values: vec![(9, 100_000_000)],
    });
    f.power.register_generator(
        burner,
        GeneratorKind {
            tier: 2,
            width: 4,
            max_output: output,
            priority: 1,
            fuel,
            free: None,
        },
    );
    f.machines.register(
        press,
        MachineKind {
            tier: 2,
            slots: 1,
            width: 1,
            input_cap: 100,
            output_cap: 100,
            tanks_in: vec![500],
            tanks_out: vec![],
        },
    );
    let kind = CableKind {
        rated_tier: 2,
        capacity: 1_000,
    };
    for id in [wire, switch, breaker] {
        f.cables.register(id, kind);
    }
    f.cables.register_switch(switch);
    f.cables.register_breaker(breaker);
    let (gen, hub, sw, brk_a, press_a) = (at(0, 0), at(1, 0), at(2, 0), at(3, 0), at(4, 0));
    let (brk_b, press_b) = (at(1, 1), at(1, 2));
    for (p, id) in [
        (gen, burner),
        (hub, wire),
        (sw, switch),
        (brk_a, breaker),
        (press_a, press),
        (brk_b, breaker),
        (press_b, press),
    ] {
        world.set_block(p, id);
    }
    let events = world.drain_events();
    f.on_events(&world, &events);
    assert_eq!(f.power.insert_fuel(f.plant.grid_mut(), gen, 9, 1), 1);
    for p in [press_a, press_b] {
        let id = f.machines.machine_at(p).unwrap();
        let recipe = Recipe {
            id: 1,
            min_tier: 0,
            inputs: vec![(ORE, 2)],
            outputs: vec![(PLATE, 1)],
            fluids: FluidIo {
                inputs: vec![(COOLANT, 30)],
                ..Default::default()
            },
            modes: vec![Mode {
                duration_ms: 10_000,
                power: PRESS_DRAW,
            }],
        };
        let mut m = f.plant.machine_mut(id);
        m.input.insert(ORE, 5);
        m.tanks_in[0].write().unwrap().fill(COOLANT, 100).unwrap();
        m.set_order(recipe, 1, 0).unwrap();
    }
    (f, world, sw, brk_a, brk_b, press_a)
}

fn step_seconds(f: &mut Factory, from_s: u64, to_s: u64) {
    for s in from_s..=to_s {
        f.tick_to(s * 1_000).unwrap();
    }
}

fn cooler_with_tanks(coolant: u32, out_cap: u32) -> (Cooler, Shared<Tank>, Shared<Tank>) {
    let inn = Arc::new(RwLock::new(Tank::new(10_000)));
    inn.write().unwrap().fill(COOLANT, coolant).unwrap();
    let out = Arc::new(RwLock::new(Tank::new(out_cap)));
    let spec = CoolerSpec {
        port: Port {
            tier: 3,
            width: 1,
            ..port(0, 60)
        },
        slots: 2,
        cool_ms: 5_000,
        power: 20,
        coolant: COOLANT,
        warm: WARM,
        ml_per_piece: 30,
    };
    (Cooler::new(spec, inn.clone(), out.clone()), inn, out)
}

#[test]
fn cooling_rack_capture_restore_and_step_determinism() {
    let mut coarse = CoolingRack::new(2, 10_000);
    let mut fine = CoolingRack::new(2, 10_000);
    assert_eq!(coarse.put(0, 2), 2);
    assert_eq!(fine.put(0, 2), 2);
    for t in (100..=4_000).step_by(100) {
        fine.step(t);
    }
    coarse.step(4_000);
    let snap = fine.capture();
    let mut restored = CoolingRack::new(2, 10_000);
    restored.restore(snap);
    assert_eq!(restored.cooling(), coarse.cooling());
    assert_eq!(restored.cooled(), coarse.cooled());
    assert_eq!(restored.take(9_999), 0);
    assert_eq!(coarse.take(9_999), 0);
    assert_eq!(restored.take(10_000), 2);
    assert_eq!(coarse.take(10_000), 2);
}

#[test]
fn cooler_power_pause_resumes_with_fluid_conservation() {
    let run_profile = |slice: u64| {
        let (mut c, inn, out) = cooler_with_tanks(300, 300);
        c.put(3);
        let c = Arc::new(RwLock::new(c));
        let mut p = plant(1_000);
        p.add_client(Box::new(SharedCooler(c.clone())));
        let mut t = 0;
        while t < 2_000 {
            t = (t + slice).min(2_000);
            p.advance_to(t).unwrap();
        }
        // 中途断电 3 秒，进度保留、冷却液守恒。
        p.grid_mut().set_free_output(0, 0);
        while t < 5_000 {
            t = (t + slice).min(5_000);
            p.advance_to(t).unwrap();
        }
        let in_flight = c.read().unwrap().cooling() as u32 * 30;
        assert_eq!(
            inn.read().unwrap().amount() + out.read().unwrap().amount() + in_flight,
            300
        );
        p.grid_mut().set_free_output(0, 1_000);
        while t < 13_000 {
            t = (t + slice).min(13_000);
            p.advance_to(t).unwrap();
        }
        let done = c.write().unwrap().take();
        let cool = inn.read().unwrap().amount();
        let warm = out.read().unwrap().amount();
        let left = c.read().unwrap().cooling();
        (done, cool, warm, left)
    };
    let coarse = run_profile(1_000);
    let fine = run_profile(100);
    assert_eq!(coarse, (3, 210, 90, 0));
    assert_eq!(coarse, fine);
}

#[test]
fn breaker_counts_consecutive_short_seconds_and_survives_save() {
    let origin = BlockPos::new(2, 5, 2);
    let trip = u64::from(TRIP_SECONDS);
    let (mut f, _, sw, brk_a, brk_b, _) = wire_two_zones(origin, 100);
    // 第 0 秒尚未建立缺电状态；走到 trip 秒时刚累计 TRIP_SECONDS - 1 次缺电，仍未跳闸。
    step_seconds(&mut f, 1, trip);
    assert!(!f.cables.switch_open(brk_a) && !f.cables.switch_open(brk_b));
    // 存盘并恢复到已进入缺电状态的新工厂后，再检查 1 秒即触发跳闸，说明缺电计数被持久化。
    let bytes = LineStatesSave::new(&mut f).save_state();
    let (mut g, _, sw_g, brk_a_g, brk_b_g, _) = wire_two_zones(origin, 100);
    g.tick_to(1_000).unwrap();
    LineStatesSave::new(&mut g).load_state(&bytes).unwrap();
    g.tick_to(2_000).unwrap();
    assert!(g.cables.switch_open(brk_a_g) && g.cables.switch_open(brk_b_g));
    // 断开开关隔离一区并合上 B 区断路器后，单区功率充足（60 <= 100），不会再跳。
    step_seconds(&mut f, trip + 1, trip + 1);
    assert!(f.cables.switch_open(brk_a) && f.cables.switch_open(brk_b));
    assert_eq!(f.toggle_switch(sw), Some(true));
    assert_eq!(f.toggle_switch(brk_b), Some(false));
    step_seconds(&mut f, trip + 2, trip + 12);
    assert!(!f.cables.switch_open(brk_b));
    assert!(f.cables.switch_open(sw) && f.cables.switch_open(brk_a));
    assert_eq!(g.toggle_switch(sw_g), Some(true));
    assert!(g.cables.switch_open(sw_g));
}

#[test]
fn dismantle_after_trip_and_switch_toggle_conserves_items_and_fluids() {
    let origin = BlockPos::new(2, 5, 2);
    let (mut f, mut world, sw, brk_a, brk_b, press_a) = wire_two_zones(origin, 100);
    step_seconds(&mut f, 1, u64::from(TRIP_SECONDS) + 1);
    assert!(f.cables.switch_open(brk_a) && f.cables.switch_open(brk_b));
    // 拆除在制机器，校验剩余库存 + 在制投料全部退回（共 5 矿），流体储罐 70 + 在制 30 = 100 ml。
    world.set_block(press_a, AIR);
    let events = world.drain_events();
    let drops = f.on_events(&world, &events);
    let drop = drops.iter().find(|d| d.pos == press_a).unwrap();
    assert_eq!(drop.items, vec![(ORE, 5)]);
    assert_eq!(drop.fluids, vec![(COOLANT, 70), (COOLANT, 30)]);
    // 断开并拆除开关再放回：开关应恢复为闭合态。
    assert_eq!(f.toggle_switch(sw), Some(true));
    let sw_block = mw_world::BlockAccess::block(&world, sw).unwrap();
    world.set_block(sw, AIR);
    let ev = world.drain_events();
    f.on_events(&world, &ev);
    world.set_block(sw, sw_block);
    let ev = world.drain_events();
    f.on_events(&world, &ev);
    assert!(!f.cables.switch_open(sw));
}

#[test]
fn far_coord_64bit_breaker_switch_dismantle_wiring() {
    let origin = BlockPos::new(FAR_X, FAR_Y, FAR_Z);
    assert_ne!(origin.chunk(), ChunkPos::new(0, 0, 0));
    let (mut f, mut world, sw, brk_a, brk_b, press_a) = wire_two_zones(origin, 100);
    step_seconds(&mut f, 1, u64::from(TRIP_SECONDS) + 1);
    assert!(f.cables.switch_open(brk_a) && f.cables.switch_open(brk_b));
    assert_eq!(f.toggle_switch(sw), Some(true));
    assert_eq!(f.toggle_switch(sw), Some(false));
    assert_eq!(f.toggle_switch(brk_a), Some(false));
    world.set_block(press_a, AIR);
    let events = world.drain_events();
    let drops = f.on_events(&world, &events);
    let drop = drops.iter().find(|d| d.pos == press_a).unwrap();
    assert_eq!(drop.items, vec![(ORE, 5)]);
    assert_eq!(drop.fluids, vec![(COOLANT, 70), (COOLANT, 30)]);
}
