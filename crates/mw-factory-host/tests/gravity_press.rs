//! 引力压机在工厂宿主里走通：锚桩成对才有约束，断电先累积应变再退料停机，存读档接着压。
//!
//! 期望值按规则手算：一级 10 段、每段 3 秒，一批 30 秒；没有缓冲器时断场 3 秒失稳，泄压 30 秒。

use mw_factory_host::FactoryState;
use mw_machine::{Machine, SiteKind, SiteSpec};
use mw_mod_endgame_site::{
    Grade, GravityReading, GravityWait, Phase, GRAVITY_CHARGES, GRAVITY_RINGS,
};
use mw_mod_logistics::site::Containers;
use mw_power::SourceKind;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

const O: BlockPos = BlockPos::new(8, 4, 8);
const CABLE: BlockPos = BlockPos::new(8, 5, 8);
const SOURCE: BlockPos = BlockPos::new(8, 6, 8);
/// 四对锚桩，写法与规则里的顺序一致。
const PAIRS: [[[i32; 3]; 2]; 4] = [
    [[2, 0, 0], [-2, 0, 0]],
    [[0, 0, 2], [0, 0, -2]],
    [[2, 0, 2], [-2, 0, -2]],
    [[2, 0, -2], [-2, 0, 2]],
];

struct Rig {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

impl Rig {
    fn open(store: Option<&mut DirStore>) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        mw_content::shard_extra::register_extra_blocks(
            &mut reg,
            mw_content::shard_items::ENDGAME_GROUPS,
        )
        .unwrap();
        let (items, recipes) = mw_content::endgame_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, store).unwrap();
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

    /// 接好五档电的压机，四周前 `pairs` 对放一档锚桩。
    fn with_pairs(pairs: usize) -> Self {
        let mut r = Self::open(None);
        r.put(O, "gravity_press");
        r.put(CABLE, "cable_t5");
        for at in PAIRS[..pairs].iter().flatten() {
            r.put(O.offset(*at), "gravity_anchor");
        }
        r.power(2_000);
        r.flush();
        r
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(pos, id);
    }

    fn power(&mut self, output: u64) {
        let spec = SiteSpec {
            tier: 5,
            width: 1,
            priority: 0,
            kind: SiteKind::Source {
                kind: SourceKind::Free,
                max_output: 2_000,
            },
        };
        let f = &mut self.state.industry.shop.factory;
        f.set_site_terminals_for("test", &[(SOURCE, spec)]);
        let i = f.power.site_source(SOURCE).expect("电源没接上");
        f.plant.grid_mut().set_free_output(i, output);
    }

    fn machine<R>(&mut self, f: impl FnOnce(&mut Machine) -> R) -> R {
        self.state.industry.with_machine(O, f).unwrap()
    }

    fn id(&self, key: &str) -> u32 {
        self.state.industry.items().id(key).unwrap().0
    }

    fn load(&mut self, key: &str, n: u32) {
        let id = self.id(key);
        assert_eq!(self.machine(|m| m.input.insert(id, n)), n, "{key}");
    }

    /// 放进一个环和 `batches` 批所选等级的料。
    fn charge(&mut self, grade: Grade, batches: u32) {
        let at = usize::from(grade.number() - 1);
        self.load(GRAVITY_RINGS[at], 1);
        for &(key, n) in GRAVITY_CHARGES[at].0 {
            self.load(key, n * batches);
        }
    }

    fn run(&mut self, ms: u64) {
        self.run_by(ms, 1_000);
    }

    fn run_by(&mut self, ms: u64, step: u64) {
        let mut left = ms;
        while left > 0 {
            let dt = left.min(step);
            self.state.advance(dt).unwrap();
            left -= dt;
        }
    }

    fn read(&self) -> GravityReading {
        self.state.gravity.reading(O).unwrap()
    }

    fn made(&mut self, key: &str) -> u32 {
        let id = self.id(key);
        self.machine(|m| m.output.count(id))
    }

    fn held(&mut self, key: &str) -> u32 {
        let id = self.id(key);
        self.machine(|m| m.input.count(id))
    }
}

#[test]
fn one_pair_of_anchors_presses_ash_into_grade_one() {
    let mut r = Rig::with_pairs(1);
    r.charge(Grade::One, 2);
    r.run(29_000);
    assert_eq!(r.made("degenerate_matter"), 0, "{:?}", r.read());
    assert_eq!(r.held("compressed_ash"), 4, "第一批的料已经进了压机");
    r.run(6_000);
    assert_eq!(r.made("degenerate_matter"), 1, "{:?}", r.read());
    r.run(35_000);
    assert_eq!(r.made("degenerate_matter"), 2, "{:?}", r.read());
    let end = r.read();
    assert_eq!(end.press.made, 2);
    assert_eq!(end.press.ring.unwrap().life, 6, "一批磨一点");
    assert_eq!(end.wait, Some(GravityWait::Items));
}

#[test]
fn the_result_does_not_depend_on_how_time_is_cut() {
    let at = |step: u64| {
        let mut r = Rig::with_pairs(1);
        r.charge(Grade::One, 3);
        r.run_by(40_000, step);
        r.power(0);
        r.run_by(9_000, step);
        r.power(2_000);
        r.run_by(48_000, step);
        (r.read().press, r.made("degenerate_matter"))
    };
    let whole = at(1_000);
    for step in [50, 730, 48_000] {
        assert_eq!(at(step), whole, "每次推进 {step} 毫秒");
    }
}

