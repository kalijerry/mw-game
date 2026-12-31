//! 集成核对器材装配、架体姿态、视线射路、训练局发射与演练回放的接线。

use mw_coord::{Coord, HORIZONTAL_LIMIT};
use mw_weapon_training::assembly::{AssemblyError, Fault, Kit, Layout};
use mw_weapon_training::drill::{replay, trial, Disconnect, Obstacle, Route};
use mw_weapon_training::mount::{Heading, Mount, MountError, Pose};
use mw_weapon_training::sight::{gate, trace, visible, Trace, Voxel, MAX_SPAN};
use mw_weapon_training::{
    Aim, Cell, Device, Gate, Outcome::*, Policy, Reject::*, Role, Select, Side, Supply, Training,
    COOLDOWN_TICKS, FLIGHT_TICKS, SIGHT_TICKS,
};

fn total_rounds(t: &Training) -> u32 {
    let l = t.ledger();
    l.left + l.right + l.chest + l.fired
}

#[test]
fn kit_empty_mismatch_and_fault_priority_wire_cleanly() {
    let mut empty = Kit::default();
    assert_eq!(empty.device(), None);
    assert_eq!(
        (empty.fault(Side::Left), empty.fault(Side::Right)),
        (None, None)
    );
    assert_eq!(empty.eight_rounds(), Err(AssemblyError::Empty));
    assert_eq!(
        empty.set_installed(Side::Left, 1, false),
        Err(AssemblyError::Empty)
    );
    assert_eq!(
        empty.set_reversed(Side::Left, 1, true),
        Err(AssemblyError::Empty)
    );

    let mut wall = Training::new(Device::Wall, 2, 1);
    assert_eq!(
        empty.apply_gates(&mut wall, [Gate::Open; 2]),
        Err(AssemblyError::Empty)
    );

    let mut kit = Kit::new();
    kit.build(Layout::Wall).unwrap();
    assert_eq!(
        kit.set_installed(Side::Left, 1, false),
        Err(AssemblyError::NoSlot)
    );
    assert_eq!(
        kit.set_reversed(Side::Left, 1, true),
        Err(AssemblyError::NoSlot)
    );
    assert!(kit.dismantle());

    kit.build(Layout::Twin).unwrap();
    wall.set_gate(Side::Left, Gate::Blocked([1, 0, 0]));
    assert_eq!(
        kit.apply_gates(&mut wall, [Gate::Open; 2]),
        Err(AssemblyError::WrongDevice)
    );
    let g = wall.take_seat(Role::Gunner);
    wall.aim_at(Some([2, 0, 0]));
    assert_eq!(
        wall.fire(g, 1, Aim::Direct, Select::Left, Policy::Ready),
        Ok([Blocked([1, 0, 0]), Skipped])
    );

    // 同一侧先出现远端反装、再拆近端导轨时，先报离核心更近的缺失故障。
    kit.set_reversed(Side::Right, 2, true).unwrap();
    kit.set_installed(Side::Right, 1, false).unwrap();
    assert_eq!(kit.fault(Side::Right), Some(Fault::Missing(1)));
    assert_eq!(kit.ready(), [true, false]);
    kit.set_installed(Side::Right, 1, true).unwrap();
    assert_eq!(kit.fault(Side::Right), Some(Fault::Reversed(2)));
    // 拆下反装节再补回时默认恢复正向。
    kit.set_installed(Side::Right, 2, false).unwrap();
    kit.set_installed(Side::Right, 2, true).unwrap();
    assert_eq!((kit.fault(Side::Right), kit.ready()), (None, [true, true]));
}

