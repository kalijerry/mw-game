//! `mw-mod-voxel-sim` 模组联动、状态编解码拒收、步长无关确定性与 64 位坐标隔离测试。

use mw_mod_voxel_sim::{
    commit, decode_v1, encode_v1, Intent, PhysicsDomain, PhysicsModule, PhysicsRead, PhysicsStage,
    PhysicsState, PhysicsSystem, PhysicsView, Pos, FALL_STEP_MS, FLUID_STEP_MS, MANIFEST,
    PHYSICS_ID, STATE_VERSION,
};
use mw_runtime::action::Stage as ActionStage;
use mw_runtime::{Domain, Module, ModuleSet, Reject, Stage, System, Wake, WorldConfig, Writer};
use mw_world::{BlockDef, BlockId, BlockRegistry, Coord, FluidClass, FluidSpec, Registry};
use std::collections::BTreeMap;

const STONE: &str = "base:stone";
const SAND: &str = "base:sand";
const WATER: &str = "base:water";

struct MapView {
    cells: BTreeMap<Pos, BlockId>,
    reg: Registry,
    state: PhysicsState,
}

impl PhysicsRead for MapView {
    fn block(&self, pos: Pos) -> Option<BlockId> {
        Some(self.cells.get(&pos).copied().unwrap_or(mw_world::AIR))
    }
    fn registry(&self) -> &dyn BlockRegistry {
        &self.reg
    }
}

impl PhysicsView for MapView {
    fn state(&self) -> &PhysicsState {
        &self.state
    }
}

fn test_registry() -> Registry {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid(STONE, 1)).unwrap();
    let mut sand = BlockDef::solid(SAND, 2);
    sand.falling = true;
    reg.register(sand).unwrap();
    let water = FluidSpec {
        name: WATER.into(),
        texture: 3,
        class: FluidClass::Water,
        max_flow: 7,
        tick_interval: 5,
        infinite: true,
        translucent: true,
        emission: 0,
        light_filter: 1,
    };
    reg.register_fluid(water).unwrap();
    reg
}

fn make_setup(reg: &Registry, cells: &mut BTreeMap<Pos, BlockId>, anchor: Pos) -> Vec<Pos> {
    let [ax, ay, az] = anchor;
    let stone = reg.lookup(STONE).unwrap();
    let sand = reg.lookup(SAND).unwrap();
    let water = reg.lookup(WATER).unwrap();
    for dx in [0, 1, 2, 4] {
        cells.insert([ax + dx, ay, az], stone);
    }
    cells.insert([ax, ay + 1, az], water);
    cells.insert([ax + 4, ay + 2, az], sand);
    vec![[ax, ay + 1, az], [ax + 4, ay + 2, az]]
}

