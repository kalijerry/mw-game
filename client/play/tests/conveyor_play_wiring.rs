//! 玩法层传送带、漏斗、缓冲箱与传输节点接线集成测试：
//! 覆盖远坐标 64 位 `Coord` 下的传送带产线、缓冲箱排料、传输节点筛限路由、
//! 漏斗信号与槽位校验、满格/缺料/断开/非法配置拒收及步长无关确定性。
#![cfg(feature = "factory")]

mod power_support;

use mw_items::ItemId;
use mw_logistics::{store::ItemStore, Stack};
use mw_play::{ChestStack, Chests, Conduits, Containers, Industry};
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, Coord, Registry, World, AIR};
use power_support::{blocks, Mem};
use std::sync::Arc;

const FAR_X: Coord = coord(1_000_000_003);
const FAR_Z: Coord = coord(-1_000_000_005);

fn far(dx: Coord, y: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(FAR_X + dx, y, FAR_Z + dz)
}

struct Rig {
    reg: Registry,
    world: World,
    ind: Industry,
    cond: Conduits,
    cont: Containers,
}

impl Rig {
    fn new(reg: Registry) -> Self {
        let ind = Industry::new(&reg).unwrap();
        let (cond, cont) = (Conduits::new(&reg), Containers::new(&reg, 64));
        Self {
            reg,
            world: World::new(),
            ind,
            cond,
            cont,
        }
    }

    fn put(&mut self, pos: BlockPos, name: &str) {
        if self.world.chunk(pos.chunk()).is_none() {
            self.world.insert_chunk(pos.chunk(), Chunk::filled(AIR));
        }
        let id = self.reg.lookup(name).unwrap_or_else(|| panic!("缺 {name}"));
        self.world.set_block(pos, id);
    }
    fn clear(&mut self, pos: BlockPos) {
        self.world.set_block(pos, AIR);
    }
    fn settle(&mut self) -> Vec<(u32, u32)> {
        let ev = self.world.drain_events();
        self.cond.on_events(&self.world, &ev);
        let mut drops = self.cont.on_events(&self.world, &ev);
        drops.extend(
            self.ind
                .apply_with_pipes(&self.world, &mut self.cond, &mut self.cont, &ev),
        );
        drops.into_iter().flat_map(|d| d.items).collect()
    }
    fn item(&self, key: &str) -> u32 {
        self.ind.items().id(key).unwrap().0
    }
    fn give(&mut self, pos: BlockPos, item: u32, count: u32) -> u32 {
        let c = self.cont.chest_at(&self.world, pos).unwrap();
        let n = c.write().unwrap().give(Stack { item, count });
        n
    }
    fn count(&mut self, pos: BlockPos, item: u32) -> u32 {
        let c = self.cont.chest_at(&self.world, pos).unwrap();
        let n = c.read().unwrap().count_of(item);
        n
    }
    fn tick(&mut self, steps: u32, dt: f32) {
        (0..steps).for_each(|_| self.ind.tick(dt));
    }
}

fn build_belt_line(wheel: bool) -> Rig {
    let mut rig = Rig::new(blocks());
    let line = [
        "base:chest",
        "base:robot_arm:west",
        "base:conveyor:west",
        "base:conveyor:west",
        "base:robot_arm:west",
        "base:crusher",
    ];
    for (dx, name) in line.into_iter().enumerate() {
        rig.put(far(dx as Coord, 1, 1), name);
    }
    if wheel {
        rig.put(far(2, 1, 2), "base:waterwheel_t1");
        for (dx, y, dz) in [(2, 2, 2), (2, 0, 2), (1, 1, 2), (3, 1, 2), (2, 1, 3)] {
            rig.put(far(dx, y, dz), "base:water");
        }
    }
    assert!(rig.settle().is_empty());
    rig
}

fn belt_counts(rig: &mut Rig, ore: u32) -> (u32, u32, u32) {
    let held = rig.count(far(0, 1, 1), ore);
    let riding = rig.ind.pipe_cargo().len() as u32;
    let fed = rig.ind.read_machine(far(5, 1, 1), |m| m.input.count(ore));
    (held, riding, fed.unwrap_or(0))
}

