//! 压板线（单机与服务端共用 `FactoryState`）：排成线整批压，拆掉一台就回到一次一份。

use mw_factory_host::FactoryState;
use mw_machine::press_line::LINE_RUNS;
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const PRESS: BlockPos = BlockPos::new(6, 4, 4);

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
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
        mw_content::press_line_items::register_press_line_blocks(&mut reg).unwrap();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
        }
    }

    fn put(&mut self, x: i32, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(PRESS.offset([x, 0, 0]), id);
        self.flush();
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    /// 机器此刻一批最多压几份。
    fn bulk(&self) -> u32 {
        let read = |m: &mw_machine::Machine| m.bulk();
        self.state.industry.read_machine(PRESS, read).unwrap()
    }
}

#[test]
fn the_batch_grows_with_every_stand_and_falls_back_when_a_part_goes() {
    let mut s = Site::new();
    s.put(0, "press_t5");
    assert_eq!(s.bulk(), 1);
    s.put(-1, "mill_furnace");
    assert_eq!((s.bulk(), s.state.press_lines.runs(PRESS)), (1, None));
    s.put(1, "mill_coiler");
    assert_eq!(s.bulk(), LINE_RUNS[0]);
    // 卷取机让出位置，加一台机架，再把卷取机放到外侧。
    s.put(1, "mill_stand");
    assert_eq!(s.bulk(), 1);
    s.put(2, "mill_coiler");
    assert_eq!(s.bulk(), LINE_RUNS[1]);
    s.put(2, "mill_stand");
    s.put(3, "mill_coiler");
    assert_eq!(s.bulk(), LINE_RUNS[2]);
    s.world.set_block(PRESS.offset([-1, 0, 0]), AIR);
    s.flush();
    assert_eq!((s.bulk(), s.state.press_lines.runs(PRESS)), (1, None));
}

#[test]
fn the_line_is_kept_in_the_save_and_bad_bytes_are_refused() {
    let mut s = Site::new();
    for (x, name) in [(0, "press_t5"), (-1, "mill_furnace"), (1, "mill_coiler")] {
        s.put(x, name);
    }
    let bytes = s.state.press_lines.save();
    let mut back = mw_mod_machine::PressLineSite::new(&s.reg);
    back.load(&bytes).unwrap();
    assert_eq!(back.runs(PRESS), Some(LINE_RUNS[0]));
    let mut bad = bytes.clone();
    *bad.last_mut().unwrap() = 9;
    assert!(back.load(&bad).is_err());
    assert!(back.load(&bytes[..bytes.len() - 1]).is_err());
    assert_eq!(back.runs(PRESS), Some(LINE_RUNS[0]), "读坏的内容不改原状态");
}
