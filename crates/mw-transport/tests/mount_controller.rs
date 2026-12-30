//! 坐骑与载具多乘员状态机控制器确定性集成测试。

use mw_coord::Coord;
use mw_transport::mount_controller::{
    CaravanChain, ChainError, GliderController, GliderFlightMode, OxygenStatus, SeatError,
    SeatRoster, ShellOxygenController, DEFAULT_OXYGEN_MAX_MS,
};
use mw_transport::sky_aqua_mount::{
    DashOutcome, GliderError, HarnessColor, ShellVariant, GLIDER_DECK_TOP_MM, GLIDER_SEAT_CAP,
    SHELL_DASH_CHARGE_MS,
};
use mw_transport::vessel_roster::{MountSpecies, VesselKind, CARAVAN_MAX_FOLLOWERS};

#[test]
fn seat_roster_board_reorder_promote_and_errors() {
    let mut vessel = SeatRoster::new(VesselKind::HullBoat.seat_capacity());
    assert_eq!(vessel.capacity, 2);
    assert_eq!(vessel.board(10), Ok(0));
    assert_eq!(vessel.board(20), Ok(1));
    assert_eq!(vessel.board(10), Err(SeatError::DuplicateRider));
    assert_eq!(vessel.board(30), Err(SeatError::SeatFull));
    assert_eq!(vessel.pilot(), Some(10));

    assert_eq!(vessel.swap_seats(0, 1), Ok(()));
    assert_eq!(vessel.occupants(), &[20, 10]);
    assert_eq!(vessel.swap_seats(0, 2), Err(SeatError::InvalidSeat));

    assert!(vessel.disembark(20));
    assert_eq!(vessel.pilot(), Some(10));
    assert!(!vessel.disembark(99));

    let mut chest_boat = SeatRoster::new(VesselKind::ChestBoat.seat_capacity());
    assert_eq!(chest_boat.capacity, 1);
    assert_eq!(chest_boat.board(1), Ok(0));
    assert_eq!(chest_boat.board(2), Err(SeatError::SeatFull));

    let mut camel = SeatRoster::new(MountSpecies::DesertCamel.spec().max_riders as usize);
    assert_eq!(camel.capacity, 2);
    assert_eq!(camel.board(100), Ok(0));
    assert_eq!(camel.board_as_pilot(200), Ok(()));
    assert_eq!(camel.occupants(), &[200, 100]);
    assert_eq!(camel.promote_to_pilot(100), Ok(()));
    assert_eq!(camel.occupants(), &[100, 200]);
    assert_eq!(camel.promote_to_pilot(999), Err(SeatError::RiderNotFound));
}

#[test]
fn seat_roster_pack_beast_and_tide_shell_caps() {
    let mut pack_beast = SeatRoster::new(MountSpecies::PackBeast.spec().max_riders as usize);
    assert_eq!(pack_beast.capacity, 0);
    assert_eq!(pack_beast.board(1), Err(SeatError::SeatFull));

    let mut shell = SeatRoster::new(1);
    assert_eq!(shell.capacity, 1);
    assert_eq!(shell.board(7), Ok(0));
    assert_eq!(shell.board(8), Err(SeatError::SeatFull));
}

#[test]
fn glider_controller_pilot_handover_and_hover_platform() {
    let origin: [Coord; 3] = [1_000_000_000_000, 80_000, -2_000_000_000_000];
    let mut glider = GliderController::new(origin);
    assert_eq!(glider.mode(), GliderFlightMode::HoverPlatform);
    assert_eq!(glider.board(1), Err(GliderError::NoHarness));

    let deck_center: [Coord; 3] = [
        origin[0],
        origin[1] + Coord::from(GLIDER_DECK_TOP_MM),
        origin[2],
    ];
    assert!(glider.state.can_stand_on_deck(deck_center));

    let color = HarnessColor::new(5).expect("valid harness color");
    assert_eq!(glider.state.equip_harness(color), None);

    for id in 1..=(GLIDER_SEAT_CAP as u64) {
        assert_eq!(glider.board(id), Ok((id - 1) as usize));
    }
    assert_eq!(glider.board(99), Err(GliderError::SeatFull));
    assert_eq!(glider.board(2), Err(GliderError::DuplicateRider));
    assert_eq!(glider.mode(), GliderFlightMode::Piloted(1));
    assert!(!glider.state.can_stand_on_deck(deck_center));

    assert_eq!(glider.promote_to_pilot(3), Ok(GliderFlightMode::Piloted(3)));
    assert_eq!(glider.state.pilot(), Some(3));

    assert_eq!(glider.disembark(3), GliderFlightMode::Piloted(1));
    assert_eq!(glider.disembark(1), GliderFlightMode::Piloted(2));
    assert_eq!(glider.disembark(2), GliderFlightMode::Piloted(4));
    assert_eq!(glider.disembark(4), GliderFlightMode::HoverPlatform);
    assert!(glider.state.can_stand_on_deck(deck_center));
}

