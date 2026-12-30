//! 客户端玩法层物品管、流体管、过滤管、限量管与节点分叉接线集成测试：
//! 覆盖满格/错液/断开/非法载荷拒收、步长无关确定性，以及超越 `i32` 范围的
//! 64 位 `Coord` 远坐标确定性。
#![cfg(feature = "factory")]

use mw_content::logistics_blocks::register_logistics_blocks;
use mw_items::ItemId;
use mw_logistics::{store::ItemStore, Stack};
use mw_machine::register_machine_blocks;
use mw_play::{Conduits, Containers, FilterError, Industry, CHEST_SLOTS};
use mw_world::{BlockPos, BlockRegistry, Chunk, Coord, Registry, World, AIR};

const WATER: u32 = 1;
const OIL: u32 = 2;
const ORIGIN: BlockPos = BlockPos::new(0, 1, 1);
const FAR: BlockPos = BlockPos::new(5_000_000_003, 4, -5_000_000_005);

fn at(base: BlockPos, dx: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(base.x + dx, base.y, base.z + dz)
}

struct Fx {
    reg: Registry,
    world: World,
    ind: Industry,
    cond: Conduits,
    cont: Containers,
    base: BlockPos,
}

impl Fx {
    fn new(base: BlockPos, cells: &[(Coord, Coord, &str)]) -> Self {
        let mut reg = Registry::new();
        register_machine_blocks(&mut reg).unwrap();
        register_logistics_blocks(&mut reg).unwrap();
        let ind = Industry::new(&reg).unwrap();
        let cond = Conduits::new(&reg);
        let cont = Containers::new(&reg, 64);
        let mut world = World::new();
        for cx in -1..=1 {
            for cz in -1..=1 {
                world.insert_chunk(at(base, cx * 16, cz * 16).chunk(), Chunk::filled(AIR));
            }
        }
        world.drain_events();
        let mut fx = Self {
            reg,
            world,
            ind,
            cond,
            cont,
            base,
        };
        for &(x, z, name) in cells {
            fx.place(x, z, name);
        }
        assert_eq!(fx.settle(), (0, 0));
        fx
    }

    fn p(&self, x: Coord, z: Coord) -> BlockPos {
        at(self.base, x, z)
    }

    fn place(&mut self, x: Coord, z: Coord, name: &str) {
        let id = if name == "air" {
            AIR
        } else {
            self.reg.lookup(&format!("base:{name}")).unwrap()
        };
        self.world.set_block(self.p(x, z), id);
    }

    fn settle(&mut self) -> (u32, u32) {
        let ev = self.world.drain_events();
        self.cond.on_events(&self.world, &ev);
        let mut drops = self.cont.on_events(&self.world, &ev);
        drops.extend(
            self.ind
                .apply_with_pipes(&self.world, &mut self.cond, &mut self.cont, &ev),
        );
        (
            drops.iter().flat_map(|d| &d.items).map(|i| i.1).sum(),
            drops.iter().flat_map(|d| &d.fluids).map(|f| f.1).sum(),
        )
    }

    fn id(&self, key: &str) -> u32 {
        self.ind.items().id(key).unwrap().0
    }

    fn run(&mut self, seconds: f32, step: f32) {
        for _ in 0..(seconds / step).round() as u32 {
            self.ind.tick(step);
        }
    }

    fn give(&mut self, p: BlockPos, item: u32, count: u32) {
        let c = self.cont.chest_at(&self.world, p).unwrap();
        assert_eq!(c.write().unwrap().give(Stack { item, count }), count);
    }

    fn count(&mut self, p: BlockPos, item: u32) -> u32 {
        self.cont
            .chest_at(&self.world, p)
            .map_or(0, |c| c.read().unwrap().count_of(item))
    }

    fn total(&mut self, p: BlockPos) -> u32 {
        self.cont
            .chest_at(&self.world, p)
            .map_or(0, |c| c.read().unwrap().total())
    }

    fn ml(&mut self, p: BlockPos) -> u32 {
        self.cont
            .tanks()
            .tank_at(&self.world, p)
            .map_or(0, |t| t.read().unwrap().amount())
    }

