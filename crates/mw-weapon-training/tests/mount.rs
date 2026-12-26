//! 同一训练局跨平台换装、逐口复查与交接反例。

use mw_coord::{Coord, HORIZONTAL_LIMIT};
use mw_weapon_training::mount::{Heading, Mount, MountError, Points, Pose};
use mw_weapon_training::{
    Aim, Cell, Device, Gate, Outcome, Policy, Reject, Role, Select, Side, Supply, Training,
    FLIGHT_TICKS,
};

const SHORE: Pose = Pose::Shore {
    origin: [0; 3],
    heading: Heading::North,
};
const TANK: Pose = Pose::Tank {
    origin: [8, 2, 6],
    heading: Heading::East,
    pitch: 1,
};
const SHIP: Pose = Pose::Ship {
    origin: [3, 1, 7],
    heading: Heading::South,
    roll: -1,
};
const TARGET: Cell = [2, 2, -12];

#[test]
fn three_platforms_and_distant_cells() {
    assert_eq!(
        SHORE.points(),
        Ok(Points {
            left: [0, 1, 0],
            right: [4, 2, 0],
            eye: [0, 5, 0]
        })
    );
    assert_eq!(
        TANK.points(),
        Ok(Points {
            left: [8, 4, 6],
            right: [8, 5, 10],
            eye: [7, 7, 6]
        })
    );
    assert_eq!(
        SHIP.points(),
        Ok(Points {
            left: [3, 3, 7],
            right: [-1, 2, 7],
            eye: [2, 7, 7]
        })
    );
    let far = HORIZONTAL_LIMIT - 1;
    let y = Coord::MAX - 5;
    let pose = Pose::Shore {
        origin: [far, y, -far + 4],
        heading: Heading::West,
    };
    assert_eq!(pose.points().unwrap().right, [far, y + 2, -far]);
    assert_eq!(pose.points().unwrap().eye, [far, Coord::MAX, -far + 4]);
}

#[test]
fn invalid_pose_does_not_partially_replace_a_mount() {
    let mut mount = Mount::new(Training::new(Device::Twin, 1, 1));
    let shore = mount.install(SHORE).unwrap();
    let gunner = mount.attached_mut().unwrap().take_seat(Role::Gunner);
    for origin in [
        [0, Coord::MAX - 4, 0],
        [HORIZONTAL_LIMIT - 3, 0, 0],
        [Coord::MIN, 0, 0],
    ] {
        assert_eq!(
            mount.install(Pose::Shore {
                origin,
                heading: Heading::North
            }),
            Err(MountError::OutOfBounds)
        );
    }
    assert_eq!(
        mount.install(Pose::Ship {
            origin: [0; 3],
            heading: Heading::North,
            roll: i8::MIN
        }),
        Err(MountError::InvalidTilt)
    );
    assert_eq!(mount.update_pose(TANK), Err(MountError::InstallRequired));
    assert_eq!(
        mount.update_pose(Pose::Shore {
            origin: [1, 0, 0],
            heading: Heading::North
        }),
        Err(MountError::InstallRequired)
    );
    assert_eq!(mount.points(), Some(shore));
    assert!(mount.attached_mut().unwrap().leave(gunner));
}