#[test]
fn glider_controller_remove_harness_forces_hover() {
    let mut glider = GliderController::new([0, 64_000, 0]);
    let color = HarnessColor::new(0).expect("valid harness color");
    glider.state.equip_harness(color);
    assert_eq!(glider.board(42), Ok(0));
    assert_eq!(glider.mode(), GliderFlightMode::Piloted(42));

    assert_eq!(glider.remove_harness(), Some(color));
    assert_eq!(glider.mode(), GliderFlightMode::HoverPlatform);
    assert!(glider.roster.occupants().is_empty());
    assert!(glider.state.riders.is_empty());
}

#[test]
fn shell_oxygen_controller_preserves_drains_and_refills() {
    let mut ctrl = ShellOxygenController::new(ShellVariant::Living, DEFAULT_OXYGEN_MAX_MS);
    assert_eq!(ctrl.oxygen_ms, DEFAULT_OXYGEN_MAX_MS);

    assert_eq!(
        ctrl.step_oxygen(true, 10_000),
        OxygenStatus::Draining(5_000)
    );
    assert_eq!(ctrl.step_oxygen(true, 5_000), OxygenStatus::Drowning);

    assert!(ctrl.shell.board(77));
    assert_eq!(
        ctrl.step_oxygen(true, 3_000),
        OxygenStatus::Preserved(DEFAULT_OXYGEN_MAX_MS)
    );

    assert_eq!(
        ctrl.shell
            .step_dash(true, false, true, SHELL_DASH_CHARGE_MS),
        DashOutcome::Ready
    );
    assert!(matches!(
        ctrl.shell.step_dash(false, true, true, 50),
        DashOutcome::Launched { .. }
    ));

    assert_eq!(ctrl.shell.disembark(), Some(77));
    assert_eq!(
        ctrl.step_oxygen(true, 4_000),
        OxygenStatus::Draining(11_000)
    );
    assert_eq!(
        ctrl.step_oxygen(false, 500),
        OxygenStatus::Refilling(13_500)
    );
    assert_eq!(
        ctrl.step_oxygen(false, 1_000),
        OxygenStatus::Refilling(DEFAULT_OXYGEN_MAX_MS)
    );
}

#[test]
fn caravan_chain_cap_cycle_protection_and_detach() {
    let mut chain = CaravanChain::new(100);
    assert!(chain.is_empty());
    assert_eq!(chain.link_follower(101, 101), Err(ChainError::SelfFollow));
    assert_eq!(
        chain.link_follower(101, 999),
        Err(ChainError::UnknownLeader)
    );
    assert_eq!(
        chain.link_follower(100, 101),
        Err(ChainError::DuplicateLink)
    );

    for i in 1..=(CARAVAN_MAX_FOLLOWERS as u64) {
        assert_eq!(chain.link_tail(100 + i), Ok(()));
    }
    assert_eq!(chain.len(), CARAVAN_MAX_FOLLOWERS);
    assert_eq!(chain.link_tail(200), Err(ChainError::Full));
    assert_eq!(
        chain.link_follower(101, 110),
        Err(ChainError::DuplicateLink)
    );
    assert!(chain.would_create_cycle(101, 110));
    assert!(chain.would_create_cycle(105, 105));
    assert!(!chain.would_create_cycle(200, 110));

    assert!(chain.detach(105));
    assert_eq!(chain.leader_of(106), Some(104));
    assert_eq!(chain.len(), CARAVAN_MAX_FOLLOWERS - 1);
    assert!(!chain.detach(999));

    let roster = chain.to_roster();
    assert_eq!(roster.leader_id, 100);
    assert_eq!(roster.len(), CARAVAN_MAX_FOLLOWERS - 1);
}
