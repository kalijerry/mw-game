//! `Fleet::spawn_loose`：初速度、任意姿态、旋转大环切向惯性、抛物线落定与存档往返。
mod common;

use common::{Yard, FLOOR};
use mw_fleet::{decode_note, Spaces, UniformGravity};
use mw_motion::{Pose, Quat};
use mw_world::{coord, BlockDef, BlockId, BlockPos, BlockRegistry, HarvestReq, ToolKind, AIR};

fn sand_block(y: &mut Yard) -> BlockId {
    if let Some(id) = y.registry.lookup("base:sand") {
        return id;
    }
    let mut def = BlockDef::solid("base:sand", 0);
    def.harvest = Some(HarvestReq {
        kind: ToolKind::Shovel,
        min_tier: 0,
    });
    def.falling = true;
    let id = y.registry.register(def).unwrap();
    let ground = [y.id("base:grass"), y.id("base:stone"), id];
    y.catalog = mw_fleet::Catalog::read(&y.registry, y.registry.len(), |b| ground.contains(&b));
    id
}

fn free_air(b: BlockId) -> bool {
    b == AIR
}

fn close3(a: [f64; 3], b: [f64; 3], eps: f64) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() <= eps)
}

fn vacuum(y: &mut Yard) {
    y.fleet
        .set_atmosphere(mw_fleet::AtmosphereProfile::vacuum(1.0));
    y.fleet
        .set_gravity_field(UniformGravity::with_accel([0.0, 0.0, 0.0]).unwrap());
}

fn step_once(y: &mut Yard) {
    y.ms = 10_000;
    let _ = y.fleet.step(&y.world, &mut y.spaces, &y.catalog, y.ms);
    y.ms += 17;
    let _ = y.fleet.step(&y.world, &mut y.spaces, &y.catalog, y.ms);
}

fn settle_all(y: &mut Yard, steps: usize) -> (usize, usize) {
    let (mut parked, mut lost) = (0, 0);
    for _ in 0..steps {
        y.run(0.1);
        let c = y
            .fleet
            .clear_wrecks(&mut y.world, &mut y.spaces, &y.catalog, &free_air);
        parked += c.parked.len();
        lost += c.lost.len();
        if y.fleet.is_empty() {
            break;
        }
    }
    (parked, lost)
}

#[test]
fn preserves_pose_velocity_spin_and_moves_cleanly_on_first_step() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    vacuum(&mut y);

    let turn = Quat::about([0.0, 1.0, 0.0], 0.65);
    let non_unit = Quat(turn.0.map(|v| v * 2.5));
    let pose = Pose {
        at: [4.0, f64::from(FLOOR + 18), -3.0],
        turn: non_unit,
        velocity: [6.0, -2.5, 4.0],
        spin: [0.0, 0.4, -0.2],
    };
    let cells = [
        (BlockPos::new(0, 0, 0), sand),
        (BlockPos::new(1, 0, 0), sand),
    ];
    let key = y
        .fleet
        .spawn_loose(&mut y.spaces, &y.catalog, &cells, &pose)
        .unwrap();

    assert_eq!(y.fleet.core(key), None);
    let got = y.fleet.pose(key).unwrap();
    assert!(close3(got.at, pose.at, 1e-4), "{:?}", got.at);
    assert!(
        close3(got.velocity, pose.velocity, 1e-4),
        "{:?}",
        got.velocity
    );
    assert!(close3(got.spin, pose.spin, 1e-4), "{:?}", got.spin);
    for i in 0..4 {
        assert!((got.turn.0[i] - turn.0[i]).abs() < 1e-5, "{:?}", got.turn);
    }

    // 首步严格沿初速度推进，不归零也不制造虚假冲量。
    let before_oc = y.fleet.origin_and_center(key).unwrap();
    let dt = 1.0 / 60.0;
    let unit_pose = Pose { turn, ..pose };
    let world_com = unit_pose.point_out([1.0, 0.5, 0.5]);
    let expect_com_vel = unit_pose.surface_velocity(world_com);
    step_once(&mut y);
    let after_oc = y.fleet.origin_and_center(key).unwrap();
    let after_pose = y.fleet.pose(key).unwrap();
    let com_delta = [0, 1, 2].map(|i| after_oc.center[i] - before_oc.center[i]);
    let expect_delta = expect_com_vel.map(|v| v * dt);
    assert!(
        close3(com_delta, expect_delta, 1e-3),
        "com_delta={com_delta:?} expect={expect_delta:?}"
    );
    assert!(
        close3(after_pose.spin, pose.spin, 1e-3),
        "{:?}",
        after_pose.spin
    );
}

