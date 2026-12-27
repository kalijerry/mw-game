//! 量子机在工厂宿主里走通：搭塔、接电、接冷水，算出配比卡、航线、排产和算力；
//! 再比摆法好坏，核对存读档和推进步长。

use mw_content::chem_fluid_id;
use mw_factory_host::FactoryState;
use mw_machine::{Machine as Tray, SiteKind, SiteSpec};
use mw_mod_logistics::site::Containers;
use mw_mod_quantum::{Block, Distance, QuantumReading, Task};
use mw_power::SourceKind;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

mod layouts;

/// 控制柜；下面依次是制冷级和芯片座，冷水从 -x 来，电从上面来。
const CABINET: BlockPos = BlockPos::new(20, 12, 4);
const FEED: BlockPos = BlockPos::new(20, 14, 4);

struct Lab {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

impl Lab {
    fn open(store: Option<&mut DirStore>) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let groups = mw_content::shard_items::ENDGAME_GROUPS;
        mw_content::shard_extra::register_extra_blocks(&mut reg, groups).unwrap();
        let (items, recipes) = mw_content::endgame_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, store).unwrap();
        let mut world = World::new();
        for at in chunks() {
            world.insert_chunk(at, Chunk::filled(AIR));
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

    /// 一座四级塔、两个芯片座，冷水和电都接好，还没装东西。
    fn tower(cabinet: &str, stages: i32) -> Self {
        let mut lab = Self::open(None);
        lab.put(CABINET, cabinet);
        for n in 1..=stages {
            lab.put(CABINET.offset([0, -n, 0]), "dilution_stage");
        }
        for n in 1..=2 {
            lab.put(CABINET.offset([0, -stages - n, 0]), "chip_mount");
        }
        lab.put(CABINET.offset([0, 1, 0]), "cable_t7");
        lab.cold_water();
        lab.power(6, 5_000);
        lab.flush();
        lab
    }

    /// 凉水塔给机组排热，机组经保温冷管把冷水送到控制柜旁。
    fn cold_water(&mut self) {
        let at = |x: i32, y: i32, z: i32| BlockPos::new(x.into(), y.into(), z.into());
        for (x, name) in [(0, "cooling_tower_wet_t4"), (2, "chiller_water_t4")] {
            self.put(at(x, 11, 4), "cable_t4");
            self.put(at(x, 11, 3), "creative_source");
            self.put(at(x, 12, 4), name);
        }
        for x in 0..=2 {
            self.put(at(x, 13, 4), "cooling_water_pipe");
        }
        for x in 2..=20 {
            self.put(at(x, 12, 5), "cold_pipe_lagged");
        }
        self.flush();
        self.water();
    }

    /// 凉水塔的水会蒸发、废水会积满：补满一头，倒空另一头。
    fn water(&mut self) {
        let water = chem_fluid_id("soft_water").unwrap();
        self.machine(BlockPos::new(0, 12, 4), |m| {
            let mut tank = m.tanks_in[0].write().unwrap();
            let short = 4_000 - tank.amount();
            if short > 0 {
                tank.fill(water, short).unwrap();
            }
            let mut waste = m.tanks_out[0].write().unwrap();
            let all = waste.amount();
            waste.drain(all);
        });
    }

    /// 通用机装满：四对芯片、四束复用线、四瓶氦三。
    fn general() -> Self {
        let mut lab = Self::tower("quantum_cabinet", 4);
        lab.stock("qubit_pair", 4);
        lab.stock("control_harness_mux", 4);
        lab.stock("helium3_charge", 4);
        lab
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}"));
        self.world
            .set_block(pos, id.unwrap_or_else(|| panic!("没有 {name}")));
    }

    fn power(&mut self, tier: u8, output: u64) {
        let kind = SiteKind::Source {
            kind: SourceKind::Free,
            max_output: output,
        };
        let spec = SiteSpec {
            tier,
            width: 1,
            priority: 0,
            kind,
        };
        let f = &mut self.state.industry.shop.factory;
        f.set_site_terminals_for("test", &[(FEED, spec)]);
        let i = f.power.site_source(FEED).expect("电源没接上");
        f.plant.grid_mut().set_free_output(i, output);
    }

    fn machine<R>(&mut self, at: BlockPos, f: impl FnOnce(&mut Tray) -> R) -> R {
        self.state.industry.with_machine(at, f).unwrap()
    }

    fn item(&self, key: &str) -> u32 {
        let id = self.state.industry.items().id(key);
        id.unwrap_or_else(|| panic!("没有 {key}")).0
    }

    fn stock(&mut self, key: &str, n: u32) {
        let item = self.item(key);
        assert_eq!(self.machine(CABINET, |m| m.input.insert(item, n)), n);
    }

    fn held(&mut self, key: &str) -> u32 {
        let item = self.item(key);
        self.machine(CABINET, |m| m.input.count(item))
    }

    fn cards(&mut self) -> u32 {
        let item = self.item("ratio_card");
        self.machine(CABINET, |m| m.output.count(item))
    }

    fn read(&self) -> QuantumReading {
        self.state.quantum_view(CABINET).expect("没认出控制柜")
    }

