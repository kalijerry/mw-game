//! 客户端玩法层采石机、节点掉落与压板线接线集成测试：
//! 覆盖缺电/满格/非法载荷/越界拒收、步长无关确定性，以及超越 `i32` 范围的
//! 64 位 `Coord` 远坐标确定性。
#![cfg(feature = "factory")]

use mw_content::shard_items::{
    assembled_cost,
    press_line_balance::{CASING_PLATES, LINE_COST_MACHINES},
};
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_play::{
    default_blocks, default_items, Conduits, Containers, FilterError, Industry, CHEST_SLOTS,
};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, Coord, Registry, World, AIR};

const ORIGIN: BlockPos = BlockPos::new(8, 20, 8);
const FAR: BlockPos = BlockPos::new(5_000_000_008, 20, -5_000_000_008);
const OOB: BlockPos = BlockPos::new(-9_000_000_000, 128, 9_000_000_000);
const PRESS_LINE: [(&str, u32); 5] = [
    ("press_t5", 1),
    ("mill_stand", 2),
    ("mill_furnace", 1),
    ("mill_cooling", 1),
    ("mill_coiler", 1),
];
const ASSEMBLER_CAP: u32 = 64;

fn at(base: BlockPos, dx: Coord, dy: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(base.x + dx, base.y + dy, base.z + dz)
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
    fn new(base: BlockPos) -> Self {
        let reg = default_blocks().unwrap();
        let (ind, cond, cont) = (
            Industry::new(&reg).unwrap(),
            Conduits::new(&reg),
            Containers::new(&reg, 64),
        );
        let mut world = World::new();
        for cx in -1..=1 {
            for cz in -1..=1 {
                world.insert_chunk(at(base, cx * 16, 0, cz * 16).chunk(), Chunk::filled(AIR));
            }
        }
        world.drain_events();
        Self {
            reg,
            world,
            ind,
            cond,
            cont,
            base,
        }
    }

    fn p(&self, dx: Coord, dy: Coord, dz: Coord) -> BlockPos {
        at(self.base, dx, dy, dz)
    }

    fn put(&mut self, dx: Coord, dy: Coord, dz: Coord, name: &str) {
        let id = if name == "air" {
            AIR
        } else {
            self.reg.lookup(name).unwrap()
        };
        self.world.set_block(self.p(dx, dy, dz), id);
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

    fn id(&self, key: &str) -> u32 {
        self.ind.items().id(key).unwrap().0
    }

    fn build_quarry(&mut self, wheel: bool) {
        for dx in -2..=2 {
            for dz in -2..=2 {
                self.put(dx, -1, dz, "base:stone");
            }
        }
        self.put(-1, -1, -2, "base:planks");
        self.put(-2, -1, -2, "base:ore_copper");
        self.put(0, 0, 0, "base:quarry:west");
        self.put(1, 0, 0, "base:chest");
        if wheel {
            self.put(0, 0, 1, "base:waterwheel_t1");
            for (dx, dy, dz) in [(0, 1, 1), (-1, 0, 1), (1, 0, 1), (0, 0, 2)] {
                self.put(dx, dy, dz, "base:water");
            }
        }
        assert!(self.settle().is_empty());
    }

    fn run_quarry(&mut self, seconds: f32, step: f32) {
        for _ in 0..(seconds / step).round() as u32 {
            self.ind.tick(step);
            for (pos, id) in self.ind.dig_quarries(&self.world) {
                self.world.set_block(pos, id);
            }
            self.settle();
        }
    }

    fn chest_count(&mut self, dx: Coord, dy: Coord, dz: Coord, key: &str) -> u32 {
        let item = self.id(key);
        let c = self.cont.chest_at(&self.world, self.p(dx, dy, dz)).unwrap();
        let n = c.read().unwrap().count_of(item);
        n
    }

    fn is(&self, dx: Coord, dy: Coord, dz: Coord, name: &str) -> bool {
        self.world.block(self.p(dx, dy, dz)) == self.reg.lookup(name)
    }

    fn fill_chest(&mut self, dx: Coord, dy: Coord, dz: Coord, key: &str, count: u32) {
        let item = self.id(key);
        let c = self.cont.chest_at(&self.world, self.p(dx, dy, dz)).unwrap();
        assert_eq!(c.write().unwrap().give(Stack { item, count }), count);
    }
}

#[test]
fn quarry_rejects_unpowered_and_full_chest_and_keeps_built_blocks() {
    let mut unpowered = Fx::new(ORIGIN);
    unpowered.build_quarry(false);
    unpowered.run_quarry(10.0, 0.1);
    assert!(unpowered.is(-2, -1, -2, "base:ore_copper"));
    assert_eq!(unpowered.chest_count(1, 0, 0, "copper_ore"), 0);
    assert_eq!(unpowered.ind.conveyor.mine_lack(OOB), None);
    assert_eq!(unpowered.ind.conveyor.mine_lack(unpowered.p(1, 0, 0)), None);

    // 满箱时挖出的第一块铜矿留在采石机输出槽里，后续格子停挖且不丢货。
    let mut full = Fx::new(ORIGIN);
    full.build_quarry(true);
    for _ in 0..CHEST_SLOTS {
        full.fill_chest(1, 0, 0, "cobble", 64);
    }
    full.run_quarry(6.0, 0.1);
    let chest = full.cont.chest_at(&full.world, full.p(1, 0, 0)).unwrap();
    assert_eq!(chest.read().unwrap().total(), 64 * CHEST_SLOTS as u32);
    assert_eq!(full.chest_count(1, 0, 0, "copper_ore"), 0);
    assert_eq!(full.world.block(full.p(-2, -1, -2)), Some(AIR));
    assert!(full.is(-1, -1, -2, "base:planks"));
    assert!(full.is(0, -1, -2, "base:stone"));
    // 腾出一个空槽后，暂存的铜矿送进箱子，总量守恒。
    let cobble = full.id("cobble");
    assert!(chest.write().unwrap().take(64, &|i| i == cobble).is_some());
    full.run_quarry(1.5, 0.1);
    assert_eq!(full.chest_count(1, 0, 0, "copper_ore"), 1);
    assert_eq!(
        chest.read().unwrap().total(),
        64 * (CHEST_SLOTS as u32 - 1) + 1
    );
}

#[test]
fn node_kits_reject_invalid_payloads_and_drop_on_break() {
    let mut fx = Fx::new(ORIGIN);
    let cells = [
        (-1, 0, "base:chest"),
        (0, 0, "base:transfer_node"),
        (1, 0, "base:pipe_t0"),
        (2, 0, "base:chest"),
    ];
    for (dx, dz, name) in cells {
        fx.put(dx, 0, dz, name);
    }
    assert!(fx.settle().is_empty());

    let node = fx.p(0, 0, 0);
    let pipe = fx.p(1, 0, 0);
    let chest = fx.p(-1, 0, 0);

    // 非节点、越界、超上限提速件数一律拒收。
    for (p, n) in [(pipe, 1), (chest, 1), (OOB, 1), (node, 4), (node, u8::MAX)] {
        assert_eq!(fx.ind.pipes.set_node_kits(p, n), Err(FilterError::NotAPipe));
    }
    assert!(fx.ind.installed_modules(OOB).is_empty());
    assert!(fx.ind.pipes.node_report(OOB).is_none());

    // 合法装配后拆毁节点，掉落 2 个提速件。
    fx.ind.pipes.set_node_kits(node, 2).unwrap();
    fx.settle();
    let kit = fx.id("transfer_boost_kit");
    assert_eq!(fx.ind.installed_modules(node), ["transfer_boost_kit"; 2]);
    fx.put(0, 0, 0, "air");
    let drops = fx.settle();
    assert_eq!(
        drops
            .iter()
            .filter(|d| d.0 == kit)
            .map(|d| d.1)
            .sum::<u32>(),
        2
    );
}

#[test]
fn quarry_and_near_node_are_step_size_and_far_coord_deterministic() {
    let run_quarry = |base: BlockPos, step: f32| {
        let mut fx = Fx::new(base);
        fx.build_quarry(true);
        fx.run_quarry(6.0, step);
        assert_eq!(fx.world.block(fx.p(-2, -1, -2)), Some(AIR));
        assert!(fx.is(-1, -1, -2, "base:planks"));
        (
            fx.chest_count(1, 0, 0, "copper_ore"),
            fx.chest_count(1, 0, 0, "cobble"),
        )
    };
    let origin = run_quarry(ORIGIN, 0.1);
    assert_eq!(origin.0, 1);
    assert_eq!(origin, run_quarry(ORIGIN, 0.5));
    assert_eq!(origin, run_quarry(ORIGIN, 1.0));
    assert_eq!(origin, run_quarry(FAR, 0.1));
    assert_eq!(origin, run_quarry(FAR, 0.5));

    // 就近节点在远坐标与不同步长下投递一致。
    let run_node = |base: BlockPos, step: f32| {
        let mut fx = Fx::new(base);
        let net = [
            (0, 1, "base:chest"),
            (1, 1, "base:transfer_node_near"),
            (2, 1, "base:pipe_t0"),
            (3, 1, "base:pipe_t0"),
            (2, 0, "base:chest"),
            (4, 1, "base:chest"),
        ];
        for (dx, dz, name) in net {
            fx.put(dx, 0, dz, name);
        }
        fx.settle();
        fx.fill_chest(0, 0, 1, "copper_dust", 24);
        for _ in 0..(12.0 / step).round() as u32 {
            fx.ind.tick(step);
        }
        let mut c = |x, z| fx.chest_count(x, 0, z, "copper_dust");
        (c(2, 0), c(4, 1), c(0, 1))
    };
    let n = run_node(ORIGIN, 0.1);
    assert_eq!(n.0, 24);
    assert_eq!(n, run_node(ORIGIN, 0.5));
    assert_eq!(n, run_node(FAR, 0.1));
    assert_eq!(n, run_node(FAR, 0.5));
}

#[test]
fn press_line_recipe_wiring_matches_assembled_cost() {
    let (items, recipes) = default_items().unwrap();
    let (mut plates, mut gears, mut boards) = (0, 0, 0);
    for (key, pieces) in PRESS_LINE {
        let makers = recipes.makers(items.id(key).unwrap());
        assert_eq!(makers.len(), 1, "{key}");
        assert_eq!(makers[0].station, "assembler", "{key}");
        for s in makers[0].ingredients() {
            assert!((1..=ASSEMBLER_CAP).contains(&s.count), "{key}");
            match items.get(s.item).key.as_str() {
                "plate_titanium" => plates += s.count * pieces,
                "gear_titanium" => gears += s.count * pieces,
                "control_board_t5" => boards += s.count * pieces,
                "casing_t5" => plates += s.count * CASING_PLATES * pieces,
                other => panic!("{key} 多出配料 {other}"),
            }
        }
    }
    let one = assembled_cost(4);
    let want = [one.plates, one.gears, one.circuits].map(|n| n * LINE_COST_MACHINES);
    for (got, want) in [plates, gears, boards].into_iter().zip(want) {
        assert!((want..want + 6).contains(&got), "{got} vs {want}");
    }
}