#[test]
fn far_coord_conveyor_line_moves_ore_conserves_cargo_and_survives_save() {
    // 缺料时不产生在途货物；无旋转动力时货物不动。
    let mut empty = build_belt_line(true);
    let ore = empty.item("copper_ore");
    empty.tick(40, 0.1);
    assert_eq!(belt_counts(&mut empty, ore), (0, 0, 0));
    let mut idle = build_belt_line(false);
    assert_eq!(idle.give(far(0, 1, 1), ore, 4), 4);
    idle.tick(100, 0.1);
    assert_eq!(belt_counts(&mut idle, ore), (4, 0, 0));
    // 步长无关确定性：0.1 * 40 与 1.0 * 4 一致，且货只归属一处。
    let (mut fine, mut coarse) = (build_belt_line(true), build_belt_line(true));
    assert_eq!(fine.give(far(0, 1, 1), ore, 8), 8);
    assert_eq!(coarse.give(far(0, 1, 1), ore, 8), 8);
    fine.tick(40, 0.1);
    coarse.tick(4, 1.0);
    assert_eq!(belt_counts(&mut fine, ore), belt_counts(&mut coarse, ore));
    assert_eq!(fine.ind.pipe_cargo(), coarse.ind.pipe_cargo());
    // 存读档保留在途货物，拆线后掉落数与在途数一致。
    let before = fine.ind.pipe_cargo();
    assert!(!before.is_empty());
    let mut store = Mem::default();
    fine.ind.save_transit(&mut store).unwrap();
    let mut reloaded = Industry::new(&fine.reg).unwrap();
    reloaded.load_transit(&mut store).unwrap();
    assert_eq!(reloaded.pipe_cargo().len(), before.len());
    let (held, riding, fed) = belt_counts(&mut fine, ore);
    assert_eq!(held + riding + fed, 8);
    (1..=4).for_each(|dx| fine.clear(far(dx, 1, 1)));
    assert_eq!(fine.settle().len() as u32, riding);
    coarse.tick(260, 0.1);
    assert_eq!(belt_counts(&mut coarse, ore), (0, 0, 8));
}

#[test]
fn far_coord_buffer_chest_respects_tier_rate_full_neighbor_and_disconnect() {
    let build = |tier: u8| {
        let mut rig = Rig::new(blocks());
        rig.put(far(2, 1, 2), &format!("base:buffer_chest_t{tier}"));
        rig.put(far(3, 1, 2), "base:chest");
        assert!(rig.settle().is_empty());
        let dust = rig.item("copper_dust");
        assert_eq!(rig.give(far(2, 1, 2), dust, 40), 40);
        (rig, dust)
    };
    for step in [0.05f32, 0.1, 0.5, 2.0] {
        let (mut rig, dust) = build(0);
        rig.tick((4.0 / step).round() as u32, step);
        assert_eq!(rig.count(far(3, 1, 2), dust), 16, "步长 {step}");
        assert_eq!(rig.count(far(2, 1, 2), dust), 24, "步长 {step}");
    }
    let (mut fast, dust) = build(3);
    fast.tick(10, 0.1);
    assert_eq!(fast.count(far(3, 1, 2), dust), 32);
    assert_eq!(fast.count(far(2, 1, 2), dust), 8);
    // 邻箱被他物塞满时拒收，货物留在缓冲箱内不丢。
    let (mut full, dust) = build(0);
    let other = full.item("iron_dust");
    (0..27).for_each(|_| _ = full.give(far(3, 1, 2), other, 64));
    full.tick(40, 0.1);
    assert_eq!(full.count(far(3, 1, 2), dust), 0);
    assert_eq!(full.count(far(2, 1, 2), dust), 40);
    // 断开邻箱后不再继续排出。
    let (mut cut, dust) = build(0);
    cut.clear(far(3, 1, 2));
    cut.settle();
    cut.tick(40, 0.1);
    assert_eq!(cut.count(far(2, 1, 2), dust), 40);
}

fn build_node_net() -> Rig {
    let mut rig = Rig::new(blocks());
    let layout = [
        (0, 1, "base:chest"),
        (1, 1, "base:transfer_node"),
        (2, 1, "base:pipe_t0"),
        (3, 1, "base:pipe_t0"),
        (4, 1, "base:pipe_t0"),
        (2, 0, "base:chest"),
        (3, 0, "base:chest"),
        (5, 1, "base:chest"),
    ];
    layout
        .into_iter()
        .for_each(|(dx, dz, n)| rig.put(far(dx, 1, dz), n));
    assert!(rig.settle().is_empty());
    rig
}

