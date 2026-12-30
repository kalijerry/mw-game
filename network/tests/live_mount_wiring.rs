//! `network` 侧验证 `mw_transport` 坐骑/载具多乘员上下座、归属与越界拒收、
//! 断线重连快照一致性与远坐标 64 位 [`Coord`] 确定性。
//! 无墙钟、无线程、无文件系统 I/O、无真实网络、无 `unsafe`。

use mw_coord::Coord;
use mw_transport::mount_codec::{
    decode_mount_snapshot as dec, encode_mount_snapshot as enc, MountCodecError as CE,
    MountSnapshotRecord as Rec, MountValidationError as VE, ShellSnapshot, TameProfile,
    VesselSnapshot, MOUNT_CODEC_MAGIC,
};
use mw_transport::mount_controller::{
    CaravanChain, ChainError, GliderController, GliderFlightMode as Mode, OxygenStatus as Oxy,
    SeatError, SeatRoster, ShellOxygenController, DEFAULT_OXYGEN_MAX_MS as OXY_MAX,
};
use mw_transport::sky_aqua_mount::{
    DashOutcome as Dash, GliderError, HarnessColor, ShellArmorTier, ShellVariant, SkyGliderState,
    TideShellState, GLIDER_DECK_HALF_WIDTH_MM as HW, GLIDER_DECK_TOLERANCE_MM as TOL,
    GLIDER_DECK_TOP_MM as TOP, GLIDER_SEAT_CAP, SHELL_DASH_BURST_MILLI as BURST,
    SHELL_DASH_CHARGE_MS as CHG, SHELL_DASH_COOLDOWN_MS as CD,
};
use mw_transport::vessel_roster::{
    CaravanRoster, DrapeColor, MountSpecies as Sp, OccupantRole as Role, PackBeastState,
    RosterError as RE, SteedTraits, TowStep, VesselKind, VesselRoster,
    CARAVAN_MAX_FOLLOWERS as MAX_F, CHEST_VESSEL_SLOTS as CHEST_CAP,
    VESSEL_TOW_MAX_RANGE_MM as TOW_MAX, VESSEL_TOW_SLACK_MM as TOW_SLACK,
};

const FAR: [Coord; 3] = [1_i64 << 42, 128_000, -(1_i64 << 42)];
const NEG: [Coord; 3] = [-(1_i64 << 41) - 500, -64_000, -(1_i64 << 40) - 123];

fn rt(rec: &Rec) -> Vec<u8> {
    let bytes = enc(rec).unwrap();
    assert_eq!(bytes, enc(rec).unwrap());
    assert_eq!(&dec(&bytes).unwrap(), rec);
    bytes
}

fn tp(species: Sp, owner: u64, pos_mm: [Coord; 3]) -> TameProfile {
    TameProfile {
        species,
        tamed: true,
        owner_id: Some(owner),
        saddled: species != Sp::PackBeast,
        armor_tier: 0,
        steed_traits: None,
        pack_beast: None,
        pos_mm,
        riders: Vec::new(),
    }
}

fn tr(max_hp: u16, speed_milli: u32, jump_milli: u32) -> SteedTraits {
    SteedTraits {
        max_hp,
        speed_milli,
        jump_milli,
    }
}

#[test]
fn glider_seat_lifecycle_hover_toggle_and_far_coord64() {
    let mut c = GliderController::new(FAR);
    assert_eq!(c.mode(), Mode::HoverPlatform);
    assert_eq!(c.board(10), Err(GliderError::NoHarness));
    assert_eq!(HarnessColor::new(16), None);
    let color = HarnessColor::new(15).unwrap();
    c.state.equip_harness(color);
    for (seat, id) in [10, 20, 30, 40].into_iter().enumerate() {
        assert_eq!(c.board(id), Ok(seat));
    }
    assert_eq!(c.board(10), Err(GliderError::DuplicateRider));
    assert_eq!(c.board(50), Err(GliderError::SeatFull));
    assert_eq!(c.roster.occupants().len(), GLIDER_SEAT_CAP);
    assert_eq!(c.promote_to_pilot(30), Ok(Mode::Piloted(30)));
    assert_eq!(c.state.riders, vec![30, 10, 20, 40]);
    rt(&Rec::SkyGlider(c.state.clone()));

    for (id, next) in [
        (30, Mode::Piloted(10)),
        (10, Mode::Piloted(20)),
        (20, Mode::Piloted(40)),
        (40, Mode::HoverPlatform),
    ] {
        assert_eq!(c.disembark(id), next);
    }
    let y = FAR[1] + TOP;
    let edge = [FAR[0] + HW, y + TOL, FAR[2] - HW];
    assert!(c.state.can_stand_on_deck(edge));
    assert!(!c.state.can_stand_on_deck([edge[0] + 1, y, FAR[2]]));
    assert!(!c.state.can_stand_on_deck([FAR[0], y + TOL + 1, FAR[2]]));
    assert_eq!(c.remove_harness(), Some(color));
    assert_eq!(c.mode(), Mode::HoverPlatform);
}

