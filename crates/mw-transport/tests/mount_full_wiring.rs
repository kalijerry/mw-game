//! 坐骑与载具跨模块集成测试：多乘员状态机、驯服遗传属性、氧气与冲刺、商队链及二进制编解码往返。

use mw_coord::Coord;
use mw_transport::mount_codec::{
    decode_mount_snapshot, encode_mount_snapshot, MountCodecError as CodecErr,
    MountSnapshotRecord as Rec, MountValidationError as ValErr, ShellSnapshot, TameProfile,
    VesselSnapshot, MOUNT_CODEC_MAGIC,
};
use mw_transport::mount_controller::{
    CaravanChain, ChainError, GliderController, GliderFlightMode as Mode, OxygenStatus as Oxy,
    SeatError, SeatRoster, ShellOxygenController, DEFAULT_OXYGEN_MAX_MS as OXY_MAX,
};
use mw_transport::sky_aqua_mount::{
    DashOutcome, GliderError, HarnessColor, ShellArmorTier, ShellVariant, SkyGliderState,
    TideShellState, GLIDER_DECK_HALF_WIDTH_MM as DECK_HW, GLIDER_DECK_TOLERANCE_MM as DECK_TOL,
    GLIDER_DECK_TOP_MM as DECK_TOP, GLIDER_SEAT_CAP, SHELL_DASH_BURST_MILLI, SHELL_DASH_CHARGE_MS,
    SHELL_DASH_COOLDOWN_MS,
};
use mw_transport::vessel_roster::{
    CaravanRoster, DrapeColor, MountSpecies, OccupantRole, PackBeastState, RosterError,
    SteedTraits, TowStep, VesselKind, VesselRoster, CARAVAN_MAX_FOLLOWERS, VESSEL_TOW_MAX_RANGE_MM,
    VESSEL_TOW_SLACK_MM,
};

const FAR: [Coord; 3] = [9_007_199_254_740_993, 128_000, -4_503_599_627_370_496];
const NEG: [Coord; 3] = [-12_000_000_000_500, -64_000, -9_876_543_210_123];

fn roundtrip(rec: &Rec) {
    let bytes = encode_mount_snapshot(rec).unwrap();
    assert_eq!(&decode_mount_snapshot(&bytes).unwrap(), rec);
}

fn profile(species: MountSpecies, owner: u64, pos_mm: [Coord; 3]) -> TameProfile {
    TameProfile {
        species,
        tamed: true,
        owner_id: Some(owner),
        saddled: species != MountSpecies::PackBeast,
        armor_tier: 0,
        steed_traits: None,
        pack_beast: None,
        pos_mm,
        riders: Vec::new(),
    }
}

#[test]
fn glider_controller_multi_rider_codec_and_far_deck_determinism() {
    let mut c = GliderController::new(FAR);
    assert_eq!(c.mode(), Mode::HoverPlatform);
    assert_eq!(c.board(10), Err(GliderError::NoHarness));
    c.state.equip_harness(HarnessColor::new(7).unwrap());
    for (seat, id) in [10, 20, 30, 40].into_iter().enumerate() {
        assert_eq!(c.board(id), Ok(seat));
    }
    assert_eq!(c.board(10), Err(GliderError::DuplicateRider));
    assert_eq!(c.board(50), Err(GliderError::SeatFull));
    assert_eq!(c.roster.occupants().len(), GLIDER_SEAT_CAP);
    assert_eq!(c.promote_to_pilot(30), Ok(Mode::Piloted(30)));
    assert_eq!(c.state.riders, vec![30, 10, 20, 40]);
    roundtrip(&Rec::SkyGlider(c.state.clone()));

    assert_eq!(c.disembark(30), Mode::Piloted(10));
    assert_eq!(c.disembark(10), Mode::Piloted(20));
    assert_eq!(c.disembark(20), Mode::Piloted(40));
    assert_eq!(c.disembark(40), Mode::HoverPlatform);

    let y = FAR[1] + DECK_TOP;
    let on_edge = [FAR[0] + DECK_HW, y + DECK_TOL, FAR[2] - DECK_HW];
    assert!(c.state.can_stand_on_deck(on_edge));
    assert!(!c.state.can_stand_on_deck([on_edge[0] + 1, y, FAR[2]]));
    assert!(!c
        .state
        .can_stand_on_deck([FAR[0], y + DECK_TOL + 1, FAR[2]]));
    assert_eq!(c.remove_harness(), HarnessColor::new(7));
    assert_eq!(c.mode(), Mode::HoverPlatform);
}

