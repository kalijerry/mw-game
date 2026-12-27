//! 跃迁门与终局勋章宿主集成测试：单机与服务端共用 `FactoryState`。
//!
//! 验证：
//! 1. 跃迁门核心、4 分段与补齐配方 ID 唯一且从 `endgame_items()` 可装配；
//! 2. 放入 `warp_gate_core` 后自动吸取 4 分段与星核燃料，四档电网被拒、五档供电走完验收、试点火和充能后激活；
//! 3. 激活后幂等发出一次 `FactoryVictory` 事件，并自动授予 `Medal::WarpGate`；
//! 4. 存读档后通关状态、勋章与超大 64 位 `Coord` 坐标完整保留，不再重复触发通关事件。

use mw_factory_host::{FactoryState, Medal};
use mw_machine::{Machine, SiteKind, SiteSpec};
use mw_mod_endgame_site::{
    EndgameView, WarpGateBlocked, WarpSegment, WarpStep, WARP_FUEL_REQUIRED, WARP_POWER_TIER,
};
use mw_mod_logistics::site::Containers;
use mw_power::SourceKind;
use mw_save::{ChunkStore, DirStore};
use mw_world::{
    BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR,
};

const O: BlockPos = BlockPos::new(8, 4, 8);
const SOURCE: BlockPos = BlockPos::new(10, 4, 8);
const CABLE: BlockPos = BlockPos::new(9, 4, 8);

struct Rig {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
    now: u64,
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
        let (state, now) = FactoryState::open(&reg, items, &recipes, 1, store).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
            now,
        }
    }

    fn flush(&mut self, single: bool) {
        let events = self.world.drain_events();
        if single {
            self.state
                .on_events_with_chests(&self.world, &events, &events, &mut self.chests);
        } else {
            self.state.on_events(&self.world, &events, &mut self.chests);
        }
    }

    fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(pos, id);
    }

    fn source(&mut self, tier: u8, output: u64) {
        let spec = SiteSpec {
            tier,
            width: 1,
            priority: 0,
            kind: SiteKind::Source {
                kind: SourceKind::Free,
                max_output: output,
            },
        };
        let f = &mut self.state.industry.shop.factory;
        f.set_site_terminals_for("test", &[(SOURCE, spec)]);
        if let Some(i) = f.power.site_source(SOURCE) {
            f.plant.grid_mut().set_free_output(i, output);
        }
    }

    fn load_input(&mut self, key: &str, count: u32) {
        let id = self.state.industry.items().id(key).unwrap().0;
        self.state
            .industry
            .with_machine(O, |m: &mut Machine| {
                assert_eq!(m.input.insert(id, count), count, "{key}");
            })
            .unwrap();
    }

    fn run(&mut self, ms: u64) {
        for _ in 0..ms / 1000 {
            self.state.advance(1000).unwrap();
            self.now += 1000;
        }
    }
}

#[test]
fn warp_gate_items_and_gap_recipes_exist_in_endgame_catalog() {
    let (items, recipes) = mw_content::endgame_items().unwrap();
    for key in [
        "warp_gate_core",
        "warp_seg_structure",
        "warp_seg_power",
        "warp_seg_control",
        "warp_seg_assembly",
        "medal_warp_gate",
        "bulk_packer",
        "bulk_capsule_t5",
        "bulk_capsule_t6",
        "bulk_capsule_t7",
        "catalyst_regen_agent",
        "catalyst_forge_energy_port_t7",
        "catalyst_alloy_dust",
        "catalyst_alloy_tiny_dust",
        "catalyst_alloy_plate",
        "catalyst_alloy_rod",
        "catalyst_alloy_wire",
        "catalyst_alloy_gear",
        "catalyst_alloy_tube",
    ] {
        let id = items.id(key).unwrap_or_else(|| panic!("缺物品：{key}"));
        if key != "medal_warp_gate" {
            assert!(!recipes.makers(id).is_empty(), "缺配方：{key}");
        }
    }
}

