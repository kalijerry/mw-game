//! 制冷从冷却水走到聚合料：凉水塔给机组排热，机组经冷管给夹套反应釜送冷。
//! 漏冷按 `mw-cold` 文档手算：裸细管冷水每格 5，保温每格 1。

use mw_content::chem_fluid_id;
use mw_factory_host::FactoryState;
use mw_machine::Diagnosis;
use mw_mod_logistics::site::Containers;
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const Y: i32 = 4;

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

fn at(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), coord(Y + y), coord(z))
}

impl Site {
    fn new() -> Self {
        let mut reg = Registry::new();
        mw_worldgen::palette::Palette::register(&mut reg).unwrap();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let endgame = mw_content::shard_items::ENDGAME_GROUPS;
        mw_content::shard_extra::register_extra_blocks(&mut reg, endgame).unwrap();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        for x in 0..=15 {
            world.insert_chunk(ChunkPos::new(x, 0, 0), Chunk::filled(AIR));
        }
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        let mut site = Self {
            reg,
            world,
            state,
            chests,
        };
        site.state.advance(200_000).unwrap();
        site
    }

    fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(pos, id);
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    /// 一台机器，脚下铺电缆，电缆另一头一个创造电源。
    fn powered(&mut self, x: i32, name: &str) {
        self.put(at(x, -1, 4), "cable_t4");
        self.put(at(x, -1, 3), "creative_source");
        self.put(at(x, 0, 4), name);
    }

    fn fill(&mut self, x: i32, tank: usize, fluid: &str, ml: u32) {
        let fluid = chem_fluid_id(fluid).unwrap();
        self.state
            .industry
            .shop
            .with_machine(at(x, 0, 4), |m| {
                m.tanks_in[tank].write().unwrap().fill(fluid, ml).unwrap();
            })
            .unwrap();
    }

    fn made(&self, x: i32) -> u32 {
        let shop = &self.state.industry.shop;
        shop.read_machine(at(x, 0, 4), |m| m.tanks_out[0].read().unwrap().amount())
            .unwrap()
    }

    fn running(&self, x: i32) -> bool {
        self.state.industry.shop.diagnose(at(x, 0, 4)) == Some(Diagnosis::Running)
    }

    fn share(&self, x: i32) -> u16 {
        self.state.cold.reading(at(x, 0, 4)).unwrap().permille
    }
}

/// 凉水塔在 x=0，机组在 x=2，反应釜在 x=`far`；冷管从机组铺到反应釜。
fn plant(far: i32, pipe: &str) -> Site {
    let mut s = Site::new();
    s.powered(0, "cooling_tower_wet_t4");
    s.powered(2, "chiller_water_t4");
    s.powered(far, "jacket_reactor_t4");
    for x in 0..=2 {
        s.put(at(x, 1, 4), "cooling_water_pipe");
    }
    for x in 2..=far {
        s.put(at(x, 0, 5), pipe);
    }
    s.fill(0, 0, "soft_water", 4000);
    s.fill(far, 0, "ethylene", 4000);
    s.fill(far, 1, "hydrogen", 200);
    s
}

#[test]
fn a_lagged_run_keeps_a_far_reactor_at_full_load() {
    // 149 格细管每秒最多过 1000：裸管漏 745，只剩 255 / 300 = 850‰；保温漏 149，不缺。
    let (mut bare, mut lagged) = (plant(150, "cold_pipe"), plant(150, "cold_pipe_lagged"));
    for s in [&mut bare, &mut lagged] {
        // 塔和机组先后开工，冷量在整秒生效。
        s.state.advance(3_000).unwrap();
        assert!(s.running(0) && s.running(2));
    }
    assert_eq!((bare.share(150), lagged.share(150)), (850, 1000));
    for s in [&mut bare, &mut lagged] {
        s.state.advance(15_000).unwrap();
    }
    // 第 2 秒起开工：满冷每批 8 秒做完两批，850‰ 每批 9412 毫秒只做完一批。
    assert_eq!((bare.made(150), lagged.made(150)), (1250, 2500));
}

#[test]
fn without_cooling_water_the_chiller_stops_and_so_does_the_reactor() {
    let mut s = plant(6, "cold_pipe_lagged");
    s.state.advance(3_000).unwrap();
    assert_eq!(s.share(6), 1000);
    s.put(at(1, 1, 4), "air");
    s.state.advance(3_000).unwrap();
    assert_eq!((s.share(2), s.share(6)), (0, 0));
    assert!(!s.running(2) && !s.running(6));
    let window = s.state.machine_window(at(6, 0, 4), 0).unwrap();
    assert_eq!(window.reason, mw_factory_host::COLD_SHORT);
    assert_eq!(window.reason_item, "0:no_source");
}

#[test]
fn step_size_does_not_change_what_the_reactor_makes() {
    let (mut once, mut many) = (plant(150, "cold_pipe"), plant(150, "cold_pipe"));
    once.state.advance(40_000).unwrap();
    for _ in 0..40_000 / 50 {
        many.state.advance(50).unwrap();
    }
    assert_eq!(once.made(150), many.made(150));
    assert!(once.made(150) > 0);
}