    fn pour(&mut self, p: BlockPos, fluid: u32, amount: u32) {
        let t = self.cont.tanks().tank_at(&self.world, p).unwrap();
        assert_eq!(t.write().unwrap().fill(fluid, amount).unwrap(), amount);
    }

    fn input(&mut self, p: BlockPos, item: u32) -> u32 {
        self.ind.with_machine(p, |m| m.input.count(item)).unwrap()
    }
}

const FILTER_LINE: &[&str] = &["chest", "pipe_filter", "pipe_limiter", "pipe_t0", "crusher"];
const FLUID_LINE: &[&str] = &[
    "tank",
    "fluid_pipe_t0",
    "fluid_pipe_t0",
    "fluid_pipe_t0",
    "tank",
];
const CHEST_LINE: &[&str] = &["chest", "pipe_t0", "pipe_t0", "chest"];
const FORK_NET: &[(Coord, Coord, &str)] = &[
    (0, 4, "chest"),
    (1, 4, "transfer_node"),
    (2, 4, "pipe_t0"),
    (3, 4, "pipe_fork"),
    (3, 3, "pipe_t0"),
    (3, 2, "chest"),
    (3, 5, "pipe_t0"),
    (3, 6, "chest"),
    (4, 4, "pipe_t0"),
    (5, 4, "pipe_t0"),
    (6, 4, "chest"),
];

fn new_line(base: BlockPos, names: &[&str]) -> Fx {
    let cells: Vec<_> = names
        .iter()
        .enumerate()
        .map(|(i, n)| (i as Coord, 0, *n))
        .collect();
    Fx::new(base, &cells)
}

#[test]
fn filter_limiter_and_invalid_payloads_wire_cleanly() {
    let mut fx = new_line(ORIGIN, FILTER_LINE);
    let (copper, iron) = (fx.id("copper_dust"), fx.id("iron_dust"));
    let (src, filt, lim, pipe, dst) = (fx.p(0, 0), fx.p(1, 0), fx.p(2, 0), fx.p(3, 0), fx.p(4, 0));

    // 非法载荷拒收且不改变状态。
    assert_eq!(
        fx.ind.set_pipe_filter(dst, &["copper_dust"]),
        Err(FilterError::NotAPipe)
    );
    assert_eq!(
        fx.ind.set_pipe_filter(pipe, &["no_such_item"]),
        Err(FilterError::UnknownItem)
    );
    assert_eq!(fx.ind.set_pipe_limit(pipe, 3), Err(FilterError::NotAPipe));
    assert_eq!(fx.ind.set_pipe_limit(filt, 3), Err(FilterError::NotAPipe));
    assert!(!fx.cond.set_arrow(&fx.world, dst, fx.p(5, 0)));
    assert!(!fx.ind.configurable(pipe, "rule:in:white;all;colour=red"));
    assert!(fx.ind.configure(pipe, "rule:9:white;all").is_err());
    assert!(fx.ind.configure(dst, "rule:in:white;all").is_err());

    let keys: Vec<_> = (0..10)
        .map(|i| fx.ind.items().get(ItemId(i)).key.clone())
        .collect();
    let names: Vec<_> = keys.iter().map(String::as_str).collect();
    assert_eq!(
        fx.ind.set_pipe_filter(pipe, &names[..7]),
        Err(FilterError::TooLong)
    );
    assert_eq!(
        fx.ind.set_pipe_filter(filt, &names),
        Err(FilterError::TooLong)
    );

    fx.ind.set_pipe_filter(filt, &["copper_dust"]).unwrap();
    fx.ind.set_pipe_limit(lim, 3).unwrap();
    fx.give(src, copper, 8);
    fx.give(src, iron, 5);
    fx.settle();
    fx.run(40.0, 0.1);
    assert_eq!(fx.input(dst, copper), 3);
    assert_eq!(fx.count(src, copper), 5);
    assert_eq!(fx.count(src, iron), 5);
    assert_eq!(fx.ind.pipes().in_transit(), 0);

    // 断开中间管道后清理限量，且无货物丢失。
    fx.place(2, 0, "air");
    let (spilled, _) = fx.settle();
    assert_eq!(fx.ind.pipe_limit(lim), None);
    assert_eq!(fx.total(src) + fx.input(dst, copper) + spilled, 13);
}