#[test]
fn kit_mount_sight_and_training_wire_at_distant_coords() {
    let mut kit = Kit::new();
    kit.build(Layout::Twin).unwrap();
    let mut mount = Mount::new(kit.eight_rounds().unwrap());

    let far_x = HORIZONTAL_LIMIT - 20;
    let far_z = -HORIZONTAL_LIMIT + 20;
    let origin = [far_x, 0, far_z];
    let target: Cell = [far_x + 12, 1, far_z];
    let wall: Cell = [far_x + 4, 1, far_z];
    let pose = Pose::Ship {
        origin,
        heading: Heading::East,
        roll: 0,
    };
    let pts = mount.install(pose).unwrap();
    assert_eq!(pts.left, [far_x, 1, far_z]);
    assert_eq!(pts.right, [far_x, 2, far_z + 4]);
    assert_eq!(pts.eye, [far_x, 5, far_z]);

    let query = |c: Cell| match c {
        c if c == wall => Voxel::Solid,
        c if c == [far_x + 6, 2, far_z + 2] => Voxel::Forbidden,
        _ => Voxel::Air,
    };
    let gates = [
        gate(pts.left, target, query),
        gate(pts.right, target, query),
    ];
    assert_eq!(gates, [Gate::Blocked(wall), Gate::Forbidden]);
    assert!(visible(pts.eye, target, query));

    let t = mount.attached_mut().unwrap();
    let obs = t.take_seat(Role::Observer);
    let gun = t.take_seat(Role::Gunner);
    kit.apply_gates(t, gates).unwrap();
    t.set_target(Some(target));
    t.observe(Some(target));
    let mark = t.designate(obs).unwrap();
    assert_eq!(
        t.fire(gun, 1, Aim::Marked(mark), Select::Both, Policy::Ready),
        Ok([Blocked(wall), Forbidden])
    );

    // 未载入或超跨度追踪结果都应映射为禁射且不扣弹。
    let far_target: Cell = [far_x - (MAX_SPAN as Coord) - 1, 1, far_z];
    assert_eq!(trace(pts.left, far_target, query), Trace::Unverified);
    let unknown = gate(pts.left, target, |c| {
        if c == wall {
            Voxel::Unknown
        } else {
            Voxel::Air
        }
    });
    assert_eq!(unknown, Gate::Forbidden);

    // 同一船体变姿保留席位和请求序号，但清空目视与许可。
    let tilted = Pose::Ship {
        origin,
        heading: Heading::East,
        roll: 1,
    };
    mount.update_pose(tilted).unwrap();
    let t = mount.attached_mut().unwrap();
    assert_eq!(t.designate(obs), Err(NoSight));
    assert_eq!(
        t.fire(gun, 1, Aim::Marked(mark), Select::Both, Policy::Ready),
        Err(StaleRequest)
    );
    assert_eq!(
        t.fire(gun, 2, Aim::Direct, Select::Both, Policy::Ready),
        Ok([LostSight; 2])
    );

    // 非法倾角和跨边界安装均不覆盖当前挂载点。
    let bad_tilt = Pose::Ship {
        origin,
        heading: Heading::East,
        roll: 2,
    };
    let oob_x = Pose::Shore {
        origin: [HORIZONTAL_LIMIT, 0, 0],
        heading: Heading::North,
    };
    let oob_y = Pose::Shore {
        origin: [0, Coord::MAX - 4, 0],
        heading: Heading::North,
    };
    assert_eq!(mount.update_pose(bad_tilt), Err(MountError::InvalidTilt));
    assert_eq!(mount.install(oob_x), Err(MountError::OutOfBounds));
    assert_eq!(mount.install(oob_y), Err(MountError::OutOfBounds));
    assert_eq!(mount.points(), Some(tilted.points().unwrap()));
}

#[test]
fn mount_new_revokes_previous_control_but_preserves_in_flight_shot() {
    let mut t = Training::new(Device::Twin, 1, 1);
    let target: Cell = [10, 1, -10];
    let obs = t.take_seat(Role::Observer);
    let gun = t.take_seat(Role::Gunner);
    t.set_target(Some(target));
    t.observe(Some(target));
    let mark = t.designate(obs).unwrap();
    assert_eq!(
        t.fire(gun, 1, Aim::Marked(mark), Select::Left, Policy::Ready),
        Ok([Fired, Skipped])
    );

    let mut mount = Mount::new(t);
    assert_eq!(mount.points(), None);
    assert!(mount.attached_mut().is_none());
    let hits = mount.advance_to(FLIGHT_TICKS).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!((hits[0].side, hits[0].flipped), (Side::Left, true));

    let shore = Pose::Shore {
        origin: [0; 3],
        heading: Heading::North,
    };
    mount.install(shore).unwrap();
    let t = mount.attached_mut().unwrap();
    assert_eq!(t.designate(obs), Err(Unauthorized));
    assert_eq!(
        t.fire(gun, 2, Aim::Direct, Select::Right, Policy::Ready),
        Err(Unauthorized)
    );
    assert_eq!(
        (t.ledger().fired, t.ledger().flipped, total_rounds(t)),
        (1, 1, 3)
    );
}