#[test]
fn warp_gate_activates_on_tier_five_grid_and_is_idempotent_across_save_load() {
    for single in [false, true] {
        let dir =
            std::env::temp_dir().join(format!("mw-warp-gate-{}-{single}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut r = Rig::open(None);
        r.put(O, "warp_gate_core");
        r.put(CABLE, "cable_t4");
        r.source(4, 2_000);
        r.flush(single);
        assert!(
            r.state.warp_gates.reading(O).is_some(),
            "flush 后应识别到 warp_gate_core: block={:?} lookup={:?}",
            r.world.block(O),
            r.reg.lookup("base:warp_gate_core")
        );
        for seg in WarpSegment::ALL {
            r.load_input(seg.item_key(), 1);
        }
        r.load_input("star_core_fuel", WARP_FUEL_REQUIRED as u32);
        r.run(2_000);
        let low = r.state.warp_gates.reading(O).unwrap();
        assert_eq!(low.segments_mask, 0b1111);
        assert_eq!(low.fuel, WARP_FUEL_REQUIRED);
        assert_eq!(
            low.blocked,
            Some(WarpGateBlocked::PowerTier {
                need: WARP_POWER_TIER,
                have: 4,
            })
        );
        assert!(r.state.factory_victory().is_none());

        // 升至五档电网：四段验收 80 秒、试点火 15 秒、五级充能 60 秒，一共 155 秒。
        r.put(CABLE, "cable_t5");
        r.source(5, 2_000);
        r.flush(single);
        r.run(154_000);
        let last = r.state.warp_gates.reading(O).unwrap();
        assert_eq!(last.step, Some(WarpStep::Charge(4)), "{last:?}");
        r.run(3_000);
        let done = r.state.warp_gates.reading(O).unwrap();
        assert!(done.activated_at_ms.is_some(), "{done:?}");
        assert_eq!(r.state.endgame_view(O), Some(EndgameView::WarpGate(done)));
        let ev = r
            .state
            .take_factory_victory_event()
            .expect("首次激活应发出通关事件");
        assert_eq!(ev.pos, O);
        assert!(ev.medals.contains(&Medal::WarpGate));
        assert!(
            r.state.take_factory_victory_event().is_none(),
            "重复取出应幂等"
        );

        // 存读档后通关状态保留且不再重复发出事件。
        let mut store = DirStore::create(&dir, &r.reg, Default::default()).unwrap();
        store.begin_batch();
        assert!(r.state.save_domains(&mut store).is_empty());
        store.flush().unwrap();
        let mut loaded = Rig::open(Some(&mut store));
        loaded.world = r.world;
        loaded.now = r.now;
        loaded.state.align(r.now, &mut store).unwrap();
        loaded.state.on_events(
            &loaded.world,
            &[WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))],
            &mut loaded.chests,
        );
        assert!(loaded.state.factory_victory().is_some());
        assert!(loaded.state.endgame_medals().contains(&Medal::WarpGate));
        assert!(
            loaded.state.take_factory_victory_event().is_none(),
            "读档后不得重复发出通关事件"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// 装满的门，接一路五档电源。
fn powered(output: u64) -> Rig {
    let mut r = Rig::open(None);
    r.put(O, "warp_gate_core");
    r.put(CABLE, "cable_t5");
    r.source(5, output);
    r.flush(false);
    for seg in WarpSegment::ALL {
        r.load_input(seg.item_key(), 1);
    }
    r.load_input("star_core_fuel", WARP_FUEL_REQUIRED as u32);
    r
}

#[test]
fn a_grid_that_cannot_carry_the_load_stops_at_the_power_segment() {
    // 能源段验收要 1,500，只供得出 1,000 时停在这一步，不退也不坏。
    let mut r = powered(1_000);
    r.run(120_000);
    let stuck = r.state.warp_gates.reading(O).unwrap();
    assert_eq!(stuck.step, Some(WarpStep::Check(WarpSegment::Power)));
    assert_eq!(stuck.blocked, Some(WarpGateBlocked::Unpowered));
    assert_eq!(stuck.commission.checked, WarpSegment::Structure.bit());
    r.source(5, 2_000);
    assert_eq!(r.state.take_warp_gate_milestones(), (1, 0));
    r.run(140_000);
    assert!(r.state.factory_victory().is_some());
    assert_eq!(r.state.take_warp_gate_milestones(), (3, 1));
    assert_eq!(r.state.take_warp_gate_milestones(), (0, 0), "取过就没有");
}

#[test]
fn an_outage_drops_the_charge_and_a_field_buffer_holds_it() {
    for (buffered, stage) in [(false, 0), (true, 3)] {
        let mut r = powered(2_000);
        if buffered {
            r.put(O.offset([0, -1, 0]), "field_buffer");
            r.flush(false);
        }
        // 95 秒走到试点火结束，再充三级多一点。
        r.run(95_000 + 36_000 + 5_000);
        assert_eq!(r.state.warp_gates.reading(O).unwrap().commission.stage, 3);
        r.source(5, 0);
        r.run(20_000);
        let after = r.state.warp_gates.reading(O).unwrap();
        assert_eq!(after.commission.stage, stage, "{after:?}");
        assert_eq!((after.fuel, after.segments_mask), (10, 0b1111));
        r.source(5, 2_000);
        r.run(80_000);
        assert!(r.state.factory_victory().is_some(), "来电后接着走完");
    }
}

#[test]
fn far_coord_warp_gate_round_trips_without_truncation() {
    let mut r = Rig::open(None);
    let far = BlockPos::new(100_000_000_000, 12, -100_000_000_000);
    let chunk = far.chunk();
    r.world.insert_chunk(chunk, Chunk::filled(AIR));
    r.world.drain_events();
    r.put(far, "warp_gate_core");
    r.flush(false);
    assert!(r
        .state
        .warp_gates
        .install_segment(far, WarpSegment::Structure));
    assert!(r.state.warp_gates.add_fuel(far, 7));
    let bytes = r.state.warp_gates.save();

    let mut restored = Rig::open(None);
    restored.world = r.world;
    restored.state.warp_gates.load(&bytes).unwrap();
    restored.state.on_events(
        &restored.world,
        &[WorldEvent::ChunkLoaded(chunk)],
        &mut restored.chests,
    );
    let view = restored.state.warp_gates.reading(far).unwrap();
    assert_eq!((view.segments_mask, view.fuel), (0b0001, 7));
}

#[test]
fn every_warp_segment_needs_tier_seven_parts_or_stellar_alloy() {
    let (items, recipes) = mw_content::endgame_items().unwrap();
    for key in [
        "warp_seg_structure",
        "warp_seg_power",
        "warp_seg_control",
        "warp_seg_assembly",
    ] {
        let id = items.id(key).unwrap();
        for recipe in recipes.all().iter().filter(|r| r.output.item == id) {
            let used: Vec<&str> = recipe
                .ingredients()
                .iter()
                .map(|s| items.get(s.item).key.as_str())
                .collect();
            assert!(used.iter().any(|k| k.ends_with("_t7")), "{key}: {used:?}");
            assert!(used.contains(&"stellar_alloy_ingot"), "{key}: {used:?}");
        }
    }
}
