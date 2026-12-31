//! `mw-fleet` 装甲装配/存档/同步与停泊/部署/出发接线集成测试。
mod common;

use common::{Yard, CAR, FLOOR};
use mw_fleet::{
    armor_budget, decode_note, pocket, ArmorBudgetConfig, ArmorDomain, Catalog, Controls,
    FieldWork, Fleet, Heading, Kit, Mouth, ShellImpact, ShellKind, SpaceKey, Stop, Trade, Tune,
    MOST,
};
use mw_world::{coord, BlockDef, BlockId, BlockPos, BlockRegistry, Coord, AIR};

/// 远坐标基准（超出 32 位有符号整数范围，且按区块边长 16 对齐）。
const FAR_BASE: Coord = 3_000_000_000 / 16 * 16;
const HULL: &str = "base:steel_hull_welded";

fn armored_yard(at: [Coord; 2]) -> Yard {
    let mut y = Yard::at(at);
    y.registry.register(BlockDef::solid(HULL, 0)).unwrap();
    let ground = [y.id("base:grass"), y.id("base:stone")];
    y.catalog = Catalog::read(&y.registry, y.registry.len(), |b| ground.contains(&b));
    y
}

fn armored_car(y: &mut Yard, core: BlockPos) -> BlockPos {
    let [hull, wheel, eng, mid] = [
        HULL,
        "base:vehicle_wheel",
        "base:vehicle_engine",
        "base:vehicle_core",
    ]
    .map(|n| y.id(n));
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            let b = match (x.abs(), z.abs()) {
                (0, 0) => mid,
                (1, 0) => eng,
                _ => hull,
            };
            y.set(core.offset([x, 0, z]), b);
            if (x.abs(), z.abs()) == (2, 2) {
                y.set(core.offset([x, -1, z]), wheel);
            }
        }
    }
    core
}

fn ap_shell(ray_origin: [f32; 3]) -> ShellImpact {
    ShellImpact {
        kind: ShellKind::Ap,
        ray_origin,
        ray_dir: [0.0, 0.0, -1.0],
        impulse_mag: 24.0,
        penetration: 3.0,
        blast_radius: 0.0,
        contact_duration_s: 0.01,
    }
}

fn step_ms(y: &mut Yard, total_ms: u64, dt_ms: u64) {
    for _ in 0..(total_ms / dt_ms) {
        y.ms += dt_ms;
        y.fleet.step(&y.world, &mut y.spaces, &y.catalog, y.ms);
    }
}

fn mouth(toward: [i32; 3], trade: Trade) -> Mouth {
    Mouth { toward, trade }
}

fn save_and_restore(y: &mut Yard) -> Fleet {
    y.fleet.write_notes_at(&mut y.spaces, y.ms, "base:main");
    let mut f = Fleet::new(Tune::default());
    assert!(f.restore_in(&y.spaces, &y.catalog, "base:main").is_empty());
    f
}

#[test]
fn armor_shell_fit_view_field_work_and_save_sync_roundtrip() {
    let base = ArmorBudgetConfig::default();
    let big = armor_budget(base.max_vehicle_cells + 50);
    assert_eq!(big.max_vehicle_cells, base.max_vehicle_cells + 50);
    assert!(big.max_codec_entries >= big.max_vehicle_cells * 4);

    let mut y = armored_yard([0, 0]);
    let wood_core = y.car(CAR);
    let wood = y.launch(wood_core, Heading::North).unwrap();
    let armor_core = armored_car(&mut y, CAR.offset([14, 0, 0]));
    let key = y.launch(armor_core, Heading::East).unwrap();
    step_ms(&mut y, 40, 20);

    let hit = ap_shell([0.5, 0.5, 5.0]);
    assert!(!y.fleet.shell(SpaceKey(999), hit) && !y.fleet.shell(wood, hit));
    let ws = y.spaces.get(wood).unwrap();
    assert!(y.fleet.armor_view(wood, ws, &y.catalog).is_none());
    let cell = BlockPos::new(0, 0, 2);
    assert_eq!(
        y.fleet.field_work(SpaceKey(999), cell, FieldWork::Hammer),
        0
    );

    assert!(y.fleet.shell(key, hit));
    step_ms(&mut y, 40, 20);
    let state = y.fleet.armor_state(key).expect("armored state").clone();
    assert!(!state.is_clean());
    let view = y
        .fleet
        .armor_view(key, y.spaces.get(key).unwrap(), &y.catalog);
    assert!(view.is_some_and(|v| !v.state.is_clean()));

    let delta = y.fleet.take_armor_delta(key).expect("armor delta");
    let mut mirror = Fleet::new(Tune::default());
    assert!(mirror.apply_armor_delta_view(&delta, &base).unwrap());
    assert_eq!(mirror.armor_state(key).unwrap().cells(), state.cells());

    let fixed = y.fleet.field_work(key, cell, FieldWork::Hammer)
        + y.fleet.field_work(key, cell, FieldWork::Weld);
    assert_eq!(y.fleet.field_work(wood, cell, FieldWork::Weld), 0);
    if fixed > 0 {
        let repair = y.fleet.take_armor_delta(key).expect("repair delta");
        assert!(mirror.apply_armor_delta_view(&repair, &base).unwrap());
        let after = y.fleet.armor_state(key).unwrap().cells();
        assert_eq!(mirror.armor_state(key).unwrap().cells(), after);
    }

    let restored = save_and_restore(&mut y);
    let note = decode_note(y.spaces.get(key).unwrap().note())
        .unwrap()
        .unwrap();
    let ArmorDomain::Known(saved) = note.armor(&base).unwrap() else {
        panic!("期望 Known 装甲存档域");
    };
    assert_eq!(restored.armor_state(key).unwrap().cells(), saved.cells());
}