#[test]
fn tamed_steed_traits_seat_roster_and_pack_beast_roundtrip() {
    let a = SteedTraits {
        max_hp: 28,
        speed_milli: 13_200,
        jump_milli: 9_100,
    };
    let b = SteedTraits {
        max_hp: 22,
        speed_milli: 9_800,
        jump_milli: 7_400,
    };
    let foal = SteedTraits::inherit_deterministic(a, b, 0x6272_CAFE);
    assert_eq!(foal, SteedTraits::inherit_deterministic(a, b, 0x6272_CAFE));
    assert!((15..=30).contains(&foal.max_hp));
    assert!((4_500..=14_500).contains(&foal.speed_milli));
    assert!((4_000..=10_000).contains(&foal.jump_milli));

    let mut r = SeatRoster::new(MountSpecies::DesertCamel.spec().max_riders as usize);
    assert_eq!(r.board(101), Ok(0));
    assert_eq!(r.board_as_pilot(202), Ok(()));
    assert_eq!(r.board(303), Err(SeatError::SeatFull));
    assert_eq!(r.swap_seats(0, 1), Ok(()));
    assert_eq!(r.pilot(), Some(101));
    assert_eq!(r.swap_seats(0, 5), Err(SeatError::InvalidSeat));

    let mut steed = profile(MountSpecies::Steed, 77, NEG);
    steed.armor_tier = 4;
    steed.steed_traits = Some(foal);
    steed.riders = vec![77];
    roundtrip(&Rec::TamedMount(steed));

    let mut camel = profile(MountSpecies::DesertCamel, 101, FAR);
    camel.riders = r.occupants().to_vec();
    roundtrip(&Rec::TamedMount(camel));

    let pack = PackBeastState::new(4, DrapeColor::new(12), true);
    assert_eq!(pack.cargo_slots(), 12);
    let mut beast = profile(MountSpecies::PackBeast, 88, NEG);
    beast.pack_beast = Some(pack);
    roundtrip(&Rec::TamedMount(beast));
}

#[test]
fn shell_oxygen_dash_lifecycle_and_snapshot_roundtrip() {
    let mut c = ShellOxygenController::new(ShellVariant::Living, OXY_MAX);
    c.shell.equip_armor(ShellArmorTier::Fireproof);
    assert!(c.shell.armor.fire_resistant() && c.shell.board(55));
    assert_eq!(c.step_oxygen(true, 1_000), Oxy::Preserved(OXY_MAX));

    let half = SHELL_DASH_CHARGE_MS / 2;
    let charging = DashOutcome::Charging {
        progress_per_mille: 500,
    };
    assert_eq!(c.shell.step_dash(true, false, true, half), charging);
    assert_eq!(
        c.shell.step_dash(true, false, true, half),
        DashOutcome::Ready
    );
    assert_eq!(
        c.shell.step_dash(false, true, true, 50),
        DashOutcome::Launched {
            speed_milli: SHELL_DASH_BURST_MILLI
        }
    );
    assert_eq!(
        c.shell.step_dash(false, false, true, 500),
        DashOutcome::Cooldown {
            remaining_ms: SHELL_DASH_COOLDOWN_MS - 500
        }
    );
    assert_eq!(c.shell.disembark(), Some(55));
    assert_eq!(c.step_oxygen(true, 3_000), Oxy::Draining(OXY_MAX - 3_000));
    roundtrip(&Rec::TideShell(ShellSnapshot {
        state: c.shell,
        oxygen_ms: c.oxygen_ms,
        oxygen_max_ms: OXY_MAX,
        pos_mm: NEG,
    }));
    assert_eq!(c.step_oxygen(true, OXY_MAX), Oxy::Drowning);
    assert_eq!(c.step_oxygen(false, 4_000), Oxy::Refilling(OXY_MAX));
}

