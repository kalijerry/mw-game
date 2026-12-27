//! 河坝水电接进宿主：坝体围库、放水发电、拆坝停机、读档保留水量。
//!
//! 手算：4 块坝体挡 64 格，库面实有 8×4=32 格水，库容 3,200，开局半满 1,600。
//! 天然来水全年平均 32/4+1=9 每秒，开局是丰水期，每秒进 13。

use mw_factory_host::FactoryState;
use mw_machine::{SiteKind, SiteSpec};
use mw_mod_logistics::site::Containers;
use mw_power::ChargeMode;
use mw_save::DirStore;
use mw_world::{coord, BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const GAUGE: BlockPos = BlockPos::new(3, 2, 3);
const TURBINE: BlockPos = BlockPos::new(2, 2, 3);
/// 受电储能，紧挨着机组。
const SINK: BlockPos = BlockPos::new(1, 2, 3);

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
    /// 走单机入口（带箱子、分阶段推进），否则走服务端入口。
    single: bool,
}

impl Site {
    fn open(single: bool, store: Option<&mut DirStore>) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(BlockDef::solid(name, 0)).unwrap();
        }
        reg.register(BlockDef::solid("base:water", 0)).unwrap();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, store).unwrap();
        let mut world = World::new();
        for y in 0..2 {
            world.insert_chunk(ChunkPos::new(0, y, 0), Chunk::filled(AIR));
        }
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
            single,
        }
    }

    fn put(&mut self, p: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(p, id);
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        let dropped = if self.single {
            self.state
                .on_events_with_chests(&self.world, &events, &events, &mut self.chests)
        } else {
            self.state.on_events(&self.world, &events, &mut self.chests)
        };
        assert!(dropped.is_empty());
    }

    fn run(&mut self, ms: u64, step: u64) {
        for _ in 0..ms / step {
            if self.single {
                self.state.advance_scheduled(step, None, |_| {}).unwrap();
            } else {
                self.state.advance(step).unwrap();
            }
        }
    }

    fn build(&mut self, walls: i32) {
        for x in 1..=3 {
            self.put(BlockPos::new(x, 1, 3), "cable_t2");
        }
        for z in 4..4 + walls {
            self.put(BlockPos::new(3, 2, coord(z)), "dam_wall_block");
        }
        for x in 4..12 {
            for z in 4..8 {
                self.put(BlockPos::new(x, 2, coord(z)), "water");
            }
        }
        self.put(GAUGE, "reservoir_gauge");
        self.put(TURBINE, "turbine_unit_t2");
        self.flush();
        let sink = SiteSpec {
            tier: 2,
            width: 1,
            priority: 1,
            kind: SiteKind::Store {
                capacity: 100_000_000,
                leak: 0,
                charge: ChargeMode::Any,
            },
        };
        let factory = &mut self.state.industry.shop.factory;
        factory.set_site_terminals_for("test", &[(SINK, sink)]);
    }

    fn sunk(&self) -> u64 {
        let f = &self.state.industry.shop.factory;
        let i = f.power.site_store(SINK).unwrap();
        f.plant.grid().stored(i) / 1000
    }
}

#[test]
fn a_dam_generates_and_stops_when_the_wall_is_too_short() {
    let mut long = Site::open(true, None);
    long.build(4);
    let dam = long.state.river.readout(GAUGE).unwrap();
    assert_eq!((dam.water, dam.capacity, dam.turbines), (1600, 3200, 1));
    long.run(20_000, 50);
    assert!(long.sunk() > 500, "放水发电：{}", long.sunk());
    assert!(long.state.river.readout(GAUGE).unwrap().water < 1600);

    let mut short = Site::open(true, None);
    short.build(1);
    assert_eq!(short.state.river.readout(GAUGE).unwrap().capacity, 1600);
}

#[test]
fn both_entries_and_any_step_agree_and_water_survives_reload() {
    let mut single = Site::open(true, None);
    let mut server = Site::open(false, None);
    single.build(4);
    server.build(4);
    single.run(10_000, 50);
    server.run(10_000, 1000);
    let water = single.state.river.readout(GAUGE).unwrap().water;
    assert_eq!(water, server.state.river.readout(GAUGE).unwrap().water);
    assert_eq!(single.sunk(), server.sunk());

    let bytes = single.state.river.save();
    let mut again = Site::open(true, None);
    again.build(4);
    again.state.river.load(&bytes).unwrap();
    assert_eq!(again.state.river.readout(GAUGE).unwrap().water, water);
    assert!(again.state.river.load(&bytes[..3]).is_err());
}

#[test]
fn right_clicking_the_gauge_reports_the_level() {
    let mut site = Site::open(true, None);
    site.build(4);
    assert!(site.state.industry.usable(GAUGE));
    assert!(site.state.industry.use_block(GAUGE));
    // 开局半满：第三档。
    assert_eq!(
        site.state.industry.take_notice(),
        Some("play.factory.river.level2")
    );
}