#[test]
fn tamed_mount_ownership_rejection_traits_and_camel_seats() {
    let mut p = tp(Sp::Steed, 7, NEG);
    p.tamed = false;
    assert_eq!(enc(&Rec::TamedMount(p)), Err(VE::InvalidTameOwner));
    let mut p = tp(Sp::Steed, 7, NEG);
    p.steed_traits = Some(tr(14, 9_000, 6_000));
    assert_eq!(enc(&Rec::TamedMount(p)), Err(VE::SteedHpOutOfRange(14)));
    let mut p = tp(Sp::Steed, 7, NEG);
    p.riders = vec![7, 8];
    assert_eq!(enc(&Rec::TamedMount(p)), Err(VE::TooManyRiders(2)));
    let mut p = tp(Sp::DesertCamel, 10, FAR);
    p.riders = vec![10, 10];
    assert_eq!(enc(&Rec::TamedMount(p)), Err(VE::DuplicateOccupant(10)));
    let mut p = tp(Sp::PackBeast, 9, NEG);
    p.pack_beast = Some(PackBeastState {
        strength: 6,
        drape: DrapeColor::new(3),
        chested: true,
    });
    assert_eq!(enc(&Rec::TamedMount(p)), Err(VE::PackStrengthOutOfRange(6)));

    let foal =
        SteedTraits::inherit_deterministic(tr(26, 12_800, 8_800), tr(20, 8_400, 6_200), 0x6272);
    assert!((15..=30).contains(&foal.max_hp));
    assert!((4_500..=14_500).contains(&foal.speed_milli));
    assert!((4_000..=10_000).contains(&foal.jump_milli));

    let mut r = SeatRoster::new(Sp::DesertCamel.spec().max_riders as usize);
    assert_eq!(r.board(101), Ok(0));
    assert_eq!(r.board_as_pilot(202), Ok(()));
    assert_eq!(r.board(303), Err(SeatError::SeatFull));
    assert_eq!(r.swap_seats(0, 1), Ok(()));
    assert_eq!(r.swap_seats(0, 2), Err(SeatError::InvalidSeat));
    assert_eq!(r.promote_to_pilot(999), Err(SeatError::RiderNotFound));
    assert!(r.disembark(101) && r.pilot() == Some(202));

    let mut steed = tp(Sp::Steed, 7, NEG);
    (steed.steed_traits, steed.riders) = (Some(foal), vec![7]);
    rt(&Rec::TamedMount(steed));
    let bare = PackBeastState::new(99, DrapeColor::new(15), false);
    assert_eq!((bare.strength, bare.cargo_slots()), (5, 0));
    assert_eq!(DrapeColor::new(16), None);
    let mut pack = tp(Sp::PackBeast, 8, NEG);
    pack.pack_beast = Some(PackBeastState::new(99, DrapeColor::new(12), true));
    assert_eq!(pack.pack_beast.unwrap().cargo_slots(), 15);
    rt(&Rec::TamedMount(pack));
}

#[test]
fn shell_oxygen_dash_determinism_and_codec_sync() {
    let mut a = ShellOxygenController::new(ShellVariant::Living, OXY_MAX);
    a.shell.equip_armor(ShellArmorTier::Fireproof);
    assert!(a.shell.armor.fire_resistant() && a.shell.board(55));
    assert!(!a.shell.board(66));
    assert_eq!(a.step_oxygen(true, 2_000), Oxy::Preserved(OXY_MAX));

    let mut b = a;
    let (half, qtr) = (CHG / 2, CHG / 4);
    let oa = a.shell.step_dash(true, false, true, half);
    let _ = b.shell.step_dash(true, false, true, qtr);
    let ob = b.shell.step_dash(true, false, true, half - qtr);
    assert_eq!((oa, a.shell), (ob, b.shell));
    assert_eq!(
        oa,
        Dash::Charging {
            progress_per_mille: 500
        }
    );
    assert_eq!(a.shell.step_dash(true, false, true, half), Dash::Ready);
    assert_eq!(
        a.shell.step_dash(false, true, true, 50),
        Dash::Launched { speed_milli: BURST }
    );
    assert_eq!(
        a.shell.step_dash(false, false, true, 500),
        Dash::Cooldown {
            remaining_ms: CD - 500
        }
    );
    assert_eq!((a.shell.disembark(), a.shell.charge_ms), (Some(55), 0));
    assert_eq!(a.step_oxygen(true, 4_000), Oxy::Draining(OXY_MAX - 4_000));
    let snap = ShellSnapshot {
        state: a.shell,
        oxygen_ms: a.oxygen_ms,
        oxygen_max_ms: OXY_MAX,
        pos_mm: FAR,
    };
    rt(&Rec::TideShell(snap));
    assert_eq!(a.step_oxygen(true, OXY_MAX), Oxy::Drowning);
    assert_eq!(a.step_oxygen(false, 4_000), Oxy::Refilling(OXY_MAX));

    let bad = ShellSnapshot {
        oxygen_ms: OXY_MAX + 1,
        ..snap
    };
    let err = VE::OxygenExceedsMax {
        current_ms: OXY_MAX + 1,
        max_ms: OXY_MAX,
    };
    assert_eq!(enc(&Rec::TideShell(bad)), Err(err));
    let mut bad_s = TideShellState::new(ShellVariant::Living);
    bad_s.cooldown_ms = CD + 1;
    let bad = ShellSnapshot {
        state: bad_s,
        ..snap
    };
    assert_eq!(
        enc(&Rec::TideShell(bad)),
        Err(VE::CooldownExceedsMax(CD + 1))
    );
}

