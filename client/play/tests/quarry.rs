#![cfg(feature = "factory")]
//! 采石机：水车带动时往下挖天然地层，货进旁边的箱子；别人搭的方块原样留着。

mod power_support;

use mw_logistics::store::ItemStore;
use mw_play::{Conduits, Containers, Industry};
use mw_world::Registry;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};
use power_support::{blocks, Mem};

const AT: BlockPos = BlockPos::new(8, 20, 8);
const CHEST: BlockPos = BlockPos::new(9, 20, 8);
const WHEEL: BlockPos = BlockPos::new(8, 20, 9);

struct Fx {
    reg: Registry,
    world: World,
    ind: Industry,
    cond: Conduits,
    cont: Containers,
}

impl Fx {
    fn new(wheel: bool) -> Self {
        let reg = blocks();
        let ind = Industry::new(&reg).unwrap();
        let cond = Conduits::new(&reg);
        let cont = Containers::new(&reg, 64);
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 1, 0), Chunk::filled(AIR));
        world.drain_events();
        let mut fx = Self {
            reg,
            world,
            ind,
            cond,
            cont,
        };
        // 第一层：一圈石头里夹一块木板和一块铜矿。
        for x in 6..=10 {
            for z in 6..=10 {
                fx.put(BlockPos::new(x, 19, z), "base:stone");
            }
        }
        fx.put(BlockPos::new(7, 19, 6), "base:planks");
        fx.put(BlockPos::new(6, 19, 6), "base:ore_copper");
        fx.put(AT, "base:quarry:west");
        fx.put(CHEST, "base:chest");
        if wheel {
            fx.put(WHEEL, "base:waterwheel_t1");
            for (x, y, z) in [(8, 21, 9), (7, 20, 9), (9, 20, 9), (8, 20, 10)] {
                fx.put(BlockPos::new(x, y, z), "base:water");
            }
        }
        assert!(fx.settle().is_empty());
        fx
    }

    fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self
            .reg
            .lookup(name)
            .unwrap_or_else(|| panic!("缺少 {name}"));
        self.world.set_block(pos, id);
    }

    fn settle(&mut self) -> Vec<(u32, u32)> {
        let events = self.world.drain_events();
        self.cond.on_events(&self.world, &events);
        let mut drops = self.cont.on_events(&self.world, &events);
        drops.extend(self.ind.apply_with_pipes(
            &self.world,
            &mut self.cond,
            &mut self.cont,
            &events,
        ));
        drops.into_iter().flat_map(|d| d.items).collect()
    }

    fn run(&mut self, steps: u32) {
        for _ in 0..steps {
            self.ind.tick(0.1);
            for (pos, id) in self.ind.dig_quarries(&self.world) {
                self.world.set_block(pos, id);
            }
            self.settle();
        }
    }

    fn count(&mut self, key: &str) -> u32 {
        let item = self.ind.items().id(key).unwrap().0;
        let chest = self.cont.chest_at(&self.world, CHEST).unwrap();
        let n = chest.read().unwrap().count_of(item);
        n
    }

    fn is(&self, pos: BlockPos, name: &str) -> bool {
        self.world.block(pos) == self.reg.lookup(name)
    }
}

#[test]
fn a_driven_quarry_digs_ground_and_leaves_built_blocks() {
    let mut fx = Fx::new(true);
    fx.run(30);
    // 第一格是铜矿，2 秒挖一格。
    assert!(fx.world.block(BlockPos::new(6, 19, 6)) == Some(AIR));
    assert_eq!(fx.count("copper_ore"), 1);
    fx.run(600);
    assert_eq!(fx.count("cobble"), 23, "25 格里一块矿、一块木板");
    assert!(fx.is(BlockPos::new(7, 19, 6), "base:planks"));
}

#[test]
fn a_quarry_without_rotation_digs_nothing() {
    let mut fx = Fx::new(false);
    fx.run(100);
    assert!(fx.is(BlockPos::new(6, 19, 6), "base:ore_copper"));
}

#[test]
fn a_loaded_quarry_carries_on_where_it_stopped() {
    let mut fx = Fx::new(true);
    fx.run(70);
    let dug = fx.count("cobble") + fx.count("copper_ore");
    assert!(dug >= 2);
    let mut store = Mem::default();
    fx.ind.save_transit(&mut store).unwrap();
    let mut again = Industry::new(&fx.reg).unwrap();
    again.load_transit(&mut store).unwrap();
    fx.ind = again;
    // 重新给水车和两头接线。
    let events = [mw_world::WorldEvent::ChunkLoaded(ChunkPos::new(0, 1, 0))];
    fx.ind
        .apply_with_pipes(&fx.world, &mut fx.cond, &mut fx.cont, &events);
    fx.run(100);
    assert!(fx.count("cobble") + fx.count("copper_ore") > dug);
}

const BELT: BlockPos = BlockPos::new(7, 20, 8);

/// 身后放传送带，由机械臂从箱子里往带上送 `key`。
fn feed(fx: &mut Fx, key: &str, n: u32) {
    let item = fx.ind.items().id(key).unwrap().0;
    let source = BlockPos::new(5, 20, 8);
    fx.put(source, "base:chest");
    fx.put(BlockPos::new(6, 20, 8), "base:robot_arm:west");
    fx.put(BELT, "base:conveyor:west");
    fx.put(BlockPos::new(6, 20, 9), "base:waterwheel_t1");
    for (x, y, z) in [(6, 21, 9), (5, 20, 9), (7, 20, 9), (6, 20, 10)] {
        fx.put(BlockPos::new(x, y, z), "base:water");
    }
    fx.settle();
    let chest = fx.cont.chest_at(&fx.world, source).unwrap();
    let put = chest
        .write()
        .unwrap()
        .give(mw_logistics::Stack { item, count: n });
    assert_eq!(put, n);
}

