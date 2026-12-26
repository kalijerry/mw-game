//! 从训练局公开接口核对三种器材、观察权限、逐口许可和数量守恒。

use mw_weapon_training::{
    Aim, Cell, Device, Gate, Ledger, Outcome::*, Policy, Reject, Role, Select, Side, Supply,
    Training, COOLDOWN_TICKS, FLIGHT_TICKS, SIGHT_TICKS,
};

const BUOY: Cell = [80_000_000_001, 8, -40_000_000_003];
const WALL: Cell = [80_000_000_000, 8, -40_000_000_003];

fn total(t: &Training) -> u32 {
    let ledger = t.ledger();
    ledger.left + ledger.right + ledger.chest + ledger.fired
}

#[test]
fn every_device_requires_fresh_confirmation_and_manual_loading() {
    for device in [Device::Handheld, Device::Wall, Device::Twin] {
        let mut t = Training::new(device, 1, 1);
        let gunner = t.take_seat(Role::Gunner);
        let count = if device == Device::Twin { 3 } else { 2 };
        assert_eq!(total(&t), count);
        assert_eq!(t.device(), device);
        t.aim_at(Some(BUOY));
        let fire =
            |t: &mut Training, id| t.fire(gunner, id, Aim::Direct, Select::Left, Policy::Ready);
        t.set_gate(Side::Left, Gate::Forbidden);
        assert_eq!(fire(&mut t, 1), Ok([Forbidden, Skipped]));
        t.set_gate(Side::Left, Gate::Open);
        assert_eq!(fire(&mut t, 1), Err(Reject::StaleRequest));
        assert_eq!(fire(&mut t, 2), Ok([Fired, Skipped]));
        assert_eq!(fire(&mut t, 3), Ok([Empty, Skipped]));
        assert_eq!(
            t.load(gunner, 4, Side::Left, Supply::Rack),
            Err(Reject::NoSupply)
        );
        assert_eq!(t.load(gunner, 5, Side::Left, Supply::Box), Ok(()));
        assert_eq!(
            t.load(gunner, 5, Side::Left, Supply::Box),
            Err(Reject::StaleRequest)
        );
        assert_eq!(fire(&mut t, 6), Ok([Cooling, Skipped]));
        t.advance_to(COOLDOWN_TICKS).unwrap();
        assert_eq!(t.ledger().fired, 1);
        assert_eq!(t.ledger().chest, 0);
        assert_eq!(fire(&mut t, 7), Ok([Fired, Skipped]));
        assert_eq!(
            t.load(gunner, 8, Side::Left, Supply::Box),
            Err(Reject::NoSupply)
        );
        if device != Device::Twin {
            assert!(!t.loaded(Side::Right));
            assert_eq!(
                t.load(gunner, 9, Side::Right, Supply::Box),
                Err(Reject::NoOutlet)
            );
            assert_eq!(
                t.fire(gunner, 10, Aim::Direct, Select::Right, Policy::Ready),
                Err(Reject::NoOutlet)
            );
        }
        assert_eq!(total(&t), count);
    }
}

#[test]
fn observer_only_marks_fresh_sight_and_never_controls_the_gunner() {
    let mut t = Training::new(Device::Twin, 2, 1);
    let gunner = t.take_seat(Role::Gunner);
    let observer = t.take_seat(Role::Observer);
    t.observe(Some(BUOY));
    let mark = t.designate(observer).unwrap();
    assert_eq!(mark.sighting(), (BUOY, 0));
    assert_eq!(t.designate(gunner), Err(Reject::Unauthorized));
    let marked = |t: &mut Training, seat, id, mark| {
        t.fire(seat, id, Aim::Marked(mark), Select::Both, Policy::Ready)
    };
    assert_eq!(marked(&mut t, observer, 1, mark), Err(Reject::Unauthorized));
    assert_eq!(
        t.load(observer, 2, Side::Left, Supply::Box),
        Err(Reject::Unauthorized)
    );
    t.observe(None);
    t.set_target(Some(WALL));
    assert_eq!(t.last_seen(), Some((BUOY, 0)));
    assert_eq!(marked(&mut t, gunner, 1, mark), Ok([LostSight; 2]));
    // 同一拍同一格恢复目视，旧点名也不能重新变成有效输入。
    t.observe(Some(BUOY));
    let fresh = t.designate(observer).unwrap();
    assert_ne!(mark, fresh);
    assert_eq!(marked(&mut t, gunner, 2, mark), Ok([LostSight; 2]));
    t.advance_to(SIGHT_TICKS).unwrap();
    assert_eq!(t.last_seen(), Some((BUOY, SIGHT_TICKS)));
    assert_eq!(t.designate(observer), Err(Reject::NoSight));
    assert_eq!(marked(&mut t, gunner, 3, fresh), Ok([LostSight; 2]));
    t.observe(Some(WALL));
    let current = t.designate(observer).unwrap();
    t.aim_at(Some(WALL));
    assert!(t.leave(observer));
    assert_eq!(t.last_seen(), None);
    assert_eq!(marked(&mut t, gunner, 4, current), Ok([LostSight; 2]));
    assert_eq!(t.ledger().fired, 0);
    assert_eq!(
        t.fire(gunner, 5, Aim::Direct, Select::Both, Policy::Ready),
        Ok([Fired; 2])
    );
}

