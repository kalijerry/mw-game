//! 超导磁体的深冷：凉水塔给氦制冷机排热，低温管把液氦送到磁体，设备贴着磁体才算冷。

use mw_content::chem_fluid_id;
use mw_factory_host::FactoryState;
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
                m.tanks_in[0].write().unwrap().fill(fluid, ml).unwrap();
            })
            .unwrap();
    }

    fn step(&mut self) {
        for _ in 0..4 {
            self.state.advance(1_000).unwrap();
        }
    }
}

/// 塔在 x=1，制冷机在 x=4，低温管从 x=5 铺到 x=8，磁体在 x=9。
fn plant() -> Site {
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
    s
}

#[test]
fn only_a_fed_magnet_keeps_the_device_beside_it_cold() {
    let mut s = plant();
    let devices = [at(9, 5), at(9, 4), at(11, 4)];
    s.step();
    assert_eq!(s.state.cryo(&devices), [false, false, false], "没装氦气");
    s.fill(4, "helium", 4000);
    s.step();
    assert_eq!(s.state.cryo(&devices), [true, true, false]);
    // 剪断低温管，磁体失冷。
    let cut = at(6, 4);
    s.world.set_block(cut, AIR);
    let events = s.world.drain_events();
    s.state.on_events(&s.world, &events, &mut s.chests);
    s.step();
    assert_eq!(s.state.cryo(&devices), [false, false, false]);
}

#[test]
fn a_superconducting_cable_only_carries_its_rating_while_cold() {
    let mut s = Site::new();
    s.powered(1, "cooling_tower_wet_t4");
    s.put(at(2, 4), "cooling_water_main");
    s.put(at(3, 4), "cooling_water_main");
    s.powered_t6(4, "nitrogen_liquefier_t6");
    for x in 5..=8 {
        s.put(at(x, 4), "cryo_pipe_vacuum");
    }
    let cable = at(7, 5);
    s.put(cable, "sc_cable_ln2_t6");
    s.fill(1, "water", 4000);
    let carries = |s: &Site| s.state.industry.shop.factory.cable_capacity(cable);
    s.step();
    assert_eq!(carries(&s), Some(3_000), "没装氮气");
    s.fill(4, "nitrogen", 4000);
    s.step();
    assert_eq!(carries(&s), Some(54_000));
    let cut = at(6, 4);
    s.world.set_block(cut, AIR);
    let events = s.world.drain_events();
    s.state.on_events(&s.world, &events, &mut s.chests);
    s.step();
    assert_eq!(carries(&s), Some(3_000));
}