    fn press(&mut self, key: &str) {
        self.state.press_site(CABINET, key).unwrap();
    }

    fn run(&mut self, ms: u64, step: u64) {
        for _ in 0..ms / step {
            self.state.advance(step).unwrap();
            self.water();
        }
    }

    /// 走到算完 `n` 道，返回走了几秒。
    fn until(&mut self, n: u64, limit: u64) -> u64 {
        for second in 0..limit {
            if self.read().runner.made >= n {
                return second;
            }
            self.run(1_000, 1_000);
        }
        panic!("{limit} 秒还没算完：{:?}", self.read());
    }
}

fn chunks() -> impl Iterator<Item = ChunkPos> {
    (0..=2).map(|x| ChunkPos::new(x, 0, 0))
}

#[test]
fn a_ratio_problem_eats_one_tape_and_gives_four_cards() {
    let mut lab = Lab::general();
    lab.stock("problem_tape", 2);
    lab.until(1, 1_000);
    assert_eq!(lab.held("problem_tape"), 1, "一道题一盘题带");
    lab.until(2, 1_000);
    lab.run(5_000, 1_000);
    assert_eq!(lab.cards(), 8);
    let gear = ["qubit_pair", "control_harness_mux", "helium3_charge"];
    assert_eq!(gear.map(|k| lab.held(k)), [4, 4, 4], "装上的东西不消耗");
    assert_eq!(lab.read().wait, Some(Block::Tape));
    let done = lab.state.quantum.take_done();
    assert_eq!((done.tasks, done.calibrated), ([2, 0, 0, 0], 1));
}

#[test]
fn a_route_lasts_half_an_hour_and_a_schedule_is_its_own_clock() {
    let mut lab = Lab::general();
    lab.press("quantum_distance:1");
    lab.press("quantum_task:1");
    lab.stock("problem_tape", 1);
    assert!(!lab.state.routed());
    lab.until(1, 5_000);
    assert!(lab.state.routed() && !lab.state.scheduled());
    lab.run(1_790_000, 10_000);
    assert!(lab.state.routed());
    lab.run(20_000, 10_000);
    assert!(!lab.state.routed());
    lab.press("quantum_task:2");
    lab.stock("problem_tape", 1);
    lab.until(2, 5_000);
    assert!(lab.state.scheduled() && !lab.state.routed());
}

#[test]
fn a_topic_needs_a_large_distance() {
    let mut lab = Lab::general();
    lab.press("quantum_task:3");
    lab.stock("problem_tape", 1);
    lab.run(5_000, 1_000);
    assert_eq!(lab.read().wait, Some(Block::TooLong), "{:?}", lab.read());
    lab.press("quantum_distance:2");
    assert_eq!(lab.read().runner.distance, Distance::Seven);
    lab.until(1, 5_000);
    // 没装研究系统时算力作废，这里只看题算完了。
    assert_eq!(lab.state.quantum.take_done().tasks, [0, 0, 0, 1]);
}

#[test]
fn a_solver_runs_on_odd_chips_and_keeps_to_one_kind_of_problem() {
    let mut lab = Lab::tower("quantum_annealer", 2);
    lab.press("quantum_task:2");
    lab.stock("qubit_odd", 4);
    lab.stock("helium3_charge", 2);
    lab.stock("problem_tape", 1);
    assert!(lab.state.press_site(CABINET, "quantum_task:3").is_err());
    lab.power(6, 600);
    lab.until(1, 5_000);
    assert!(lab.state.scheduled());
    assert!(lab.state.press_site(CABINET, "quantum_task:0").is_err());
    let done = lab.state.quantum.take_done();
    assert_eq!((done.tasks, done.special), ([0, 0, 1, 0], 1));
    assert_eq!(done.whole, 0, "专用机不算一段算完");
    assert_eq!(lab.read().runner.task, Task::Schedule);
}

#[test]
fn saving_midway_and_step_size_change_nothing() {
    let end = |lab: &mut Lab| {
        let view = lab.read();
        (view.runner, view.route_left, lab.cards())
    };
    let start = || {
        let mut lab = Lab::general();
        lab.stock("problem_tape", 5);
        lab
    };
    let (mut fine, mut coarse) = (start(), start());
    fine.run(400_000, 50);
    coarse.run(400_000, 10_000);
    assert_eq!(end(&mut fine), end(&mut coarse));

    let dir = std::env::temp_dir().join(format!("mw-quantum-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = DirStore::create(&dir, &coarse.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(coarse.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let mut back = Lab::open(Some(&mut store));
    let now = coarse.state.industry.now_ms();
    back.world = std::mem::replace(&mut coarse.world, World::new());
    back.state.align(now, &mut store).unwrap();
    let seen: Vec<_> = chunks().map(WorldEvent::ChunkLoaded).collect();
    back.state.on_events(&back.world, &seen, &mut back.chests);
    assert_eq!(end(&mut back), end(&mut coarse));
    back.power(6, 5_000);
    for lab in [&mut back, &mut coarse] {
        lab.run(300_000, 1_000);
    }
    assert_eq!(end(&mut back), end(&mut coarse));
    let _ = std::fs::remove_dir_all(&dir);
}
