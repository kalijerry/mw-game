//! 多乘员船、运输箱船、拴绳牵引、陆地/熔岩坐骑、驮兽商队、高空浮翼坐骑与水下鹦鹉螺确定性集成测试。

use mw_coord::Coord;
use mw_transport::sky_aqua_mount::{
    DashOutcome, GliderError, HarnessColor, ShellArmorTier, ShellVariant, SkyGliderState,
    TideShellState, GLIDER_DECK_TOP_MM, GLIDER_SEAT_CAP, SHELL_DASH_BURST_MILLI,
    SHELL_DASH_CHARGE_MS, SHELL_DASH_COOLDOWN_MS,
};
use mw_transport::vessel_roster::{
    CaravanError, CaravanRoster, DrapeColor, MountSpecies, OccupantRole, PackBeastState,
    RosterError, SteedTraits, TowStep, VesselKind, VesselRoster, CARAVAN_MAX_FOLLOWERS,
    CHEST_VESSEL_SLOTS, PACK_BAG_SLOTS,
};

#[test]
fn vessel_seats_chest_slots_and_passenger_roles() {
    let mut boat = VesselRoster::new(VesselKind::HullBoat);
    assert_eq!(boat.kind.seat_capacity(), 2);
    assert_eq!(boat.kind.cargo_slots(), 0);
    assert_eq!(boat.board(1, OccupantRole::Pilot), Ok(()));
    assert_eq!(boat.board(2, OccupantRole::Settler), Ok(()));
    assert_eq!(boat.occupant_count(), 2);
    assert_eq!(
        boat.board(3, OccupantRole::Hostile),
        Err(RosterError::SeatFull)
    );
    assert!(boat.disembark(2));
    assert_eq!(boat.board(4, OccupantRole::Hostile), Ok(()));

    let mut raft = VesselRoster::new(VesselKind::BambooRaft);
    assert!(raft.kind.is_raft());
    assert_eq!(raft.board(10, OccupantRole::Pilot), Ok(()));
    assert_eq!(raft.board(11, OccupantRole::Fauna), Ok(()));
    assert_eq!(raft.occupant_count(), 2);

    let mut chest_boat = VesselRoster::new(VesselKind::ChestBoat);
    assert_eq!(chest_boat.kind.seat_capacity(), 1);
    assert_eq!(chest_boat.kind.cargo_slots(), CHEST_VESSEL_SLOTS);
    assert_eq!(chest_boat.board(20, OccupantRole::Pilot), Ok(()));
    assert_eq!(
        chest_boat.board(21, OccupantRole::Settler),
        Err(RosterError::RoleNotAllowed)
    );
    assert_eq!(
        chest_boat.board(20, OccupantRole::Pilot),
        Err(RosterError::DuplicateEntity)
    );
}

#[test]
fn vessel_tow_handles_large_64bit_coords_deterministically() {
    let base: Coord = 1_000_000_000_000;
    let mut boat = VesselRoster::new(VesselKind::HullBoat);
    assert_eq!(
        boat.tow_pull_mm([base, 0, base], [base + 5_000, 0, base]),
        TowStep::Unattached
    );
    assert_eq!(boat.attach_tow(99), Ok(()));
    assert_eq!(boat.attach_tow(100), Err(RosterError::AlreadyTowed));

    assert_eq!(
        boat.tow_pull_mm([base, 0, base], [base + 3_000, 0, base]),
        TowStep::Slack
    );
    assert_eq!(
        boat.tow_pull_mm([base, 0, base], [base + 6_500, 0, base]),
        TowStep::Pull {
            dir_milli: [1000, 0, 0],
            tension_mm: 3_000,
        }
    );
    assert_eq!(
        boat.tow_pull_mm([base, 0, base], [base + 11_000, 0, base]),
        TowStep::Snap
    );
    assert_eq!(boat.tow_anchor, None);
}