#[test]
fn caravan_chain_guards_and_vessel_tow_far_coords() {
    let mut chain = CaravanChain::new(900);
    assert_eq!(chain.link_follower(900, 900), Err(ChainError::SelfFollow));
    assert_eq!(
        chain.link_follower(901, 999),
        Err(ChainError::UnknownLeader)
    );
    for id in 901..=(900 + CARAVAN_MAX_FOLLOWERS as u64) {
        assert_eq!(chain.link_tail(id), Ok(()));
    }
    assert_eq!(chain.link_tail(999), Err(ChainError::Full));
    assert_eq!(
        chain.link_follower(905, 900),
        Err(ChainError::DuplicateLink)
    );
    assert!(chain.detach(905));
    assert_eq!(chain.leader_of(906), Some(904));
    roundtrip(&Rec::Caravan(chain.to_roster()));

    let mut boat = VesselRoster::new(VesselKind::HullBoat);
    assert_eq!(boat.board(1, OccupantRole::Pilot), Ok(()));
    assert_eq!(boat.board(2, OccupantRole::Fauna), Ok(()));
    assert_eq!(boat.attach_tow(3), Ok(()));
    let at = |dx: u64| [NEG[0] + dx as Coord, NEG[1], NEG[2]];
    assert_eq!(
        boat.tow_pull_mm(NEG, at(VESSEL_TOW_SLACK_MM)),
        TowStep::Slack
    );
    assert!(matches!(
        boat.tow_pull_mm(NEG, at(VESSEL_TOW_SLACK_MM + 2_000)),
        TowStep::Pull {
            tension_mm: 2_000,
            ..
        }
    ));
    roundtrip(&Rec::Vessel(VesselSnapshot {
        roster: boat,
        pos_mm: NEG,
        occupied_cargo_slots: 0,
    }));
    assert_eq!(
        boat.tow_pull_mm(NEG, at(VESSEL_TOW_MAX_RANGE_MM + 1)),
        TowStep::Snap
    );
    assert_eq!(boat.tow_anchor, None);

    let mut chest = VesselRoster::new(VesselKind::ChestBoat);
    assert_eq!(
        chest.board(4, OccupantRole::PlayerPassenger),
        Err(RosterError::RoleNotAllowed)
    );
}

#[test]
fn codec_rejects_corrupted_frames_and_invalid_profiles() {
    assert_eq!(decode_mount_snapshot(&[0u8; 4]), Err(CodecErr::TooShort));
    let raw = encode_mount_snapshot(&Rec::Caravan(CaravanRoster::new(1))).unwrap();

    let mut bad_magic = raw.clone();
    bad_magic[0] = b'X';
    assert!(matches!(
        decode_mount_snapshot(&bad_magic),
        Err(CodecErr::BadMagic(_))
    ));
    let mut bad_ver = raw.clone();
    bad_ver[0..4].copy_from_slice(&MOUNT_CODEC_MAGIC);
    bad_ver[4] = 99;
    assert_eq!(
        decode_mount_snapshot(&bad_ver),
        Err(CodecErr::UnsupportedVersion(99))
    );
    assert!(matches!(
        decode_mount_snapshot(&raw[..raw.len() - 1]),
        Err(CodecErr::LengthMismatch { .. })
    ));
    let mut flipped = raw;
    let idx = flipped.len() - 5;
    flipped[idx] ^= 0x40;
    assert!(matches!(
        decode_mount_snapshot(&flipped),
        Err(CodecErr::ChecksumMismatch { .. })
    ));

    let mut bad_steed = profile(MountSpecies::Steed, 1, [0, 0, 0]);
    bad_steed.steed_traits = Some(SteedTraits {
        max_hp: 20,
        speed_milli: 20_000,
        jump_milli: 6_000,
    });
    assert_eq!(
        encode_mount_snapshot(&Rec::TamedMount(bad_steed)),
        Err(ValErr::SteedSpeedOutOfRange(20_000))
    );
    let bad_glider = SkyGliderState {
        harness: None,
        riders: vec![1],
        pos_mm: [0, 0, 0],
    };
    assert_eq!(
        encode_mount_snapshot(&Rec::SkyGlider(bad_glider)),
        Err(ValErr::GliderRiderWithoutHarness)
    );
    let bad_shell = ShellSnapshot {
        state: TideShellState {
            charge_ms: SHELL_DASH_CHARGE_MS + 1,
            ..TideShellState::new(ShellVariant::Undead)
        },
        oxygen_ms: 1_000,
        oxygen_max_ms: OXY_MAX,
        pos_mm: [0, 0, 0],
    };
    assert_eq!(
        encode_mount_snapshot(&Rec::TideShell(bad_shell)),
        Err(ValErr::ChargeExceedsMax(SHELL_DASH_CHARGE_MS + 1))
    );
}