#[test]
fn ring_outer_deck_handoff_keeps_constant_tangential_velocity_in_vacuum() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    vacuum(&mut y);

    // 按与 `mw_physics::leave_frame` 一致的换算（point_out + surface_velocity + way_out）构造外层姿态。
    // 保持轨迹落在已加载区块高度（-16..47）内，避免触发未加载冻结。
    let ring = Pose {
        at: [0.0, f64::from(FLOOR + 20), 0.0],
        turn: Quat::about([0.0, 0.0, 1.0], 0.35),
        velocity: [1.5, 0.0, 0.0],
        spin: [0.0, 0.0, 0.25],
    };
    let at = ring.point_out([20.0, 0.0, 0.0]);
    let own = ring.way_out([0.5, 0.0, 0.0]);
    let surf = ring.surface_velocity(at);
    let velocity = [0, 1, 2].map(|i| surf[i] + own[i]);
    let pose = Pose {
        at,
        turn: ring.turn,
        velocity,
        spin: [0.0; 3],
    };
    let key = y
        .fleet
        .spawn_loose(
            &mut y.spaces,
            &y.catalog,
            &[(BlockPos::new(0, 0, 0), sand)],
            &pose,
        )
        .unwrap();

    // 先对齐初始游戏时钟，确保后续 `y.run(1.0)` 精确推进整整 60 步（1.0 秒）。
    let _ = y.fleet.step(&y.world, &mut y.spaces, &y.catalog, y.ms);
    y.run(1.0);
    let after = y.fleet.pose(key).unwrap();
    let expect_at = [0, 1, 2].map(|i| at[i] + velocity[i]);
    assert!(
        close3(after.at, expect_at, 0.05),
        "after={:?} expect={expect_at:?}",
        after.at
    );
    assert!(
        close3(after.velocity, velocity, 1e-3),
        "vel={:?} expect={velocity:?}",
        after.velocity
    );
}

#[test]
fn ballistic_handoff_lands_on_ground_or_turns_lost_when_blocked() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    let g = 9.81_f64;
    y.fleet
        .set_atmosphere(mw_fleet::AtmosphereProfile::vacuum(1.0));
    y.fleet
        .set_gravity_field(UniformGravity::with_accel([0.0, -g, 0.0]).unwrap());

    let pose = Pose {
        at: [-4.0, f64::from(FLOOR + 12), 2.0],
        turn: Quat::IDENTITY,
        velocity: [4.0, 0.0, 0.0],
        spin: [0.0; 3],
    };
    let key = y
        .fleet
        .spawn_loose(
            &mut y.spaces,
            &y.catalog,
            &[(BlockPos::new(0, 0, 0), sand)],
            &pose,
        )
        .unwrap();

    y.run(0.5);
    let mid = y.fleet.pose(key).unwrap();
    assert!((mid.at[0] - (-2.0)).abs() < 0.1, "{mid:?}");
    let drop = pose.at[1] - mid.at[1];
    assert!((drop - 0.5 * g * 0.25).abs() < 0.25, "drop={drop}");

    let (parked, lost) = settle_all(&mut y, 160);
    assert!(y.fleet.is_empty(), "剩余姿态={:?}", y.fleet.pose(key));
    assert_eq!((parked, lost), (1, 0));
    let found = (-4..20).any(|x| y.block(x, FLOOR + 1, 2) == sand);
    assert!(found, "抛射沙块应沿水平方向落定回主世界");

    let mut yb = Yard::new();
    let sand_b = sand_block(&mut yb);
    let torch = yb.id("base:torch");
    for dx in -2..=6 {
        for dz in -2..=2 {
            for dy in 1..=4 {
                yb.set(BlockPos::new(dx, coord(FLOOR + dy), dz), torch);
            }
        }
    }
    let b_pose = Pose {
        at: [0.0, f64::from(FLOOR + 5), 0.0],
        turn: Quat::IDENTITY,
        velocity: [2.0, 0.0, 0.0],
        spin: [0.0; 3],
    };
    let b_key = yb
        .fleet
        .spawn_loose(
            &mut yb.spaces,
            &yb.catalog,
            &[(BlockPos::new(0, 0, 0), sand_b)],
            &b_pose,
        )
        .unwrap();
    let (b_parked, b_lost) = settle_all(&mut yb, 160);
    assert_eq!((b_parked, b_lost), (0, 1));
    assert!(yb.fleet.is_empty() && yb.spaces.get(b_key).is_none());
}