#[test]
fn handover_preserves_ammunition_but_not_permission() {
    let mut mount = Mount::new(Training::new(Device::Twin, 1, 2));
    mount.install(SHORE).unwrap();
    mount.set_target(Some(TARGET));
    let training = mount.attached_mut().unwrap();
    let observer = training.take_seat(Role::Observer);
    let gunner = training.take_seat(Role::Gunner);
    training.observe(Some(TARGET));
    let mark = training.designate(observer).unwrap();
    let wall = [0, 1, -1];
    training.set_gate(Side::Left, Gate::Blocked(wall));
    training.set_gate(Side::Right, Gate::Open);
    assert_eq!(
        training.fire(gunner, 1, Aim::Marked(mark), Select::Both, Policy::Ready),
        Ok([Outcome::Blocked(wall), Outcome::Fired])
    );
    let after = training.ledger();
    mount.install(TANK).unwrap();
    let training = mount.attached_mut().unwrap();
    assert_eq!(training.ledger(), after);
    assert_eq!(training.designate(observer), Err(Reject::Unauthorized));
    assert_eq!(
        training.fire(gunner, 2, Aim::Marked(mark), Select::Both, Policy::Ready),
        Err(Reject::Unauthorized)
    );
    assert_eq!(
        training.load(gunner, 3, Side::Right, Supply::Box),
        Err(Reject::Unauthorized)
    );
    let spotter = training.take_seat(Role::Observer);
    assert_eq!(
        training.load(spotter, 1, Side::Right, Supply::Box),
        Err(Reject::Unauthorized)
    );
    assert_eq!(training.ledger(), after);
    let driver = training.take_seat(Role::Gunner);
    training.load(driver, 1, Side::Right, Supply::Box).unwrap();
    assert_eq!(
        training.load(driver, 1, Side::Right, Supply::Box),
        Err(Reject::StaleRequest)
    );
    let loaded = training.ledger();
    assert_eq!(
        (loaded.left, loaded.right, loaded.chest, loaded.fired),
        (1, 1, 1, 1)
    );
    mount.install(SHIP).unwrap();
    let training = mount.attached_mut().unwrap();
    assert_eq!(training.ledger(), loaded);
    assert!(training.loaded(Side::Right));
    let sailor = training.take_seat(Role::Gunner);
    assert_eq!(
        training.load(sailor, 1, Side::Right, Supply::Box),
        Err(Reject::AlreadyLoaded)
    );
    assert_eq!(
        training.fire(sailor, 2, Aim::Marked(mark), Select::Both, Policy::Ready),
        Ok([Outcome::LostSight; 2])
    );
    training.aim_at(Some(TARGET));
    assert_eq!(
        training.fire(sailor, 3, Aim::Direct, Select::Both, Policy::Ready),
        Ok([Outcome::Forbidden; 2])
    );
    training.set_gate(Side::Right, Gate::Open);
    assert_eq!(
        training.fire(sailor, 4, Aim::Direct, Select::Both, Policy::Ready),
        Ok([Outcome::Forbidden, Outcome::Cooling])
    );
    assert_eq!(training.ledger(), loaded);
    mount.detach();
    assert_eq!(mount.points(), None);
    assert!(mount.attached_mut().is_none());
    assert_eq!(mount.update_pose(SHIP), Err(MountError::InstallRequired));
    let hits = mount.advance_to(FLIGHT_TICKS).unwrap();
    assert_eq!(hits.len(), 1);
    assert!(hits[0].flipped);
    assert_eq!(hits[0].gunner, gunner);
    mount.install(SHIP).unwrap();
    let training = mount.attached_mut().unwrap();
    assert!(!training.leave(sailor));
    let next = training.take_seat(Role::Gunner);
    training.set_gate(Side::Right, Gate::Open);
    assert!(training.advance_to(10).unwrap().is_empty());
    assert_eq!(training.ledger().fired, 1);
    assert_eq!(
        training.fire(next, 1, Aim::Direct, Select::Both, Policy::Ready),
        Ok([Outcome::LostSight; 2])
    );
}

#[test]
fn roll_invalidates_sight_and_requires_fresh_per_outlet_checks() {
    let mut mount = Mount::new(Training::new(Device::Twin, 1, 0));
    mount.install(SHIP).unwrap();
    let training = mount.attached_mut().unwrap();
    let observer = training.take_seat(Role::Observer);
    let gunner = training.take_seat(Role::Gunner);
    training.observe(Some(TARGET));
    training.aim_at(Some(TARGET));
    training.set_gate(Side::Left, Gate::Open);
    let mark = training.designate(observer).unwrap();
    let pose = Pose::Ship {
        origin: [3, 1, 7],
        heading: Heading::South,
        roll: 1,
    };
    let points = mount.update_pose(pose).unwrap();
    assert_eq!(points.left, [3, 1, 7]);
    let training = mount.attached_mut().unwrap();
    assert_eq!(training.designate(observer), Err(Reject::NoSight));
    assert_eq!(
        training.fire(gunner, 1, Aim::Direct, Select::Both, Policy::Ready),
        Ok([Outcome::LostSight; 2])
    );
    training.observe(Some(TARGET));
    assert_eq!(
        training.fire(gunner, 2, Aim::Marked(mark), Select::Both, Policy::Ready),
        Ok([Outcome::LostSight; 2])
    );
    let fresh = training.designate(observer).unwrap();
    training.set_gate(Side::Right, Gate::Open);
    assert_eq!(
        training.fire(gunner, 3, Aim::Marked(fresh), Select::Both, Policy::Ready),
        Ok([Outcome::Forbidden, Outcome::Fired])
    );
}