#[test]
fn caravan_chain_guards_and_vessel_tow_far_coord64() {
    let mut chain = CaravanChain::new(900);
    assert_eq!(chain.link_follower(900, 900), Err(ChainError::SelfFollow));
    assert_eq!(
        chain.link_follower(901, 999),
        Err(ChainError::UnknownLeader)
    );
    for id in 901..=(900 + MAX_F as u64) {
        assert_eq!(chain.link_tail(id), Ok(()));
    }
    assert_eq!(chain.link_tail(999), Err(ChainError::Full));
    assert_eq!(
        chain.link_follower(905, 900),
        Err(ChainError::DuplicateLink)
    );
    assert!(chain.detach(905) && chain.leader_of(906) == Some(904));
    rt(&Rec::Caravan(chain.to_roster()));
    let mut bad = CaravanRoster::new(50);
    bad.followers.push(50);
    assert_eq!(enc(&Rec::Caravan(bad)), Err(VE::CaravanSelfFollow(50)));

    let mut boat = VesselRoster::new(VesselKind::HullBoat);
    assert_eq!(boat.board(1, Role::Pilot), Ok(()));
    assert_eq!(boat.board(1, Role::Fauna), Err(RE::DuplicateEntity));
    assert_eq!(boat.board(2, Role::Fauna), Ok(()));
    assert_eq!(boat.board(3, Role::Settler), Err(RE::SeatFull));
    assert_eq!(boat.attach_tow(77), Ok(()));
    assert_eq!(boat.attach_tow(88), Err(RE::AlreadyTowed));
    let at = |dx: u64| [NEG[0] + dx as Coord, NEG[1], NEG[2]];
    assert_eq!(boat.tow_pull_mm(NEG, at(TOW_SLACK)), TowStep::Slack);
    let pull = boat.tow_pull_mm(NEG, at(TOW_SLACK + 1_500));
    assert!(matches!(
        pull,
        TowStep::Pull {
            tension_mm: 1_500,
            ..
        }
    ));
    let vs = |roster, pos_mm, occupied_cargo_slots| VesselSnapshot {
        roster,
        pos_mm,
        occupied_cargo_slots,
    };
    rt(&Rec::Vessel(vs(boat, NEG, 0)));
    assert_eq!(boat.tow_pull_mm(NEG, at(TOW_MAX + 1)), TowStep::Snap);
    assert_eq!(boat.tow_anchor, None);

    let mut chest = VesselRoster::new(VesselKind::ChestBoat);
    assert_eq!(
        chest.board(4, Role::PlayerPassenger),
        Err(RE::RoleNotAllowed)
    );
    assert_eq!(chest.board(4, Role::Pilot), Ok(()));
    rt(&Rec::Vessel(vs(chest, FAR, CHEST_CAP as u8)));
    let err = VE::CargoTooLarge(CHEST_CAP + 1);
    assert_eq!(
        enc(&Rec::Vessel(vs(chest, FAR, CHEST_CAP as u8 + 1))),
        Err(err)
    );
}

#[test]
fn codec_rejects_corrupted_frames_and_unharnessed_glider() {
    assert_eq!(dec(&[0u8; 4]), Err(CE::TooShort));
    let raw = rt(&Rec::Caravan(CaravanRoster::new(1)));
    let (mut m, mut v, mut t, mut f) = (raw.clone(), raw.clone(), raw.clone(), raw.clone());
    m[0] = b'X';
    v[0..4].copy_from_slice(&MOUNT_CODEC_MAGIC);
    v[4] = 99;
    t.push(0xAA);
    let idx = f.len() - 5;
    f[idx] ^= 0x40;
    assert!(matches!(dec(&m), Err(CE::BadMagic(_))));
    assert_eq!(dec(&v), Err(CE::UnsupportedVersion(99)));
    assert!(matches!(
        dec(&raw[..raw.len() - 1]),
        Err(CE::LengthMismatch { .. })
    ));
    assert_eq!(dec(&t), Err(CE::TrailingBytes(1)));
    assert!(matches!(dec(&f), Err(CE::ChecksumMismatch { .. })));
    let g = SkyGliderState {
        harness: None,
        riders: vec![1],
        pos_mm: FAR,
    };
    assert_eq!(enc(&Rec::SkyGlider(g)), Err(VE::GliderRiderWithoutHarness));
}