#[test]
fn save_round_trip_preserves_loose_tag_velocity_and_offset_cells() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    vacuum(&mut y);

    let pose = Pose {
        at: [2.0, f64::from(FLOOR + 15), -1.0],
        turn: Quat::about([0.0, 1.0, 0.0], 0.4),
        velocity: [5.0, -1.5, 3.0],
        spin: [0.1, 0.2, -0.3],
    };
    let cells = [
        (BlockPos::new(2, 0, 1), sand),
        (BlockPos::new(3, 0, 1), sand),
    ];
    let key = y
        .fleet
        .spawn_loose(&mut y.spaces, &y.catalog, &cells, &pose)
        .unwrap();
    y.run(0.2);
    let saved_pose = y.fleet.pose(key).unwrap();
    let saved_oc = y.fleet.origin_and_center(key).unwrap();
    let saved_com_vel = saved_pose.surface_velocity(saved_oc.center);
    y.fleet.write_notes(&mut y.spaces);

    let note = decode_note(y.spaces.get(key).unwrap().note())
        .unwrap()
        .unwrap();
    assert!(note.extensions.starts_with(b"mw:loose\0"));
    assert!(close3(note.pose.velocity, saved_pose.velocity, 1e-12));
    assert!(close3(note.pose.spin, saved_pose.spin, 1e-12));

    let mut shelf = common::Shelf::default();
    let mut ledger = Default::default();
    y.spaces.save(&mut shelf, &mut ledger, &y.registry).unwrap();
    let (spaces, _, missing) = Spaces::load(&mut shelf, &y.registry).unwrap();
    assert!(missing.is_empty());

    y.spaces = spaces;
    y.fleet = common::fleet();
    vacuum(&mut y);
    assert!(y.fleet.restore(&y.spaces, &y.catalog).is_empty());
    assert_eq!(y.fleet.core(key), None);
    let restored = y.fleet.pose(key).unwrap();
    assert!(close3(restored.at, saved_pose.at, 1e-9));
    assert!(close3(restored.velocity, saved_pose.velocity, 1e-9));
    assert!(close3(restored.spin, saved_pose.spin, 1e-9));

    y.run(0.4);
    let moved_pose = y.fleet.pose(key).unwrap();
    let moved_oc = y.fleet.origin_and_center(key).unwrap();
    let moved_com_vel = moved_pose.surface_velocity(moved_oc.center);
    assert!(
        close3(moved_com_vel, saved_com_vel, 1e-2),
        "读档续跑不应丢失质心速度: {moved_com_vel:?} vs {saved_com_vel:?}"
    );
    let com_delta = [0, 1, 2].map(|i| moved_oc.center[i] - saved_oc.center[i]);
    assert!(close3(com_delta, saved_com_vel.map(|v| v * 0.4), 0.1));
}
