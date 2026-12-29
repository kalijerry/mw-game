//! `Fleet::spawn_loose`：边界校验、原子性不污染 `Spaces`、`LOOSE_MOST` 上限与偏移簇落定。
mod common;

use common::{Yard, FLOOR};
use mw_fleet::{Stop, LOOSE_CELLS, LOOSE_MOST};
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

#[test]
fn rejects_invalid_cells_and_poses_without_mutating_spaces() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    let stone = y.id("base:stone");
    let valid_pose = Pose {
        at: [0.0, f64::from(FLOOR + 12), 0.0],
        turn: Quat::IDENTITY,
        velocity: [3.0, 0.0, 0.0],
        spin: [0.0; 3],
    };
    let one = [(BlockPos::new(0, 0, 0), sand)];
    let before_next = y.spaces.next_key();

    assert_eq!(
        y.fleet
            .spawn_loose(&mut y.spaces, &y.catalog, &[], &valid_pose),
        Err(Stop::Empty)
    );
    let too_many: Vec<_> = (0..=LOOSE_CELLS as i32)
        .map(|i| (BlockPos::new(coord(i), 0, 0), sand))
        .collect();
    assert_eq!(
        y.fleet
            .spawn_loose(&mut y.spaces, &y.catalog, &too_many, &valid_pose),
        Err(Stop::TooMany)
    );
    let conflict = [
        (BlockPos::new(0, 0, 0), sand),
        (BlockPos::new(0, 0, 0), stone),
    ];
    assert_eq!(
        y.fleet
            .spawn_loose(&mut y.spaces, &y.catalog, &conflict, &valid_pose),
        Err(Stop::OutOfRange)
    );
    assert_eq!(
        y.fleet.spawn_loose(
            &mut y.spaces,
            &y.catalog,
            &[(BlockPos::new(0, 0, 0), AIR)],
            &valid_pose
        ),
        Err(Stop::OutOfRange)
    );
    assert_eq!(
        y.fleet.spawn_loose(
            &mut y.spaces,
            &y.catalog,
            &[(BlockPos::new(40_000, 0, 0), sand)],
            &valid_pose
        ),
        Err(Stop::OutOfRange)
    );
    let apart = [
        (BlockPos::new(0, 0, 0), sand),
        (BlockPos::new(4, 0, 0), sand),
    ];
    assert_eq!(
        y.fleet
            .spawn_loose(&mut y.spaces, &y.catalog, &apart, &valid_pose),
        Err(Stop::OutOfRange)
    );
    let unknown = [(BlockPos::new(0, 0, 0), BlockId(u32::MAX - 1))];
    assert_eq!(
        y.fleet
            .spawn_loose(&mut y.spaces, &y.catalog, &unknown, &valid_pose),
        Err(Stop::OutOfRange)
    );

    let bad_poses = [
        Pose {
            at: [f64::NAN, 10.0, 0.0],
            ..valid_pose
        },
        Pose {
            at: [0.0, 300_000.0, 0.0],
            ..valid_pose
        },
        Pose {
            at: [f64::MAX, 10.0, 0.0],
            ..valid_pose
        },
        Pose {
            velocity: [f64::INFINITY, 0.0, 0.0],
            ..valid_pose
        },
        Pose {
            spin: [0.0, f64::NAN, 0.0],
            ..valid_pose
        },
        Pose {
            turn: Quat([0.0; 4]),
            ..valid_pose
        },
        Pose {
            turn: Quat([1e-5, 0.0, 0.0, 0.0]),
            ..valid_pose
        },
        Pose {
            turn: Quat([f64::NAN, 0.0, 0.0, 1.0]),
            ..valid_pose
        },
    ];
    for bad in &bad_poses {
        assert_eq!(
            y.fleet.spawn_loose(&mut y.spaces, &y.catalog, &one, bad),
            Err(Stop::OutOfRange),
            "bad={bad:?}"
        );
    }
    assert_eq!(y.spaces.next_key(), before_next);
    assert!(y.fleet.is_empty());
}

#[test]
fn deduplicates_identical_cells_and_enforces_loose_most() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    let pose = Pose {
        at: [0.0, f64::from(FLOOR + 12), 0.0],
        turn: Quat::IDENTITY,
        velocity: [0.0; 3],
        spin: [0.0; 3],
    };
    let dup = [
        (BlockPos::new(0, 0, 0), sand),
        (BlockPos::new(0, 0, 0), sand),
    ];
    let first = y
        .fleet
        .spawn_loose(&mut y.spaces, &y.catalog, &dup, &pose)
        .unwrap();
    assert_eq!(y.spaces.get(first).unwrap().cells().len(), 1);

    let one = [(BlockPos::new(0, 0, 0), sand)];
    for i in 1..LOOSE_MOST {
        let p = Pose {
            at: [f64::from(i as i32 * 2), f64::from(FLOOR + 12), 0.0],
            ..pose
        };
        y.fleet
            .spawn_loose(&mut y.spaces, &y.catalog, &one, &p)
            .unwrap();
    }
    let next_before_busy = y.spaces.next_key();
    assert_eq!(
        y.fleet.spawn_loose(&mut y.spaces, &y.catalog, &one, &pose),
        Err(Stop::Busy)
    );
    assert_eq!(y.spaces.next_key(), next_before_busy);
}

#[test]
fn offset_cluster_lands_at_pose_relative_world_cells() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    let pose = Pose {
        at: [4.0, f64::from(FLOOR + 8), 2.0],
        turn: Quat::IDENTITY,
        velocity: [0.0; 3],
        spin: [0.0; 3],
    };
    let cells = [
        (BlockPos::new(2, 0, 1), sand),
        (BlockPos::new(3, 0, 1), sand),
    ];
    let key = y
        .fleet
        .spawn_loose(&mut y.spaces, &y.catalog, &cells, &pose)
        .unwrap();
    let free = |b| b == AIR;
    let mut parked = 0;
    for _ in 0..80 {
        y.run(0.1);
        let c = y
            .fleet
            .clear_wrecks(&mut y.world, &mut y.spaces, &y.catalog, &free);
        parked += c.parked.len();
        assert!(c.lost.is_empty());
        if y.fleet.is_empty() {
            break;
        }
    }
    assert!(y.fleet.is_empty(), "剩余姿态={:?}", y.fleet.pose(key));
    assert_eq!(parked, 1);
    assert_eq!(y.block(6, FLOOR + 1, 3), sand);
    assert_eq!(y.block(7, FLOOR + 1, 3), sand);
}