#[test]
fn land_lava_mounts_caravan_cap_and_steed_inheritance() {
    assert_eq!(MountSpecies::Burro.spec().saddle_bag_slots, PACK_BAG_SLOTS);
    assert_eq!(MountSpecies::Mule.spec().saddle_bag_slots, PACK_BAG_SLOTS);
    assert!(MountSpecies::Steed.spec().supports_armor);
    assert!(MountSpecies::DesertCamel.spec().dash_capable);
    assert!(MountSpecies::AridCamel.spec().high_clearance);
    assert_eq!(MountSpecies::DesertCamel.spec().max_riders, 2);
    assert!(MountSpecies::MagmaWalker.spec().lava_safe);
    assert!(MountSpecies::MagmaWalker.spec().guide_item_required);
    assert!(MountSpecies::Hog.spec().guide_item_required);

    assert!(DrapeColor::new(15).is_some());
    assert!(DrapeColor::new(16).is_none());
    let pack = PackBeastState::new(5, DrapeColor::new(3), true);
    assert_eq!(pack.cargo_slots(), 15);
    assert_eq!(PackBeastState::new(4, None, false).cargo_slots(), 0);

    let mut caravan = CaravanRoster::new(1);
    assert_eq!(caravan.add_follower(1), Err(CaravanError::IsLeader));
    for id in 2..=(CARAVAN_MAX_FOLLOWERS as u64 + 1) {
        assert_eq!(caravan.add_follower(id), Ok(()));
    }
    assert_eq!(caravan.len(), CARAVAN_MAX_FOLLOWERS);
    assert_eq!(caravan.add_follower(999), Err(CaravanError::Full));
    assert!(caravan.remove_follower(5));
    assert_eq!(caravan.add_follower(999), Ok(()));

    let a = SteedTraits {
        max_hp: 20,
        speed_milli: 9_000,
        jump_milli: 7_000,
    };
    let b = SteedTraits {
        max_hp: 26,
        speed_milli: 12_000,
        jump_milli: 8_500,
    };
    let child_1 = SteedTraits::inherit_deterministic(a, b, 42);
    let child_2 = SteedTraits::inherit_deterministic(a, b, 42);
    assert_eq!(child_1, child_2);
    assert!((15..=30).contains(&child_1.max_hp));
    assert!((4_500..=14_500).contains(&child_1.speed_milli));
    assert!((4_000..=10_000).contains(&child_1.jump_milli));
}

#[test]
fn sky_glider_harness_seats_and_hover_platform() {
    let origin: [Coord; 3] = [500_000_000, 64_000, -500_000_000];
    let mut glider = SkyGliderState::new(origin);
    assert_eq!(glider.board(1), Err(GliderError::NoHarness));
    assert!(HarnessColor::new(16).is_none());
    assert_eq!(glider.equip_harness(HarnessColor::new(15).unwrap()), None);

    for i in 0..GLIDER_SEAT_CAP as u64 {
        assert_eq!(glider.board(i + 1), Ok(i as usize));
    }
    assert_eq!(glider.board(99), Err(GliderError::SeatFull));
    assert_eq!(glider.pilot(), Some(1));
    assert!(!glider.is_hover_platform());
    let deck_feet = [origin[0] + 500, origin[1] + GLIDER_DECK_TOP_MM, origin[2]];
    assert!(!glider.can_stand_on_deck(deck_feet));

    assert!(glider.disembark(1));
    assert_eq!(glider.pilot(), Some(2));
    for id in [2, 3, 4] {
        assert!(glider.disembark(id));
    }
    assert!(glider.is_hover_platform());
    assert!(glider.can_stand_on_deck(deck_feet));
    assert!(!glider.can_stand_on_deck([
        origin[0] + 3_000,
        origin[1] + GLIDER_DECK_TOP_MM,
        origin[2]
    ]));
}

#[test]
fn tide_shell_dash_breath_and_armor_tiers() {
    let mut shell = TideShellState::new(ShellVariant::Undead);
    assert!(!shell.preserves_breath(true));
    assert_eq!(
        shell.equip_armor(ShellArmorTier::Fireproof),
        ShellArmorTier::None
    );
    assert!(shell.armor.fire_resistant());
    assert_eq!(shell.armor.tier_rank(), 5);
    assert!(ShellArmorTier::Fireproof.defense_points() > ShellArmorTier::Crystal.defense_points());
    assert!(!ShellArmorTier::Crystal.fire_resistant());

    assert!(shell.board(77));
    assert!(!shell.board(78));
    assert!(shell.preserves_breath(true));
    assert!(!shell.preserves_breath(false));

    // Step in two different subdivisions; identical game-time totals produce identical dash readiness.
    let mut fine = shell;
    let mut coarse = shell;
    for _ in 0..6 {
        let _ = fine.step_dash(true, false, true, 100);
    }
    assert_eq!(
        coarse.step_dash(true, false, true, SHELL_DASH_CHARGE_MS),
        DashOutcome::Ready
    );
    assert_eq!(fine.charge_ms, coarse.charge_ms);
    assert_eq!(
        coarse.step_dash(false, true, true, 0),
        DashOutcome::Launched {
            speed_milli: SHELL_DASH_BURST_MILLI
        }
    );
    assert_eq!(
        coarse.step_dash(true, false, true, 500),
        DashOutcome::Cooldown {
            remaining_ms: SHELL_DASH_COOLDOWN_MS - 500
        }
    );
}
