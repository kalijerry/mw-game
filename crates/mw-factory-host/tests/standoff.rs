//! 危险工序的隔离区：挤着别的机器就记成太挤，拉开距离或垒土堤才解除；两种摆法对照。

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

    fn crowded(&self) -> bool {
        let read = self.state.industry.read_machine(at(4, 4), |m| m.crowded());
        read.expect("化工控制器在")
    }
}

#[test]
fn neighbours_within_reach_crowd_the_kettle_and_distance_clears_it() {
    let mut good = Site::new();
    good.put(at(4, 4), "chem_controller_t3");
    good.put(at(9, 4), "crusher");
    assert!(!good.crowded(), "隔 5 格够远");

    let mut bad = Site::new();
    bad.put(at(4, 4), "chem_controller_t3");
    bad.put(at(7, 4), "crusher");
    assert!(bad.crowded(), "3 格内挤着粉碎机");
    bad.cut(at(7, 4));
    assert!(!bad.crowded());
}

#[test]
fn a_dirt_bank_in_between_lets_them_sit_close() {
    let mut s = Site::new();
    s.put(at(7, 4), "crusher");
    s.put(at(4, 4), "chem_controller_t3");
    assert!(s.crowded(), "后放控制器也要查到");
    s.put(at(5, 4), "dirt");
    assert!(!s.crowded(), "土堤挡住了");
    s.cut(at(5, 4));
    assert!(s.crowded(), "土堤拆了又挤");
    s.put(at(6, 4), "stone");
    assert!(s.crowded(), "石墙不算土堤");
}