#[test]
fn a_charged_quarry_is_faster_and_loses_every_fourth_cell() {
    let mut fx = Fx::new(true);
    feed(&mut fx, "mining_charge", 40);
    fx.run(600);
    let got = fx.count("cobble") + fx.count("copper_ore");
    assert!(
        (17..=20).contains(&got),
        "24 格天然地层里有几格被炸碎：{got}"
    );
}

/// 采石机下面接上三层空区块。
fn deep_world() -> Fx {
    let mut fx = Fx::new(true);
    for y in [0, -1, -2] {
        fx.world
            .insert_chunk(ChunkPos::new(0, y, 0), Chunk::filled(AIR));
    }
    fx.world.drain_events();
    fx
}

/// 第 39 层的两格铁矿：一格在矿柱位置上，一格不在。
const PILLAR: BlockPos = BlockPos::new(8, -20, 8);
const STOPE: BlockPos = BlockPos::new(7, -20, 8);

/// 深部默认按房柱法采，矿柱留着；垫上充填料才连矿柱一起采，挖掉的换成石头。
#[test]
fn deep_ore_keeps_its_pillars_unless_backfilled() {
    for (fed, ore, left) in [(false, 1, "base:ore_iron"), (true, 2, "base:stone")] {
        let mut fx = deep_world();
        fx.put(PILLAR, "base:ore_iron");
        fx.put(STOPE, "base:ore_iron");
        if fed {
            feed(&mut fx, "backfill", 4);
        }
        fx.run(2000);
        assert_eq!(fx.count("iron_ore"), ore);
        assert!(fx.is(PILLAR, left));
        assert!(!fx.is(STOPE, "base:ore_iron"));
    }
}

/// 深部用药包是分段采法：矿柱上的矿也炸下来，但每三格采丢一格。
#[test]
fn sublevel_mining_takes_the_pillar_and_loses_some_ore() {
    let mut fx = deep_world();
    fx.put(PILLAR, "base:ore_iron");
    fx.put(STOPE, "base:ore_iron");
    feed(&mut fx, "mining_charge", 40);
    fx.run(2000);
    assert_eq!(fx.count("iron_ore"), 1);
    assert!(fx.world.block(PILLAR) == Some(AIR));
    assert!(fx.world.block(STOPE) == Some(AIR));
}

/// 井口旁装一台有水车带着的扇风机，同样的时间里挖得到更深处。
#[test]
fn a_driven_fan_keeps_the_deep_layers_at_full_speed() {
    for (fan, want) in [(false, 0), (true, 1)] {
        let mut fx = deep_world();
        fx.put(STOPE, "base:ore_iron");
        if fan {
            fx.put(BlockPos::new(8, 20, 7), "base:mine_fan");
            fx.put(BlockPos::new(8, 20, 6), "base:waterwheel_t1");
            for (x, y, z) in [(8, 21, 6), (7, 20, 6), (9, 20, 6), (8, 20, 5)] {
                fx.put(BlockPos::new(x, y, z), "base:water");
            }
            fx.settle();
        }
        fx.run(1400);
        assert_eq!(fx.count("iron_ore"), want);
        let lack = fx.ind.conveyor.mine_lack(AT);
        assert_eq!(lack.is_some_and(|(no_fan, _)| no_fan), !fan);
    }
}

/// 轻量版不分层：深部只在垫了充填料时挖，也不报缺设备。
#[test]
fn simple_mining_stops_at_the_deep_layers_without_backfill() {
    let mut fx = deep_world();
    fx.ind.conveyor.set_simple_mining(true);
    fx.put(STOPE, "base:ore_iron");
    fx.run(2000);
    assert!(fx.is(STOPE, "base:ore_iron"));
    assert_eq!(fx.ind.conveyor.mine_lack(AT), None);
}

/// 装一台设备和带它的水车，水车除设备那一面外浸在水里。
fn driven_gear(fx: &mut Fx, name: &str, at: BlockPos, wheel: BlockPos) {
    fx.put(at, name);
    fx.put(wheel, "base:waterwheel_t1");
    for [dx, dy, dz] in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, 0, 1], [0, 0, -1]] {
        let side = wheel.offset([dx, dy, dz]);
        if fx.world.block(side) == Some(AIR) {
            fx.put(side, "base:water");
        }
    }
}

/// 井下破碎机配上提升机，深部挖到同一格用的时间更短。
#[test]
fn a_crusher_beside_a_hoist_reaches_deep_ore_sooner() {
    let steps = [false, true].map(|crusher| {
        let mut fx = deep_world();
        fx.put(STOPE, "base:ore_iron");
        let fan = (BlockPos::new(8, 20, 7), BlockPos::new(8, 20, 6));
        driven_gear(&mut fx, "base:mine_fan", fan.0, fan.1);
        let hoist = (BlockPos::new(7, 20, 7), BlockPos::new(6, 20, 7));
        driven_gear(&mut fx, "base:mine_hoist", hoist.0, hoist.1);
        if crusher {
            let at = (BlockPos::new(9, 20, 7), BlockPos::new(10, 20, 7));
            driven_gear(&mut fx, "base:mine_crusher", at.0, at.1);
        }
        fx.settle();
        let mut steps = 0;
        while fx.is(STOPE, "base:ore_iron") && steps < 3000 {
            fx.run(10);
            steps += 10;
        }
        steps
    });
    assert!(steps[1] < steps[0] && steps[0] < 3000, "{steps:?}");
}