#[test]
fn higher_grades_need_more_pairs_and_crowding_weakens_the_field() {
    let mut r = Rig::with_pairs(2);
    assert!(r.state.press_endgame(O, "gravity_grade:2"));
    assert!(
        !r.state.press_endgame(O, "gravity_grade:2"),
        "没变就不算按下"
    );
    r.charge(Grade::Two, 1);
    r.run(3_000);
    let weak = GravityWait::Field { need: 3, have: 2 };
    assert_eq!(r.read().wait, Some(weak));

    // 单根锚桩不成对，补上另一根才算。
    r.put(O.offset(PAIRS[2][0]), "gravity_anchor");
    r.flush();
    assert_eq!(r.read().strength, 2);
    r.put(O.offset(PAIRS[2][1]), "gravity_anchor");
    r.flush();
    assert_eq!(r.read().strength, 3);

    // 旁边多一台压机减一，换两根致密锚桩补回来。
    r.put(O.offset([5, 0, 0]), "gravity_press");
    r.flush();
    assert_eq!((r.read().strength, r.read().neighbours), (2, 1));
    for at in PAIRS[0] {
        r.put(O.offset(at), "gravity_anchor_t2");
    }
    r.flush();
    assert_eq!(r.read().strength, 3);
    r.run(65_000);
    assert_eq!(r.made("degenerate_matter_t2"), 1, "{:?}", r.read());
}

#[test]
fn grade_three_takes_all_four_pairs() {
    let mut r = Rig::with_pairs(4);
    assert!(r.state.press_endgame(O, "gravity_grade:3"));
    r.charge(Grade::Three, 1);
    r.run(125_000);
    assert_eq!(r.made("degenerate_matter_t3"), 1, "{:?}", r.read());
}

#[test]
fn losing_power_returns_the_charge_and_three_collapses_wait_for_a_reset() {
    let mut r = Rig::with_pairs(1);
    r.charge(Grade::One, 1);
    r.load(GRAVITY_RINGS[0], 2);
    r.run(10_000);
    assert_eq!(r.held("compressed_ash"), 0);
    r.power(0);
    r.run(4_000);
    let hurt = r.read();
    assert!(
        matches!(hurt.press.phase, Phase::Venting { .. }),
        "{hurt:?}"
    );
    assert_eq!(r.held("compressed_ash"), 4, "料要全数退回");
    assert_eq!(hurt.press.ring.unwrap().life, 4, "失稳磨四点");

    // 每次泄压完开压不久又断电，第三次停下等人。
    for _ in 0..2 {
        r.power(2_000);
        r.run(35_000);
        assert!(matches!(r.read().press.phase, Phase::Pressing { .. }));
        r.power(0);
        r.run(4_000);
    }
    assert_eq!(r.read().press.phase, Phase::Halted);
    r.power(2_000);
    r.run(60_000);
    assert_eq!(r.read().press.phase, Phase::Halted, "不会自己重开");
    assert_eq!(r.held("compressed_ash"), 4);

    assert!(r.state.press_endgame(O, "gravity_reset"));
    assert!(!r.state.press_endgame(O, "gravity_reset"));
    r.run(35_000);
    assert_eq!(r.made("degenerate_matter"), 1, "{:?}", r.read());
}

#[test]
fn a_field_buffer_rides_through_a_short_outage() {
    let mut r = Rig::with_pairs(1);
    r.put(O.offset([0, -1, 0]), "field_buffer");
    r.flush();
    r.charge(Grade::One, 1);
    r.run(10_000);
    r.power(0);
    r.run(20_000);
    assert!(matches!(r.read().press.phase, Phase::Pressing { .. }));
    r.power(2_000);
    r.run(25_000);
    assert_eq!(r.made("degenerate_matter"), 1, "{:?}", r.read());
    assert_eq!(r.read().press.ring.unwrap().life, 7);
}

#[test]
fn a_half_pressed_batch_survives_save_and_load() {
    let dir = std::env::temp_dir().join(format!("mw-gravity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut r = Rig::with_pairs(1);
    r.charge(Grade::One, 1);
    r.run(20_000);
    let before = r.read().press;
    assert!(matches!(before.phase, Phase::Pressing { .. }));
    let mut store = DirStore::create(&dir, &r.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(r.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();

    let mut back = Rig::open(Some(&mut store));
    back.world = r.world;
    let now = r.state.industry.now_ms();
    back.state.align(now, &mut store).unwrap();
    let seen = [WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))];
    back.state.on_events(&back.world, &seen, &mut back.chests);
    assert_eq!(back.read().press, before);
    assert_eq!(back.read().strength, 1);
    back.power(2_000);
    back.run(15_000);
    assert_eq!(back.made("degenerate_matter"), 1, "{:?}", back.read());
    let _ = std::fs::remove_dir_all(&dir);
}

/// 每一级的环、料和产物都登记了，产物也都有去处。
#[test]
fn every_grade_has_a_ring_a_charge_and_a_use() {
    let (items, recipes) = mw_content::endgame_items().unwrap();
    for (ring, (inputs, made)) in GRAVITY_RINGS.iter().zip(GRAVITY_CHARGES) {
        let ring = items.id(ring).unwrap();
        assert!(!recipes.makers(ring).is_empty());
        assert!(inputs.iter().all(|(key, _)| items.id(key).is_some()));
        let made = items.id(made).unwrap();
        let used = recipes.all().iter().flat_map(|r| r.ingredients());
        assert!(used.into_iter().any(|i| i.item == made));
    }
}