#[test]
fn dock_wiring_ground_and_vehicle_ports_and_undock_on_move() {
    let mut y = Yard::new();
    let a_core = y.car(CAR);
    let key_a = y.launch(a_core, Heading::North).unwrap();
    let b_core = y.car(CAR.offset([6, 0, 0]));
    let key_b = y.launch(b_core, Heading::North).unwrap();

    let (e, w) = ([1, 0, 0], [-1, 0, 0]);
    let aboard = [
        (key_a, BlockPos::new(2, 0, 0), mouth(e, Trade::Sends)),
        (key_b, BlockPos::new(-2, 0, 0), mouth(w, Trade::Takes)),
        (key_a, BlockPos::new(2, 0, 1), mouth(e, Trade::Power)),
        (key_b, BlockPos::new(-2, 0, 1), mouth(w, Trade::Power)),
        (key_a, BlockPos::new(2, 0, -1), mouth(e, Trade::Pours)),
        (key_b, BlockPos::new(-2, 0, -1), mouth(w, Trade::Drinks)),
    ];
    let docked = y.fleet.docked(aboard, |_| None);
    assert_eq!(docked, y.fleet.docked(aboard.into_iter().rev(), |_| None));
    assert_eq!(
        docked.goods,
        vec![(
            pocket(key_a, BlockPos::new(2, 0, 0)),
            pocket(key_b, BlockPos::new(-2, 0, 0))
        )]
    );
    assert_eq!((docked.power.len(), docked.fluids.len()), (1, 1));

    let bad = [
        (key_a, BlockPos::new(2, 0, 0), mouth(e, Trade::Sends)),
        (key_b, BlockPos::new(-2, 0, 0), mouth(e, Trade::Sends)),
    ];
    assert!(y.fleet.docked(bad, |_| None).goods.is_empty());

    let dock_pos = a_core.offset([-3, 0, 0]);
    let ground = |p: BlockPos| (p == dock_pos).then_some(mouth(e, Trade::Sends));
    let on_ground = [(key_a, BlockPos::new(-2, 0, 0), mouth(w, Trade::Takes))];
    assert_eq!(y.fleet.docked(on_ground, ground).goods.len(), 1);

    let go = Controls {
        throttle: 1.0,
        brake: false,
        manned: true,
        ..Controls::default()
    };
    y.fleet.control(key_a, go);
    step_ms(&mut y, 1000, 20);
    let moving = y.fleet.docked(aboard, ground);
    assert!(moving.goods.is_empty() && moving.power.is_empty() && moving.fluids.is_empty());
}

