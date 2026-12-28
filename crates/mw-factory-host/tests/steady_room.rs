//! 恒温总装：炉子挨着就记成不恒温，离远或砌砖墙才解除；两种摆法对照。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const Y: i32 = 4;

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

fn at(x: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), coord(Y), coord(z))
}

impl Site {
    fn new() -> Self {
        let mut reg = Registry::new();
        mw_worldgen::palette::Palette::register(&mut reg).unwrap();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let endgame = mw_content::shard_items::ENDGAME_GROUPS;
        mw_content::shard_extra::register_extra_blocks(&mut reg, endgame).unwrap();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        for x in 0..=3 {
            for z in 0..2 {
                world.insert_chunk(ChunkPos::new(x, 0, z), Chunk::filled(AIR));
            }
        }
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
        }
    }

    fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(pos, id);
        self.flush();
    }

    fn cut(&mut self, pos: BlockPos) {
        self.world.set_block(pos, AIR);
        self.flush();
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    // 房间放在载入范围中间：有格子没载入时判断不了，会沿用上次的结果。
    fn unsteady(&self) -> bool {
        let read = self
            .state
            .industry
            .read_machine(at(20, 12), |m| m.unsteady());
        read.expect("组件线控制器在")
    }
}

const LINE: &str = "component_line_controller_t6";

#[test]
fn a_furnace_within_six_cells_unsteadies_the_fitting_line() {
    let mut good = Site::new();
    good.put(at(20, 12), LINE);
    good.put(at(27, 12), "furnace_t3");
    assert!(!good.unsteady(), "隔 7 格够远");

    let mut bad = Site::new();
    bad.put(at(20, 12), LINE);
    bad.put(at(25, 12), "furnace_t3");
    assert!(bad.unsteady(), "5 格内有炉子");
    bad.cut(at(25, 12));
    assert!(!bad.unsteady());
}

#[test]
fn a_brick_wall_keeps_the_room_steady() {
    let mut s = Site::new();
    s.put(at(24, 12), "annealing_furnace");
    s.put(at(20, 12), LINE);
    assert!(s.unsteady(), "后放的控制器也要查到");
    s.put(at(22, 12), "brick");
    assert!(!s.unsteady(), "砖墙挡住了");
    s.cut(at(22, 12));
    assert!(s.unsteady(), "墙拆了又热");
    s.put(at(22, 12), "dirt");
    assert!(s.unsteady(), "土堤不隔热");
}

#[test]
fn the_researched_fitting_stays_locked_until_studied() {
    let mut s = Site::new();
    s.put(at(20, 12), LINE);
    let lean = |s: &Site| {
        let w = s.state.machine_window(at(20, 12), 0).unwrap();
        let rod = s.state.industry.items().id("rod_tungsten").unwrap();
        let rod = s.state.industry.items().get(rod).key.clone();
        (w.recipes.iter()).any(|r| r.inputs.contains(&(rod.clone(), 6)))
    };
    assert!(!lean(&s), "没研究时不列省料做法");
    s.state
        .industry
        .shop
        .set_researched(["shardm_lab_actuator6"]);
    assert!(lean(&s), "研究完才列出来");
}

#[test]
fn a_batch_started_near_heat_is_flagged_in_the_window() {
    use mw_factory_host::{WindowState, UNSTEADY_IDLE};
    let mut s = Site::new();
    s.put(at(24, 12), "furnace_t3");
    s.put(at(20, 12), LINE);
    s.put(at(19, 12), "cable_t5");
    s.put(at(18, 12), "creative_source");
    for (key, n) in [("casing_blank_t6", 4), ("plate_tungsten", 8)] {
        let id = s.state.industry.items().id(key).unwrap().0;
        s.state
            .industry
            .with_machine(at(20, 12), |m| m.input.insert(id, n));
    }
    // 创造电源一下一档地换，换到带得动组件线为止。
    let w = (0..8)
        .map(|_| {
            assert!(s.state.industry.use_block(at(18, 12)));
            s.state.advance(1_000).unwrap();
            s.state.machine_window(at(20, 12), 0).unwrap()
        })
        .find(|w| w.state == WindowState::Running)
        .expect("有一档电带得动");
    assert_eq!((w.state, w.reason), (WindowState::Running, UNSTEADY_IDLE));
}