#[test]
fn one_obstructed_outlet_never_queues_a_late_shot() {
    let mut t = Training::new(Device::Twin, 2, 0);
    let g = t.take_seat(Role::Gunner);
    t.aim_at(Some(BUOY));
    t.set_gate(Side::Left, Gate::Blocked(WALL));
    let fire = |t: &mut Training, id, policy| t.fire(g, id, Aim::Direct, Select::Both, policy);
    assert_eq!(
        fire(&mut t, 1, Policy::Together),
        Ok([Blocked(WALL), Waiting])
    );
    assert_eq!(
        fire(&mut t, 2, Policy::default()),
        Ok([Blocked(WALL), Fired])
    );
    t.set_gate(Side::Left, Gate::Open);
    assert_eq!(fire(&mut t, 1, Policy::Together), Err(Reject::StaleRequest));
    let impacts = t.advance_to(FLIGHT_TICKS).unwrap();
    assert_eq!(impacts.len(), 1);
    assert_eq!(impacts[0].side, Side::Right);
    assert_eq!(fire(&mut t, 3, Policy::Together), Ok([Waiting, Unloaded]));
    assert_eq!(t.load(g, 4, Side::Right, Supply::Rack), Ok(()));
    assert_eq!(
        t.load(g, 5, Side::Right, Supply::Rack),
        Err(Reject::AlreadyLoaded)
    );
    assert_eq!(fire(&mut t, 5, Policy::Together), Err(Reject::StaleRequest));
    assert_eq!(total(&t), 4);
    assert_eq!(t.ledger().fired, 1);
    assert_eq!(fire(&mut t, 6, Policy::Together), Ok([Fired; 2]));
    assert_eq!(total(&t), 4);
}

#[test]
fn delayed_commands_and_departures_cannot_reuse_the_seat_or_refund_a_flight() {
    let mut t = Training::new(Device::Wall, 2, 1);
    let first = t.take_seat(Role::Gunner);
    t.aim_at(Some(BUOY));
    t.set_target(Some(BUOY));
    let fire = |t: &mut Training, seat| t.fire(seat, 1, Aim::Direct, Select::Both, Policy::Ready);
    assert_eq!(fire(&mut t, first), Ok([Fired, Skipped]));
    assert_eq!(fire(&mut t, first), Err(Reject::StaleRequest));
    assert!(t.leave(first));
    assert_eq!(fire(&mut t, first), Err(Reject::Unauthorized));
    let next = t.take_seat(Role::Gunner);
    assert_ne!(first.generation(), next.generation());
    assert!(!t.leave(first));
    assert_eq!(
        t.load(first, 2, Side::Left, Supply::Box),
        Err(Reject::Unauthorized)
    );
    assert_eq!(fire(&mut t, next), Ok([LostSight, Skipped]));
    assert_eq!(
        t.ledger(),
        Ledger {
            left: 1,
            right: 0,
            chest: 1,
            fired: 1,
            flying: 1,
            flipped: 0
        }
    );
    let hits = t.advance_to(FLIGHT_TICKS).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].gunner, first);
    assert_eq!(hits[0].request, 1);
    assert!(hits[0].flipped);
    assert_eq!(t.ledger().fired, 1);
    assert_eq!(t.ledger().flipped, 1);
    assert_eq!(total(&t), 3);
}

#[test]
fn arrivals_depend_on_game_time_and_the_true_target_not_frame_count() {
    let mut t = Training::new(Device::Twin, 1, 0);
    let g = t.take_seat(Role::Gunner);
    t.aim_at(Some(BUOY));
    t.fire(g, 1, Aim::Direct, Select::Left, Policy::Ready)
        .unwrap();
    assert!(t.advance_to(1).unwrap().is_empty());
    t.aim_at(Some(WALL));
    t.fire(g, 2, Aim::Direct, Select::Right, Policy::Ready)
        .unwrap();
    t.set_target(Some(BUOY));
    assert_eq!(t.ledger().flying, 2);
    let mut split = t.clone();
    let all = t.advance_to(20).unwrap();
    let mut parts = split.advance_to(FLIGHT_TICKS).unwrap();
    assert_eq!(parts.len(), 1);
    assert!(split.advance_to(FLIGHT_TICKS).unwrap().is_empty());
    parts.extend(split.advance_to(20).unwrap());
    assert_eq!(parts, all);
    assert_eq!(split, t);
    assert_eq!(all.len(), 2);
    assert_eq!((all[0].at, all[0].flipped), (FLIGHT_TICKS, true));
    assert_eq!((all[1].at, all[1].flipped), (FLIGHT_TICKS + 1, false));
    assert_eq!(t.advance_to(19), Err(Reject::TimeReversed));
    assert_eq!(split, t);
    assert_eq!(t.ledger().flying, 0);
    assert_eq!(t.ledger().flipped, 1);
    assert_eq!(total(&t), 2);
}

#[test]
fn overflowing_the_game_clock_keeps_both_chambers_intact() {
    let mut t = Training::new(Device::Twin, u16::MAX, u16::MAX);
    let gunner = t.take_seat(Role::Gunner);
    t.aim_at(Some(BUOY));
    t.advance_to(u64::MAX).unwrap();
    let before = t.ledger();
    assert_eq!(total(&t), 3 * u32::from(u16::MAX));
    assert_eq!(
        t.fire(gunner, 1, Aim::Direct, Select::Both, Policy::Together),
        Err(Reject::TimeOverflow)
    );
    assert_eq!(t.ledger(), before);
    assert!(t.loaded(Side::Left) && t.loaded(Side::Right));
}
