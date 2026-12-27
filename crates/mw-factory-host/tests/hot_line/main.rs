//! 重核热线在工厂宿主里走通：束流打靶、分离、稳定化出成品；管道长短、束流、电网档位、出料口和存读档。

use mw_decay::{Nuclide, Run};
use mw_factory_host::FactoryState;
use mw_machine::{Machine, SiteKind, SiteSpec};
use mw_mod_decay::{HotReading, HotWait};
use mw_mod_logistics::site::Containers;
use mw_power::SourceKind;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

mod layouts;

/// 靶站；束线从它的 +z 方向过来，热线往 -x 方向铺。
const TARGET: BlockPos = BlockPos::new(30, 4, 2);
const FEED: BlockPos = BlockPos::new(31, 5, 2);
/// 二十个加速腔正好二百兆电子伏，每三个加一块聚焦磁铁。
const CAVITIES: i32 = 20;

struct Hot {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
    splitter: BlockPos,
    fixer: BlockPos,
}

impl Hot {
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
        let (splitter, fixer) = (TARGET, TARGET);
        Self {
            reg,
            world,
            state,
            chests,
            splitter,
            fixer,
        }
    }

    /// 靶站、分离室、稳定化装置排成一行，后两台之间隔 `gap` 段转移管；电和束流都接好。
    fn row(gap: i32, tube: &str) -> Self {
        let mut hot = Self::open(None);
        hot.put(TARGET, "heavy_target_station");
        hot.put(TARGET.offset([-1, 0, 0]), "transfer_tube");
        hot.splitter = TARGET.offset([-2, 0, 0]);
        hot.put(hot.splitter, "nuclide_splitter");
        for i in 1..=gap {
            hot.put(hot.splitter.offset([-i, 0, 0]), tube);
        }
        hot.fixer = hot.splitter.offset([-gap - 1, 0, 0]);
        hot.put(hot.fixer, "nuclide_fixer");
        for x in hot.fixer.x..=TARGET.x {
            hot.put(BlockPos::new(x, 5, 2), "cable_t7");
        }
        hot.beam_line();
        hot.power(6, 5_000);
        hot.flush();
        hot
    }

    fn beam_line(&mut self) {
        let mut z = TARGET.z;
        for n in 1..=CAVITIES {
            z += 1;
            self.put(BlockPos::new(TARGET.x, 4, z), "beam_cavity");
            if n % 3 == 0 {
                z += 1;
                self.put(BlockPos::new(TARGET.x, 4, z), "beam_quad");
            }
        }
        for side in (TARGET.z + 1)..=z {
            let kind = ["plant_pump", "plant_power"][(side % 2) as usize];
            self.put(BlockPos::new(TARGET.x + 1, 4, side), kind);
        }
        self.put(BlockPos::new(TARGET.x, 4, z + 1), "beam_source_proton");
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

    fn machine<R>(&mut self, at: BlockPos, f: impl FnOnce(&mut Machine) -> R) -> R {
        self.state.industry.with_machine(at, f).unwrap()
    }

    fn item(&self, key: &str) -> u32 {
        let table = self.state.industry.items();
        table.id(key).unwrap().0
    }

    fn load(&mut self, at: BlockPos, key: &str, n: u32) {
        let id = self.item(key);
        assert_eq!(self.machine(at, |dev| dev.input.insert(id, n)), n, "{key}");
    }

    /// 放 `n` 块靶和同样多的轻离子、中子源。
    fn stock(&mut self, target: &str, n: u32) {
        self.load(TARGET, target, n);
        self.load(TARGET, "light_ion_ampoule", n);
        self.load(self.fixer, "neutron_capsule", n);
    }

    fn made(&mut self, at: BlockPos, key: &str) -> u32 {
        let id = self.item(key);
        self.machine(at, |dev| dev.output.count(id))
    }

    fn island(&mut self) -> u32 {
        self.made(self.fixer, "island_nuclide")
    }

    fn read(&self, at: BlockPos) -> HotReading {
        self.state.hot_line_view(at).unwrap()
    }

    fn run(&mut self, ms: u64, step: u64) {
        for _ in 0..ms / step {
            self.state.advance(step).unwrap();
        }
    }
}

fn chunks() -> impl Iterator<Item = ChunkPos> {
    (0..2).flat_map(|x| (0..3).map(move |z| ChunkPos::new(x, 0, z)))
}

#[test]
fn a_shot_target_ends_as_island_nuclide() {
    let mut hot = Hot::row(1, "transfer_tube");
    assert!(hot.read(TARGET).beam, "{:?}", hot.read(TARGET));
    hot.stock("heavy_target_thin", 4);
    hot.run(120_000, 1_000);
    assert!(hot.island() > 0, "{:?}", hot.read(hot.fixer));
    assert_eq!(hot.made(TARGET, "heavy_target_spent"), 4);
    assert_eq!(hot.read(TARGET).wait, Some(HotWait::Target));
    let done = hot.state.hot_line.take_milestones();
    assert_eq!((done.shots, done.splits, done.fixed), (4, 4, 4));
    assert_eq!(done.thick, 0);
}

#[test]
fn the_step_size_does_not_change_the_result() {
    let at = |step| {
        let mut hot = Hot::row(3, "transfer_tube");
        hot.stock("heavy_target_thin", 3);
        hot.run(96_000, step);
        let cells = [TARGET, hot.splitter, hot.fixer].map(|p| hot.read(p).cell);
        (cells, hot.island())
    };
    let whole = at(1_000);
    for step in [50, 750, 48_000] {
        assert_eq!(at(step), whole, "每次推进 {step} 毫秒");
    }
}

#[test]
fn buttons_change_the_run_and_the_pick() {
    let mut hot = Hot::row(1, "transfer_tube");
    let splitter = hot.splitter;
    assert!(hot.state.press_endgame(TARGET, "hot_run:2"));
    assert!(!hot.state.press_endgame(TARGET, "hot_run:2"), "没变");
    assert!(!hot.state.press_endgame(TARGET, "hot_pick:1"), "靶站不分离");
    assert!(hot.state.press_endgame(splitter, "hot_pick:2"));
    assert!(!hot.state.press_endgame(splitter, "hot_pick:9"));
    assert_eq!(hot.read(TARGET).cell.run, Run::Long);
    assert_eq!(hot.read(splitter).cell.pick, Nuclide::Near);
}

#[test]
fn a_line_at_work_survives_save_and_load() {
    let dir = std::env::temp_dir().join(format!("mw-hot-line-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut hot = Hot::row(3, "transfer_tube");
    hot.stock("heavy_target_thin", 3);
    hot.run(20_000, 1_000);
    let mut store = DirStore::create(&dir, &hot.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(hot.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let ends = [TARGET, hot.splitter, hot.fixer];
    let before = ends.map(|p| hot.read(p).cell);

    let mut back = Hot::open(Some(&mut store));
    (back.splitter, back.fixer) = (hot.splitter, hot.fixer);
    let now = hot.state.industry.now_ms();
    back.world = std::mem::replace(&mut hot.world, World::new());
    back.state.align(now, &mut store).unwrap();
    let seen: Vec<_> = chunks().map(WorldEvent::ChunkLoaded).collect();
    back.state.on_events(&back.world, &seen, &mut back.chests);
    assert_eq!(ends.map(|p| back.read(p).cell), before);
    assert!(back.read(TARGET).beam, "读档后束流还通");
    back.power(6, 5_000);
    back.run(100_000, 1_000);
    hot.run(100_000, 1_000);
    assert_eq!(back.island(), hot.island());
    assert!(back.island() > 0);
    let _ = std::fs::remove_dir_all(&dir);
}