#[test]
fn together_policy_cooling_clock_overflow_and_step_determinism() {
    let mut t = Training::new(Device::Twin, 2, 0);
    let g = t.take_seat(Role::Gunner);
    let target: Cell = [20, 2, -20];
    t.set_target(Some(target));
    t.aim_at(Some(target));

    assert_eq!(
        t.fire(g, 1, Aim::Direct, Select::Left, Policy::Together),
        Ok([Fired, Skipped])
    );
    t.load(g, 2, Side::Left, Supply::Rack).unwrap();
    assert_eq!(
        t.fire(g, 3, Aim::Direct, Select::Both, Policy::Together),
        Ok([Cooling, Waiting])
    );
    assert_eq!(t.ledger().fired, 1);
    assert!(t.loaded(Side::Right));

    let mut fine = t.clone();
    let coarse_hits = t.advance_to(COOLDOWN_TICKS + FLIGHT_TICKS).unwrap();
    let mut fine_hits = Vec::new();
    for tick in 1..=(COOLDOWN_TICKS + FLIGHT_TICKS) {
        fine_hits.extend(fine.advance_to(tick).unwrap());
    }
    assert_eq!((fine_hits, fine), (coarse_hits.clone(), t.clone()));
    assert_eq!(coarse_hits.len(), 1);
    assert!(coarse_hits[0].flipped);

    // u64::MAX - 1 无法容纳 FLIGHT_TICKS，发射被拒且不退还请求号。
    t.advance_to(u64::MAX - 1).unwrap();
    let before = t.ledger();
    assert_eq!(
        t.fire(g, 4, Aim::Direct, Select::Both, Policy::Ready),
        Err(TimeOverflow)
    );
    assert_eq!(t.ledger(), before);
    assert!(t.loaded(Side::Left) && t.loaded(Side::Right));
    assert_eq!(
        t.fire(g, 4, Aim::Direct, Select::Both, Policy::Ready),
        Err(StaleRequest)
    );

    // 观察员失权后旧点名与离席通知均被拒绝。
    let mut obs_game = Training::new(Device::Wall, 1, 0);
    let obs = obs_game.take_seat(Role::Observer);
    obs_game.observe(Some(target));
    let mark = obs_game.designate(obs).unwrap();
    obs_game.advance_to(SIGHT_TICKS - 1).unwrap();
    assert_eq!(obs_game.designate(obs), Ok(mark));
    obs_game.advance_to(SIGHT_TICKS).unwrap();
    assert_eq!(obs_game.designate(obs), Err(NoSight));
    assert!(obs_game.leave(obs) && !obs_game.leave(obs));
    assert_eq!(obs_game.designate(obs), Err(Unauthorized));
}

#[test]
fn drill_together_before_disconnect_without_manual_and_invalid_origin() {
    let route = Route {
        wall: Policy::Together,
        disconnect: Disconnect::Before,
        manual: false,
    };
    let [clear, wall, island, rail, outage, reconnect] = replay(route).unwrap();
    assert_eq!(wall.confirmation, Some(Ok([Blocked([3, 1, -4]), Waiting])));
    assert!(wall.impacts.is_empty());
    assert_eq!(island.confirmation, Some(Ok([LostSight; 2])));
    assert_eq!(
        (rail.confirmation, rail.probe),
        (None, Some(Err(Unauthorized)))
    );
    assert!(rail.impacts.is_empty());
    assert_eq!(outage.confirmation, None);
    assert_eq!(
        (
            clear.ledger.flipped,
            reconnect.ledger.flipped,
            reconnect.ledger.fired
        ),
        (1, 1, 1)
    );
    let oob = Pose::Shore {
        origin: [HORIZONTAL_LIMIT + 1, 0, 0],
        heading: Heading::North,
    };
    assert_eq!(trial(Layout::Twin, oob, Obstacle::Clear), Err(InvalidSetup));
}
