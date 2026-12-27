//! 反物质端到端：束线打到靶上，带深冷的磁阱攒下反物质；断电吃完后备就排空。

use mw_content::chem_fluid_id;
use mw_factory_host::{FactoryState, Motion};
use mw_machine::{SiteKind, SiteSpec};
use mw_mod_logistics::site::Containers;
use mw_power::SourceKind;
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

fn at(x: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), coord(4), coord(z))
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
        let below = |z| BlockPos::new(coord(x), coord(3), coord(z));
        self.put(below(4), "cable_t4");
        self.put(below(3), "creative_source");
        self.put(at(x, 4), name);
    }

    /// 六档机器用的电：脚下铺六档电缆，另一头登记一个六档免费电源。
    fn powered_t6(&mut self, x: i32, name: &str) {
        let below = |z| BlockPos::new(coord(x), coord(3), coord(z));
        self.put(below(4), "cable_t6");
        self.put(at(x, 4), name);
        let spec = SiteSpec {
            tier: 6,
            width: 1,
            priority: 0,
            kind: SiteKind::Source {
                kind: SourceKind::Free,
                max_output: 7_290,
            },
        };
        let source = below(3);
        let factory = &mut self.state.industry.shop.factory;
        factory.set_site_terminals_for("test", &[(source, spec)]);
        self.state.advance(1_000).unwrap();
        let factory = &mut self.state.industry.shop.factory;
        let i = factory.power.site_source(source).unwrap();
        factory.plant.grid_mut().set_free_output(i, 7_290);
    }

    fn fill(&mut self, x: i32, fluid: &str, ml: u32) {
        let fluid = chem_fluid_id(fluid).unwrap();
        self.state
            .industry
            .shop
            .with_machine(at(x, 4), |m| {
                // 满了就不加。
                let _ = m.tanks_in[0].write().unwrap().fill(fluid, ml);
            })
            .unwrap();
    }

    fn step(&mut self) {
        for _ in 0..4 {
            self.state.advance(1_000).unwrap();
        }
    }

    /// 倒掉凉水塔的浓水，不然塔就停了。
    fn drain_tower(&mut self) {
        let emptied = self.state.industry.shop.with_machine(at(1, 4), |m| {
            for tank in &m.tanks_out {
                tank.write().unwrap().drain(u32::MAX);
            }
        });
        assert!(emptied.is_some());
    }

    fn take(&mut self, pos: BlockPos) {
        self.world.set_block(pos, AIR);
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }
}

/// 制冷那一套同深冷测试；打靶机在 z=5，束线沿 x 往东，磁阱贴着磁体。
fn lab() -> Site {
    let mut s = Site::new();
    s.powered(1, "cooling_tower_wet_t4");
    s.put(at(2, 4), "cooling_water_main");
    s.put(at(3, 4), "cooling_water_main");
    s.powered_t6(4, "helium_refrigerator_t6");
    for x in 5..=8 {
        s.put(at(x, 4), "cryo_pipe_vacuum");
    }
    s.put(at(9, 4), "sc_magnet");
    s.fill(1, "water", 4000);
    s.fill(4, "helium", 4000);
    s.put(at(9, 5), "antimatter_trap_small");
    s.put(at(9, 6), "plant_power");
    s.put(at(11, 5), "antimatter_target");
    // 三十个加速腔，每三个一块聚焦磁铁；泵和配电柜在束线上方。
    let mut cavities = 0;
    let mut x = 12;
    while cavities < 30 {
        let quad = (x - 12) % 4 == 3;
        s.put(at(x, 5), if quad { "beam_quad" } else { "beam_cavity" });
        let above = |dy| BlockPos::new(coord(x), coord(4 + dy), coord(5));
        s.put(above(1), "plant_power");
        s.put(above(2), "plant_pump");
        cavities += i32::from(!quad);
        x += 1;
    }
    s.put(at(x, 5), "beam_source_proton");
    s
}

#[test]
fn a_cold_trap_fills_from_the_target_and_drains_without_power() {
    let mut s = lab();
    let trap = at(9, 5);
    for _ in 0..300 {
        // 凉水塔蒸发要补水，氦气有损耗。
        s.fill(1, "water", 4_000);
        s.fill(4, "helium", 4_000);
        s.drain_tower();
        s.step();
    }
    let view = s.state.antimatter_trap(trap).unwrap();
    assert_eq!(view.stored, 2, "{view:?}");
    assert_eq!(s.state.motion(at(11, 5)), Motion::Run, "打靶时灯亮");
    s.take(at(9, 6));
    for _ in 0..16 {
        s.step();
    }
    let view = s.state.antimatter_trap(trap).unwrap();
    assert_eq!(view.stored, 0, "{view:?}");
}