#[test]
fn full_target_chest_and_fluid_mismatch_or_break_preserve_totals() {
    let mut fx = new_line(ORIGIN, CHEST_LINE);
    let dust = fx.id("copper_dust");
    let (src, dst) = (fx.p(0, 0), fx.p(3, 0));
    let cap = 64 * CHEST_SLOTS as u32;
    let full = fx.cont.chest_at(&fx.world, dst).unwrap();
    for _ in 0..CHEST_SLOTS {
        full.write().unwrap().give(Stack {
            item: dust,
            count: 64,
        });
    }
    fx.give(src, dust, 16);
    fx.run(40.0, 0.1);
    assert_eq!(
        fx.total(src) + fx.total(dst) + fx.ind.pipes().in_transit(),
        cap + 16
    );
    assert!(fx.ind.pipes().in_transit() > 0);

    // 错液：目标罐装油、源罐装水，互不混液且总量守恒。
    let mut fl = new_line(ORIGIN, FLUID_LINE);
    let (t0, t4) = (fl.p(0, 0), fl.p(4, 0));
    fl.pour(t0, WATER, 6_000);
    fl.pour(t4, OIL, 2_000);
    fl.settle();
    fl.run(15.0, 0.1);
    assert_eq!(
        fl.ml(t0) + fl.ml(t4) + fl.ind.fluid_pipes().in_transit(),
        8_000
    );
    let dst_tank = fl.cont.tanks().tank_at(&fl.world, t4).unwrap();
    assert_eq!(dst_tank.read().unwrap().contents(), Some((OIL, 2_000)));
    fl.place(2, 0, "air");
    assert_eq!(fl.settle(), (0, 0));
    assert_eq!((fl.ind.fluid_pipes().in_transit(), fl.ml(t0)), (0, 6_000));
}

#[test]
fn fork_network_is_step_size_and_far_coord_deterministic() {
    let run_fork = |base: BlockPos, step: f32| {
        let mut fx = Fx::new(base, FORK_NET);
        let dust = fx.id("copper_dust");
        let (src, dests) = (fx.p(0, 4), [fx.p(3, 2), fx.p(3, 6), fx.p(6, 4)]);
        fx.give(src, dust, 24);
        fx.run(12.0, step);
        let (out, left, transit) = (
            dests.map(|p| fx.count(p, dust)),
            fx.count(src, dust),
            fx.ind.pipes().in_transit(),
        );
        assert_eq!(out.iter().sum::<u32>() + left + transit, 24);
        (out, left, transit)
    };
    let o = run_fork(ORIGIN, 0.1);
    assert_eq!(o, run_fork(ORIGIN, 0.5));
    assert_eq!(o, run_fork(ORIGIN, 1.0));
    assert_eq!(o, run_fork(FAR, 0.1));
    assert_eq!(o, run_fork(FAR, 0.5));

    // 远坐标流体管与原点逐步一致，并覆盖箭头反向。
    let run_fluid = |base: BlockPos, step: f32| {
        let mut fx = new_line(base, FLUID_LINE);
        let (t0, t4) = (fx.p(0, 0), fx.p(4, 0));
        fx.pour(t4, WATER, 3_000);
        assert!(fx.cond.set_arrow(&fx.world, fx.p(2, 0), fx.p(1, 0)));
        fx.settle();
        fx.run(10.0, step);
        let mid = (fx.ml(t0), fx.ml(t4), fx.ind.fluid_pipes().in_transit());
        assert_eq!(mid.0 + mid.1 + mid.2, 3_000);
        mid
    };
    let f = run_fluid(ORIGIN, 0.1);
    assert_eq!(f, run_fluid(ORIGIN, 0.5));
    assert_eq!(f, run_fluid(FAR, 0.1));
}