#[test]
fn module_and_system_wiring_with_domain_stage_commit() {
    assert_eq!(MANIFEST.domains, &[PHYSICS_ID]);
    assert_eq!(PhysicsModule.id(), PHYSICS_ID);
    let mut modules = ModuleSet::new();
    modules.add(PhysicsModule);
    let world = modules.build(WorldConfig::default()).unwrap();
    assert!(world.revision(PHYSICS_ID).is_some());

    let reg = test_registry();
    let mut cells = BTreeMap::new();
    let changed = make_setup(&reg, &mut cells, [0, 10, 0]);
    let mut sys = PhysicsSystem::new();
    assert_eq!((sys.name(), sys.stage()), (PHYSICS_ID, Stage::Sim));
    assert_eq!((sys.first_wake(), sys.snapshot().rev), (Wake::Idle, 0));

    let view = MapView {
        cells,
        reg,
        state: sys.state().clone(),
    };
    let empty_notify = Intent::Notify {
        positions: Vec::new(),
        expect: None,
    };
    assert!(matches!(
        PhysicsDomain::check(&view, &empty_notify),
        Err(Reject::Invalid(_))
    ));
    let stale_adv = Intent::Advance {
        until_ms: 180,
        expect: Some(99),
    };
    let stale = PhysicsDomain::check(&view, &stale_adv);
    assert!(matches!(
        stale,
        Err(Reject::Stale {
            expected: 99,
            actual: 0,
            ..
        })
    ));

    let notify = Intent::Notify {
        positions: changed,
        expect: Some(0),
    };
    let adv = Intent::Advance {
        until_ms: 180,
        expect: Some(0),
    };
    let c_notify = PhysicsDomain::check(&view, &notify).unwrap();
    let c_adv = PhysicsDomain::check(&view, &adv).unwrap();

    let mut stage = PhysicsStage::default();
    assert!(stage.is_empty());
    PhysicsDomain::apply(&view, &mut stage, &c_notify.plan).unwrap();
    PhysicsDomain::apply(&view, &mut stage, &c_adv.plan).unwrap();
    assert!(!stage.is_empty() && stage.sets().next().is_some());

    let encoded_stage = stage.encode();
    let decoded_stage = PhysicsStage::decode(&encoded_stage).unwrap();
    assert_eq!(decoded_stage.state(), stage.state());
    let orig_sets: BTreeMap<Pos, BlockId> = stage.sets().collect();
    assert_eq!(orig_sets, decoded_stage.sets().collect());

    let receipt = sys.command(180, &encoded_stage).unwrap();
    assert_eq!(receipt, 1u64.to_le_bytes());
    let snap = sys.snapshot();
    assert_eq!((snap.rev, snap.now_ms), (1, 180));

    let saved = sys.save();
    let restored = sys.restore(sys.version(), &saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert!(sys.restore(sys.version() + 1, &saved).is_err());

    let mut direct = PhysicsState::new();
    commit(&mut direct, stage);
    assert_eq!((direct.rev(), direct.now_ms()), (1, 180));
}

#[test]
fn state_codec_round_trip_and_invalid_payload_rejection() {
    assert_eq!(STATE_VERSION, 1);
    let reg = test_registry();
    let mut cells = BTreeMap::new();
    let changed = make_setup(&reg, &mut cells, [12, 20, -8]);
    let mut state = PhysicsState::new();
    let view = MapView {
        cells,
        reg,
        state: PhysicsState::new(),
    };
    state.notify_changed_many(&view, &changed);
    state.step_on_dripleaf([12, 22, -8], 40);
    state.step_on_brittle_ice([14, 22, -8], 40, false);
    let _ = state.advance(&view, 60);

    let bytes = encode_v1(&state);
    let decoded = decode_v1(&bytes).unwrap();
    assert_eq!(decoded, state);
    assert_eq!(encode_v1(&decoded), bytes);

    assert!(decode_v1(&[]).is_err());
    for len in [1usize, 8, 23, bytes.len().saturating_sub(1)] {
        assert!(decode_v1(&bytes[..len]).is_err(), "len={len}");
    }
    let mut trailing = bytes.clone();
    trailing.push(0xAA);
    assert!(decode_v1(&trailing).is_err());

    for (now, f_steps, g_steps) in [(FLUID_STEP_MS, 2, 0), (FALL_STEP_MS, 0, 2)] {
        let mut w = Writer::new();
        w.u64(now).u64(f_steps).u64(g_steps).u32(0).u32(0).u32(0);
        assert!(decode_v1(&w.finish()).is_err());
    }

    let mut dup_fluid = Writer::new();
    dup_fluid.u64(100).u64(0).u64(0).u32(2);
    dup_fluid.u64(1).coords([0, 0, 0]).u64(1).coords([0, 0, 0]);
    dup_fluid.u32(0).u32(0);
    assert!(decode_v1(&dup_fluid.finish()).is_err());

    let mut bad_grav = Writer::new();
    bad_grav.u64(100).u64(0).u64(0).u32(0).u32(2);
    bad_grav.coords([1, 5, 0]).coords([0, 5, 0]).u32(0);
    assert!(decode_v1(&bad_grav.finish()).is_err());

    assert!(PhysicsStage::decode(&[]).is_err() && PhysicsStage::decode(&[2]).is_err());
    let mut bad_order = Writer::new();
    bad_order.u8(0).u32(2).coords([5, 0, 0]).u32(1);
    bad_order.coords([2, 0, 0]).u32(1);
    assert!(PhysicsStage::decode(&bad_order.finish()).is_err());
    let mut stage_trailing = Writer::new();
    stage_trailing.u8(0).u32(0).u8(0xFF);
    assert!(PhysicsStage::decode(&stage_trailing.finish()).is_err());
}

fn run_schedule(
    view: &dyn PhysicsRead,
    changed: &[Pos],
    steps: &[u64],
) -> (BTreeMap<Pos, BlockId>, PhysicsState) {
    let mut state = PhysicsState::new();
    state.notify_changed_many(view, changed);
    let mut sets = BTreeMap::new();
    for &t in steps {
        sets.extend(state.advance(view, t).sets);
    }
    (sets, state)
}

#[test]
fn step_size_independent_determinism() {
    let reg = test_registry();
    let mut cells = BTreeMap::new();
    let changed = make_setup(&reg, &mut cells, [0, 16, 0]);
    let view = MapView {
        cells,
        reg,
        state: PhysicsState::new(),
    };

    let (sets_a, state_a) = run_schedule(&view, &changed, &[180]);
    let (sets_b, state_b) = run_schedule(&view, &changed, &[50, 100, 150, 180]);
    let (sets_c, state_c) = run_schedule(&view, &changed, &[23, 60, 97, 120, 149, 180]);

    assert!(!sets_a.is_empty());
    assert_eq!(sets_a, sets_b);
    assert_eq!(sets_a, sets_c);
    assert_eq!(state_a, state_b);
    assert_eq!(state_a, state_c);
    assert_eq!(encode_v1(&state_a), encode_v1(&state_b));
    assert_eq!(encode_v1(&state_a), encode_v1(&state_c));
}

#[test]
fn far_coord_64bit_isolation() {
    let reg = test_registry();
    let anchors: [Pos; 3] = [
        [0, 10, 0],
        [2_500_000_000_000 as Coord, 10, 3_500_000_000_000 as Coord],
        [-2_500_000_000_000 as Coord, 10, -4_000_000_000_000 as Coord],
    ];
    let mut cells = BTreeMap::new();
    let mut all_changed = Vec::new();
    for anchor in anchors {
        all_changed.extend(make_setup(&reg, &mut cells, anchor));
    }
    let view = MapView {
        cells,
        reg,
        state: PhysicsState::new(),
    };

    let (sets, state) = run_schedule(&view, &all_changed, &[180]);
    assert_eq!(decode_v1(&encode_v1(&state)).unwrap(), state);

    let groups: Vec<BTreeMap<Pos, BlockId>> = anchors
        .iter()
        .map(|&[ax, ay, az]| {
            sets.iter()
                .filter(|([x, y, z], _)| {
                    (x.saturating_sub(ax)).abs() < 32
                        && (y.saturating_sub(ay)).abs() < 32
                        && (z.saturating_sub(az)).abs() < 32
                })
                .map(|([x, y, z], &b)| ([x - ax, y - ay, z - az], b))
                .collect()
        })
        .collect();

    assert!(!groups[0].is_empty());
    assert_eq!(groups[0], groups[1]);
    assert_eq!(groups[0], groups[2]);
    assert_eq!(groups.iter().map(BTreeMap::len).sum::<usize>(), sets.len());
}