#[test]
fn far_coord_transfer_node_filters_limits_and_rejects_invalid_config() {
    let (mut a, mut b) = (build_node_net(), build_node_net());
    let (copper, iron) = (a.item("copper_dust"), a.item("iron_dust"));
    let (list, _) = a.ind.pipes().node_report(far(1, 1, 1)).unwrap();
    assert_eq!(list, [far(2, 1, 0), far(3, 1, 0), far(5, 1, 1)]);
    assert_eq!(a.give(far(0, 1, 1), copper, 40), 40);
    assert_eq!(b.give(far(0, 1, 1), copper, 40), 40);
    a.tick(70, 0.1);
    b.tick(14, 0.5);
    for pos in [far(0, 1, 1), far(2, 1, 0), far(3, 1, 0), far(5, 1, 1)] {
        assert_eq!(a.count(pos, copper), b.count(pos, copper));
    }
    let mut net = build_node_net();
    net.put(far(3, 1, 1), "base:pipe_filter");
    net.put(far(4, 1, 1), "base:pipe_limiter");
    net.settle();
    assert!(!net.ind.configurable(far(1, 1, 1), "node:4"));
    assert!(!net.ind.configurable(far(2, 1, 1), "node:1"));
    assert!(net.ind.pipes.set_node_kits(far(1, 1, 1), 4).is_err());
    assert!(net.ind.pipes.set_node_kits(far(2, 1, 1), 1).is_err());
    assert!(net.ind.configure(far(2, 1, 1), "limit:5").is_err());
    net.ind
        .set_pipe_filter(far(3, 1, 1), &["copper_dust"])
        .unwrap();
    net.ind.set_pipe_limit(far(4, 1, 1), 2).unwrap();
    net.settle();
    assert_eq!(net.give(far(0, 1, 1), iron, 8), 8);
    assert_eq!(net.give(far(0, 1, 1), copper, 12), 12);
    net.tick(300, 0.1);
    assert_eq!(net.count(far(2, 1, 0), iron), 8);
    assert_eq!(net.count(far(3, 1, 0), iron), 0);
    assert_eq!(net.count(far(5, 1, 1), iron), 0);
    assert_eq!(net.count(far(5, 1, 1), copper), 2);
    let nodes = [far(0, 1, 1), far(2, 1, 0), far(3, 1, 0), far(5, 1, 1)];
    assert_eq!(
        nodes.into_iter().map(|p| net.count(p, copper)).sum::<u32>(),
        12
    );
    net.clear(far(0, 1, 1));
    net.settle();
    assert!(net.ind.pipes().node_report(far(1, 1, 1)).is_none());
}

#[test]
fn hopper_blocks_and_invalid_slot_access_reject_gracefully() {
    let reg = blocks();
    for name in mw_mod_containers::hopper::HOPPER_BLOCKS {
        assert!(
            reg.lookup(name).is_some() && mw_circuit::RECEIVERS.contains(&name),
            "{name}"
        );
    }
    let (items, _) = mw_play::default_items().unwrap();
    let (mut chests, mut cont) = (
        Chests::new(&reg, Arc::new(items)),
        Containers::new(&reg, 64),
    );
    let (mut world, pos) = (World::new(), far(0, 2, 0));
    world.insert_chunk(pos.chunk(), Chunk::filled(AIR));
    world.drain_events();
    world.set_block(pos, reg.lookup("base:hopper").unwrap());
    let ev = world.drain_events();
    chests.on_events(&world, &ev);
    cont.on_events(&world, &ev);
    let hopper = chests.chest_at(&world, pos).unwrap();
    assert_eq!(hopper.read().unwrap().slots().len(), 5);
    let stack = ChestStack::new(ItemId(3), 10);
    assert_eq!(
        hopper.write().unwrap().set_slot(5, Some(stack)),
        Some(stack)
    );
    assert_eq!(hopper.read().unwrap().total(), 0);
    assert!(!hopper.write().unwrap().restore_slots(vec![None; 4]));
    let ret = hopper
        .write()
        .unwrap()
        .set_slot(0, Some(ChestStack::new(ItemId(3), 100)))
        .unwrap();
    assert_eq!(hopper.read().unwrap().total() + ret.count, 100);
    assert!(hopper.read().unwrap().total() <= 64);
    world.set_block(pos, AIR);
    let ev = world.drain_events();
    assert_eq!(chests.on_events(&world, &ev).len(), 1);
    cont.on_events(&world, &ev);
}
