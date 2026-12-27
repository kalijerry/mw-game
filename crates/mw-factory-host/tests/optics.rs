//! 激光光路接进工厂：照到才开工，说得清为什么停，振动掉精度、垫地基找回来，读档记住。
//! 数量照 `data/optics_chem.json` 手算：16 张钢板切 8 个钢齿轮，精度 70 到 89 出 7 个和 1 份回炉料。

use mw_factory_host::FactoryState;
use mw_machine::ItemIo;
use mw_mod_logistics::site::Containers;
use mw_save::{SaveError, StateStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::BTreeMap;

#[derive(Default)]
struct Mem(BTreeMap<String, Vec<u8>>);

impl StateStore for Mem {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
}

const LASER: BlockPos = BlockPos::new(3, 4, 4);
const MIRROR: BlockPos = BlockPos::new(8, 4, 4);
const CUTTER: BlockPos = BlockPos::new(8, 4, 9);
const CRUSHER: BlockPos = BlockPos::new(8, 4, 12);

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    mw_content::whole_machines::register_blocks(&mut reg).unwrap();
    reg
}

impl Site {
    fn new() -> Self {
        let reg = registry();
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

    fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).expect(name);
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

    /// 气体激光经一面镜子拐到切割台，台子接五档电。
    fn lay_out() -> Self {
        let mut site = Self::new();
        site.put(CUTTER, "laser_cutter");
        site.put(CUTTER.offset([1, 0, 0]), "cable_t5");
        let source = CUTTER.offset([2, 0, 0]);
        site.put(source, "creative_source");
        let factory = &mut site.state.industry.shop.factory;
        factory.set_creative_tier(source, 5).unwrap();
        site.put(LASER, "gas_laser:east");
        site.put(MIRROR, "mirror_gas:south");
        site
    }

    fn reason(&self) -> u8 {
        self.state.machine_window(CUTTER, 0).unwrap().reason
    }

    fn item(&self, key: &str) -> u32 {
        self.state.industry.items().id(key).unwrap().0
    }

    /// 放 16 张钢板跑一批，返回出来的钢齿轮和回炉料。
    fn batch(&mut self) -> (u32, u32) {
        let (plate, gear, scrap) = (
            self.item("plate_steel"),
            self.item("gear_steel"),
            self.item("gating_scrap"),
        );
        let take = |s: &Self, id| {
            s.state
                .industry
                .shop
                .read_machine(CUTTER, |m| m.output.count(id))
                .unwrap()
        };
        let before = (take(self, gear), take(self, scrap));
        self.state
            .industry
            .with_machine(CUTTER, |m| ItemIo::insert(m, plate, 16))
            .unwrap();
        self.state.advance(60_000).unwrap();
        (take(self, gear) - before.0, take(self, scrap) - before.1)
    }
}

#[test]
fn the_cutter_runs_only_under_a_beam_and_loses_precision_to_vibration() {
    let mut site = Site::lay_out();
    assert_eq!(site.batch(), (8, 0));
    // 镜子拆了光就直着过去。
    site.cut(MIRROR);
    assert_eq!(site.reason(), 32);
    assert_eq!(site.batch(), (0, 0));
    // 别的波段的镜子把光挡住。
    site.put(MIRROR, "mirror_diode:south");
    assert_eq!(site.reason(), 32);
    site.put(MIRROR, "mirror_gas:south");
    // 装回来，没开工的那批接着做。
    site.state.advance(60_000).unwrap();
    // 破碎机挨着切割台：八件里坏一件。
    site.put(CRUSHER, "crusher");
    assert_eq!(site.state.beam_quality(CUTTER), Some(85));
    assert_eq!(site.batch(), (7, 1));
    site.put(CUTTER.offset([0, -1, 0]), "isolation_pad");
    assert_eq!(site.batch(), (8, 0));
}

#[test]
fn a_wall_in_the_beam_stops_the_station_and_the_save_remembers() {
    let mut site = Site::lay_out();
    let wall = MIRROR.offset([0, 0, 2]);
    site.put(wall, "iron_block");
    assert_eq!(site.reason(), 32);
    site.cut(wall);
    assert_eq!(site.state.beam_quality(CUTTER), Some(100));
    let mut store = Mem::default();
    assert!(site.state.save_domains(&mut store).is_empty());
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut back, now) =
        FactoryState::open_restored(&site.reg, items, &recipes, 1, &mut store).unwrap();
    back.align(now, &mut store).unwrap();
    assert_eq!(back.beam_quality(CUTTER), Some(100));
}
