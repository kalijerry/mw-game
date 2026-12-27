//! 燃料电池：电解出来的氢和氧送回来发电，排出水（单机与服务端共用 `FactoryState`）。
//!
//! 手算：4 毫升氢加 1 毫升氧是一份，化学能 400 毫单位，出水 5 毫升。一代单元效率 50%，一份发 200。
//! 一个单元最多 90 单位/秒，每拍（0.1 秒）9000 毫单位即 45 份。进了电网缓冲才烧，所以按气罐里的量算：
//! 800 毫升氢加 200 毫升氧正好 200 份，一共 40000 毫单位、1000 毫升水。二代单元效率 65%，发 52000。
//! 电解这 1000 毫升水耗电 80000 毫单位，发回来一定亏。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_mod_powerplant::{PlantPart, PlantStatus, Stall};
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

const O: BlockPos = BlockPos::new(8, 6, 1);
const POWER: [i32; 3] = [0, 0, 2];
const HYDROGEN: [i32; 3] = [-1, 0, 2];
const OXYGEN: [i32; 3] = [1, 0, 2];
const WATER: [i32; 3] = [0, 1, 2];

fn at(d: [i32; 3]) -> BlockPos {
    O.offset(d)
}

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

impl Site {
    fn open(store: Option<&mut DirStore>, world: World) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, store).unwrap();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
        }
    }

    fn new() -> Self {
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        Self::open(None, world)
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        assert!(self
            .state
            .on_events(&self.world, &events, &mut self.chests)
            .is_empty());
    }

    fn put(&mut self, d: [i32; 3], name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(at(d), id);
    }

    fn cell(&mut self, stack: Option<&str>, port: &str) {
        for x in -1..=1 {
            for y in 0..=1 {
                for z in 0..=2 {
                    self.put([x, y, z], "shell_t3");
                }
            }
        }
        if let Some(stack) = stack {
            self.put([0, 0, 1], stack);
        }
        self.put([0, 0, 0], "fuel_cell_controller_t3");
        self.put(POWER, port);
        self.put(HYDROGEN, "port_fluid_in_t1");
        self.put(OXYGEN, "port_fluid_in_t1");
        self.put(WATER, "port_fluid_out_t1");
        self.flush();
        assert_eq!(self.state.powerplants.count(), 1);
        // 第一次推进才接上口、开容量。
        self.state.advance(100).unwrap();
    }

    fn fill(&mut self, d: [i32; 3], fluid: &str, ml: u32) {
        let id = self.state.industry.shop.fluid_id(fluid).unwrap();
        self.state
            .industry
            .with_machine(at(d), |m| {
                m.tanks_in[0].write().unwrap().fill(id, ml).unwrap()
            })
            .unwrap();
    }

    fn gas(&mut self) {
        self.fill(HYDROGEN, "hydrogen", 800);
        self.fill(OXYGEN, "oxygen", 200);
    }

    fn tank(&self, d: [i32; 3]) -> u32 {
        let read = |m: &mw_machine::Machine| {
            m.tanks_in
                .iter()
                .chain(&m.tanks_out)
                .filter_map(|t| t.read().unwrap().contents())
                .map(|(_, n)| n)
                .sum()
        };
        self.state.industry.read_machine(at(d), read).unwrap()
    }

    fn run(&mut self, step_ms: u64, ms: u64) {
        for _ in 0..ms / step_ms {
            self.state.advance(step_ms).unwrap();
        }
    }

    fn status(&self) -> PlantStatus {
        self.state.powerplants.status(at([0, 0, 0])).unwrap()
    }

    fn buffered(&self) -> u64 {
        let grid = self.state.industry.shop.factory.plant.grid();
        (0..grid.spec().sources.len()).map(|i| grid.fuel(i)).sum()
    }
}

#[test]
fn the_gas_from_electrolysis_makes_the_hand_computed_power_at_any_step() {
    for (stack, port, mu) in [
        ("fuel_cell_stack_t3", "port_energy_t3", 40_000),
        ("fuel_cell_stack_t4", "port_energy_t4", 52_000),
    ] {
        for step in [50, 1_000] {
            let mut s = Site::new();
            s.cell(Some(stack), port);
            s.gas();
            s.run(step, 5_000);
            assert_eq!(s.buffered(), mu, "{stack} 步长 {step}");
            assert_eq!(s.tank(HYDROGEN) + s.tank(OXYGEN), 0);
            assert_eq!(s.tank(WATER), 1_000);
        }
    }
}

#[test]
fn it_says_what_is_missing() {
    let mut s = Site::new();
    s.cell(None, "port_energy_t3");
    assert_eq!(
        s.status(),
        PlantStatus::Idle(Some(Stall::MissingPart(PlantPart::CellStack)))
    );
    s.put([0, 0, 1], "fuel_cell_stack_t3");
    s.flush();
    s.state.advance(100).unwrap();
    assert_eq!(s.status(), PlantStatus::Idle(Some(Stall::NoFuel)));
    s.fill(HYDROGEN, "hydrogen", 800);
    s.run(100, 1_000);
    assert_eq!((s.buffered(), s.tank(HYDROGEN)), (0, 800), "没有氧不烧氢");
}

#[test]
fn a_reloaded_cell_carries_on() {
    let dir = std::env::temp_dir().join(format!("mw-fuel-cell-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Site::new();
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    s.cell(Some("fuel_cell_stack_t3"), "port_energy_t3");
    s.gas();
    // 两拍烧掉 90 份。
    s.run(100, 200);
    assert_eq!(s.buffered(), 18_000);
    store.begin_batch();
    assert!(s.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let now = 300;
    let mut back = Site::open(Some(&mut store), World::new());
    back.world = s.world;
    back.state.align(now, &mut store).unwrap();
    let events = [WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))];
    back.state.on_events(&back.world, &events, &mut back.chests);
    assert_eq!(back.state.powerplants.count(), 1);
    back.run(100, 5_000);
    assert_eq!(back.buffered(), 40_000);
    assert_eq!(back.tank(WATER), 1_000);
    let _ = std::fs::remove_dir_all(&dir);
}