#[test]
fn launch_and_deploy_rejections_and_park_cleanup() {
    let mut y = armored_yard([0, 0]);
    assert!(Kit::of_plan("no_such_plan", &y.registry).is_none());
    let before = y.count();
    let free = |b: BlockId| b == AIR;

    let alone = CAR.offset([0, 2, 0]);
    y.set(alone, y.id("base:planks"));
    assert_eq!(y.launch(alone, Heading::North), Err(Stop::NoCore));
    let locked = y.car(CAR);
    y.set(locked.offset([0, 0, -3]), y.id("base:chest"));
    assert!(matches!(
        y.launch(locked, Heading::North),
        Err(Stop::Holds(_))
    ));
    let edge = BlockPos::new(coord(6 * 16 - 1), coord(FLOOR + 2), 0);
    y.set(edge, y.id("base:vehicle_core"));
    assert!(matches!(
        y.launch(edge, Heading::North),
        Err(Stop::Unloaded(_))
    ));
    assert_eq!(y.spaces.iter().count(), 0);
    assert!(y.count() > before);

    let huge = (0..=MOST).map(|i| ([i.try_into().unwrap(), 0, 0], "base:vehicle_core"));
    let huge_kit = Kit::build(huge, [0, 0, 0], &|n| y.registry.lookup(n)).unwrap();
    let spot = BlockPos::new(-16, coord(FLOOR + 1), -16);
    let put = |y: &mut Yard, k: &Kit, h| {
        y.fleet
            .deploy(&y.world, &mut y.spaces, &y.catalog, k, (spot, h), &free)
    };
    assert_eq!(put(&mut y, &huge_kit, Heading::North), Err(Stop::TooMany));
    assert_eq!(y.spaces.iter().count(), 0);

    let cells = [
        ([0, 1, 0], "base:vehicle_core"),
        ([1, 1, 0], HULL),
        ([-1, 1, 0], HULL),
        ([0, 0, 0], "base:vehicle_wheel"),
    ];
    let kit = Kit::build(cells, [0, 1, 0], &|n| y.registry.lookup(n)).unwrap();
    let key = put(&mut y, &kit, Heading::South).unwrap();
    step_ms(&mut y, 40, 20);
    let hit = ap_shell([1.5, 0.5, 3.0]);
    assert!(y.fleet.shell(key, hit));
    step_ms(&mut y, 40, 20);
    assert!(!y.fleet.armor_state(key).unwrap().is_clean());

    step_ms(&mut y, 4000, 20);
    let _ = y.park(key).expect("deploy 后应可停回世界");
    assert!(y.fleet.pose(key).is_none() && !y.fleet.shell(key, hit));
    assert_eq!(
        y.fleet
            .field_work(key, BlockPos::new(1, 0, 0), FieldWork::Hammer),
        0
    );
}

#[test]
fn coarse_and_fine_step_intervals_produce_identical_armor_state() {
    let run = |dt_ms: u64| {
        let mut y = armored_yard([0, 0]);
        let core = armored_car(&mut y, CAR);
        let key = y.launch(core, Heading::North).unwrap();
        step_ms(&mut y, 100, dt_ms);
        assert!(y.fleet.shell(key, ap_shell([0.5, 0.5, 5.0])));
        step_ms(&mut y, 1000, dt_ms);
        let st = y.fleet.armor_state(key).unwrap().clone();
        (st, y.fleet.pose(key).unwrap())
    };
    let (ca, cp) = run(50);
    let (fa, fp) = run(20);
    assert!(!ca.is_clean() && ca.cells() == fa.cells());
    assert_eq!(
        (ca.seam_damages(), ca.severed_seams()),
        (fa.seam_damages(), fa.severed_seams())
    );
    let sq: f64 = cp.at.iter().zip(fp.at).map(|(a, b)| (a - b).powi(2)).sum();
    assert!(sq.sqrt() < 0.05, "粗细步长位置差过大：{}", sq.sqrt());
}

#[test]
fn far_coord_armor_shell_dock_and_save_roundtrip() {
    let mut y = armored_yard([FAR_BASE, -FAR_BASE]);
    let home = y.home;
    let core = armored_car(&mut y, home);
    let key = y.launch(core, Heading::North).unwrap();

    let dock_pos = home.offset([-3, 0, 0]);
    let port = [(
        key,
        BlockPos::new(-2, 0, 0),
        mouth([-1, 0, 0], Trade::Takes),
    )];
    let ground = |p: BlockPos| (p == dock_pos).then_some(mouth([1, 0, 0], Trade::Sends));
    assert_eq!(y.fleet.docked(port, ground).goods.len(), 1);

    step_ms(&mut y, 40, 20);
    assert!(y.fleet.shell(key, ap_shell([0.5, 0.5, 5.0])));
    step_ms(&mut y, 1000, 20);
    let expected = y.fleet.armor_state(key).unwrap().clone();
    assert!(!expected.is_clean());
    let pose = y.fleet.pose(key).unwrap();

    let restored = save_and_restore(&mut y);
    assert_eq!(restored.pose(key).unwrap(), pose);
    assert_eq!(restored.armor_state(key).unwrap().cells(), expected.cells());
    y.fleet = restored;
    let landed = y.park(key).expect("64 位远坐标下应能停回方块");
    assert_eq!((landed.x, landed.z), (home.x, home.z));
}
