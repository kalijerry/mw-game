//! 冷量接线层：认件、切步、没有冷源时的读数、拆除和存档。

use mw_cold::{Grade, Short};
use mw_machine::{Factory, Plant};
use mw_mod_cold::{ColdSite, CATALOG, SLICE_MS};
use mw_power::{GreedyAllocator, Grid, GridSpec};
use mw_world::{coord, BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn at(x: i32) -> BlockPos {
    BlockPos::new(coord(x), coord(4), coord(0))
}

struct Fixture {
    reg: Registry,
    world: World,
    factory: Factory,
    site: ColdSite,
}

impl Fixture {
    fn new() -> Self {
        let mut reg = Registry::new();
        for (name, _) in CATALOG {
            let name: &'static str = Box::leak(format!("base:{name}").into_boxed_str());
            reg.register(BlockDef::solid(name, 0)).unwrap();
        }
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let site = ColdSite::new(&reg);
        let factory = Factory::new(Plant::new(
            Grid::new(GridSpec::default()),
            Box::new(GreedyAllocator),
        ));
        Self {
            reg,
            world,
            factory,
            site,
        }
    }

    fn set(&mut self, x: i32, name: &str) {
        let id = match name {
            "" => AIR,
            name => self.reg.lookup(&format!("base:{name}")).unwrap(),
        };
        self.world.set_block(at(x), id);
        let events = self.world.drain_events();
        self.site.apply(&mut self.factory, &self.world, &events);
    }
}

#[test]
fn an_empty_site_never_splits_a_step() {
    let mut f = Fixture::new();
    assert_eq!(f.site.slice_left(0), u64::MAX);
    f.set(1, "cold_pipe");
    assert_eq!(f.site.slice_left(SLICE_MS + 1), SLICE_MS - 1);
    f.set(1, "");
    assert_eq!(f.site.slice_left(0), u64::MAX);
}

#[test]
fn a_user_without_pipe_or_source_is_told_why() {
    let mut f = Fixture::new();
    f.set(1, "jacket_reactor_t4");
    f.site.tick(&mut f.factory, 0);
    let reading = f.site.reading(at(1)).unwrap();
    assert_eq!((reading.grade, reading.permille), (Grade::Chilled, 0));
    assert_eq!(reading.short, Some(Short::NoPipe));

    f.set(2, "cold_pipe");
    f.site.tick(&mut f.factory, 0);
    assert_eq!(f.site.reading(at(1)).unwrap().short, Some(Short::NoSource));

    // 冷却水管接不进冷水用户。
    f.set(2, "cooling_water_pipe");
    f.site.tick(&mut f.factory, 0);
    assert_eq!(f.site.reading(at(1)).unwrap().short, Some(Short::NoPipe));

    f.set(1, "");
    assert_eq!(f.site.reading(at(1)), None);
}

#[test]
fn a_save_loads_back_byte_for_byte() {
    let mut f = Fixture::new();
    f.set(1, "quench_tank_t4");
    f.set(2, "cooling_water_main");
    f.set(3, "cooling_tower_wet_t4");
    f.site.tick(&mut f.factory, 7 * SLICE_MS);
    let bytes = f.site.save();

    let mut back = ColdSite::new(&f.reg);
    back.load(&mut f.factory, &bytes).unwrap();
    assert_eq!(back.save(), bytes);
    assert_eq!(back.reading(at(1)).unwrap().permille, 0);
    assert!(back
        .load(&mut f.factory, &bytes[..bytes.len() - 1])
        .is_err());
    assert!(back.load(&mut f.factory, &[9]).is_err());
}
