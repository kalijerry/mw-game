//! 致密核多步链在工厂宿主里走通：普通粉分级、去氧，装套压坯，烧成三种取向的核；
//! 再比摆法好坏，核对裂坯收回的粉、存读档和推进步长。

use mw_factory_host::dense_works::*;
use mw_factory_host::FactoryState;
use mw_machine::Machine as Tray;
use mw_mod_logistics::site::Containers;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

mod layouts;
mod supply;

/// 压机、烧结炉；电从上面来，炉子的冷却水从 -x 来。
const PRESS_AT: BlockPos = BlockPos::new(20, 12, 4);
const FURNACE_AT: BlockPos = BlockPos::new(30, 12, 4);
const TOWER_AT: BlockPos = BlockPos::new(24, 12, 4);

struct Shop {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

impl Shop {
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

    /// 一台压机配一座去应力炉，一台接好凉水的烧结炉，都通了电。
    fn new() -> Self {
        let mut shop = Self::open(None);
        shop.put(PRESS_AT, "dense_press");
        shop.put(PRESS_AT.offset([1, 0, 0]), "relief_oven");
        shop.put(FURNACE_AT, "constraint_furnace");
        shop.creative(TOWER_AT, "cooling_tower_wet_t4");
        for x in 1..=5 {
            shop.put(TOWER_AT.offset([x, 0, 0]), "cooling_water_main");
        }
        for at in [PRESS_AT, FURNACE_AT] {
            shop.put(at.offset([0, 1, 0]), "cable_t7");
        }
        shop.flush();
        shop.power(5, 5_000);
        shop.water();
        shop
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

    fn with<R>(&mut self, at: BlockPos, f: impl FnOnce(&mut Tray) -> R) -> R {
        self.state.industry.with_machine(at, f).unwrap()
    }

    fn item(&self, key: &str) -> u32 {
        let id = self.state.industry.items().id(key);
        id.unwrap_or_else(|| panic!("没有 {key}")).0
    }

    fn stock(&mut self, at: BlockPos, key: &str, n: u32) {
        let item = self.item(key);
        assert_eq!(self.with(at, |tray| tray.input.insert(item, n)), n, "{key}");
    }

    /// 出料口里的全部 `key` 搬走，返回件数。
    fn take(&mut self, at: BlockPos, key: &str) -> u32 {
        let item = self.item(key);
        self.with(at, |tray| {
            let n = tray.output.count(item);
            tray.output.extract(item, n)
        })
    }

    fn read(&self, at: BlockPos) -> DenseReading {
        self.state.dense_works.reading(at).expect("没认出设备")
    }

    fn press(&mut self, at: BlockPos, key: &str) {
        self.state.press_site(at, key).unwrap();
    }

    fn run(&mut self, ms: u64, step: u64) {
        for _ in 0..ms / step {
            self.state.advance(step).unwrap();
            self.water();
        }
    }

    /// 走到 `at` 的出料口有 `key` 为止，返回走了几秒。
    fn until(&mut self, at: BlockPos, key: &str, limit: u64) -> u64 {
        let item = self.item(key);
        for second in 0..limit {
            if self.with(at, |tray| tray.output.count(item)) > 0 {
                return second;
            }
            self.run(1_000, 1_000);
        }
        panic!("{limit} 秒还没出 {key}：{:?}", self.read(at));
    }

    /// 一个坯的净粉和粉套。
    fn charge(&mut self, material: &str, n: u32) {
        self.stock(PRESS_AT, &format!("clean_{material}"), n);
        self.stock(PRESS_AT, "powder_sleeve", 1);
    }

    /// 把压好的坯搬进烧结炉。
    fn carry(&mut self, material: &str) {
        let blank = format!("dense_blank_{material}");
        assert_eq!(self.take(PRESS_AT, &blank), 1);
        self.stock(FURNACE_AT, &blank, 1);
    }
}

fn chunks() -> impl Iterator<Item = ChunkPos> {
    (0..=2).map(|x| ChunkPos::new(x, 0, 0))
}

/// 从普通铁粉、铜粉做到批量钻机：分级、去氧、压制、烧成承重向，再装配。
#[test]
fn ordinary_powder_becomes_a_bulk_drill() {
    let mut shop = Shop::new();
    let sorter = BlockPos::new(2, 12, 4);
    let furnace = BlockPos::new(6, 12, 4);
    let bench = BlockPos::new(10, 12, 4);
    shop.creative(sorter, "centrifuge_t4");
    shop.wired(furnace, "annealing_furnace", 3);
    shop.creative(bench, "assembler_t4");
    shop.flush();
    shop.press(FURNACE_AT, "dense_aim:1");
    for (i, metal) in ["iron", "copper"].into_iter().enumerate() {
        let ordinary = format!("{metal}_dust");
        let (fine, clean) = (format!("superfine_{metal}"), format!("clean_{metal}"));
        // 1000 份净粉：分级 36 批（每批 32 份出 28 份）。
        let (mut sorted, mut ready, mut coarse) = (0, 0, 0);
        for _ in 0..36 {
            shop.fill(sorter, "nitrogen");
            shop.stock(sorter, &ordinary, 32);
            shop.until_plain(sorter, &fine);
            sorted += shop.take(sorter, &fine);
            coarse += shop.take(sorter, &format!("fines_{metal}"));
        }
        assert_eq!((sorted, coarse), (1_008, 144), "粗粉一份不少");
        while ready < 1_000 {
            shop.fill(furnace, "hydrogen");
            shop.stock(furnace, &fine, 28);
            shop.until_plain(furnace, &clean);
            ready += shop.take(furnace, &clean);
        }
        if i > 0 {
            shop.press(PRESS_AT, "dense_material:1");
        }
        shop.charge(metal, 1_000);
        shop.until(PRESS_AT, &format!("dense_blank_{metal}"), 600);
        shop.carry(metal);
        let core = format!("bearing_core_{metal}");
        shop.until(FURNACE_AT, &core, 600);
        assert_eq!(shop.take(FURNACE_AT, &core), 1);
        assert_eq!(shop.take(FURNACE_AT, "powder_sleeve_hot"), 1);
        shop.stock(bench, &core, 1);
    }
    let drill = shop.item("bulk_drill_t1");
    let industry = &mut shop.state.industry;
    let wanted = industry
        .shop
        .recipes_at(bench)
        .into_iter()
        .find(|r| r.outputs.first().is_some_and(|&(i, _)| i == drill));
    industry
        .set_machine_recipe(bench, Some(wanted.unwrap().id))
        .unwrap();
    shop.until_plain(bench, "bulk_drill_t1");
    let done = shop.state.dense_works.take_done();
    assert_eq!((done.pressed, done.cores), ([2, 0], [0, 2, 0]));
    assert_eq!((done.clean, done.cracked), (2, 0));
}

impl Shop {
    fn until_plain(&mut self, at: BlockPos, key: &str) {
        let item = self.item(key);
        for _ in 0..400 {
            if self.with(at, |tray| tray.output.count(item)) > 0 {
                return;
            }
            self.run(1_000, 1_000);
        }
        panic!("没出 {key}");
    }
}

#[test]
fn a_cracked_blank_gives_back_most_of_its_powder() {
    let mut shop = Shop::new();
    shop.press(PRESS_AT, "dense_relief");
    shop.charge("iron", 1_000);
    shop.until(PRESS_AT, "iron_dust", 600);
    assert_eq!(shop.take(PRESS_AT, "iron_dust"), 800);
    assert_eq!(shop.take(PRESS_AT, "powder_sleeve"), 1);
    assert_eq!(shop.take(PRESS_AT, "dense_blank_iron"), 0);
    assert_eq!(shop.state.dense_works.take_done().cracked, 1);
}

/// 不买提纯设备也做得出来，只是费两倍半的粉。
#[test]
fn ordinary_powder_works_at_a_higher_price() {
    let mut shop = Shop::new();
    shop.press(PRESS_AT, "dense_powder");
    shop.stock(PRESS_AT, "powder_sleeve", 1);
    shop.stock(PRESS_AT, "iron_dust", 2_499);
    shop.run(5_000, 1_000);
    assert_eq!(shop.read(PRESS_AT).wait, Some(Wait::Powder));
    shop.stock(PRESS_AT, "iron_dust", 1);
    shop.until(PRESS_AT, "dense_blank_iron", 600);
    shop.carry("iron");
    shop.until(FURNACE_AT, "dense_core_iron", 600);
}

#[test]
fn saving_midway_and_step_size_change_nothing() {
    let end = |shop: &Shop| (shop.read(PRESS_AT), shop.read(FURNACE_AT));
    let start = || {
        let mut shop = Shop::new();
        for _ in 0..4 {
            shop.charge("iron", 1_000);
            shop.stock(FURNACE_AT, "dense_blank_zinc", 1);
        }
        shop
    };
    let (mut fine, mut coarse) = (start(), start());
    fine.run(400_000, 50);
    coarse.run(400_000, 10_000);
    assert_eq!(end(&fine), end(&coarse));
    assert_eq!(coarse.read(PRESS_AT).made, 1);
    assert!(coarse.read(PRESS_AT).work.unwrap().job.is_some());

    let dir = std::env::temp_dir().join(format!("mw-dense-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = DirStore::create(&dir, &coarse.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(coarse.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let mut back = Shop::open(Some(&mut store));
    let now = coarse.state.industry.now_ms();
    back.world = std::mem::replace(&mut coarse.world, World::new());
    back.state.align(now, &mut store).unwrap();
    let seen: Vec<_> = chunks().map(WorldEvent::ChunkLoaded).collect();
    back.state.on_events(&back.world, &seen, &mut back.chests);
    back.power(5, 5_000);
    for shop in [&mut back, &mut coarse] {
        shop.run(900_000, 1_000);
    }
    assert_eq!(end(&back), end(&coarse));
    assert_eq!(back.read(PRESS_AT).made, 4);
    let _ = std::fs::remove_dir_all(&dir);
}
