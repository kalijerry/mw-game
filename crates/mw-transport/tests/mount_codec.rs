//! 坐骑与载具多乘员状态、驯服属性紧凑二进制编解码测试。

use mw_coord::Coord;
use mw_transport::mount_codec::{
    decode_mount_snapshot, encode_mount_snapshot, MountCodecError, MountSnapshotRecord,
    MountValidationError, ShellSnapshot, TameProfile, VesselSnapshot,
};
use mw_transport::sky_aqua_mount::{
    HarnessColor, ShellArmorTier, ShellVariant, SkyGliderState, TideShellState,
};
use mw_transport::vessel_roster::{
    CaravanRoster, DrapeColor, MountSpecies, OccupantRole, PackBeastState, SteedTraits, VesselKind,
    VesselRoster,
};

fn far_pos() -> [Coord; 3] {
    [12_345_678_901_234, 64_000, -98_765_432_109_876]
}

#[test]
fn roundtrip_vessel_and_chest_boat() {
    let mut roster = VesselRoster::new(VesselKind::HullBoat);
    roster.board(101, OccupantRole::Pilot).unwrap();
    roster.board(202, OccupantRole::Settler).unwrap();
    roster.attach_tow(303).unwrap();
    let rec = MountSnapshotRecord::Vessel(VesselSnapshot {
        roster,
        pos_mm: far_pos(),
        occupied_cargo_slots: 0,
    });
    let bytes = encode_mount_snapshot(&rec).unwrap();
    assert_eq!(decode_mount_snapshot(&bytes).unwrap(), rec);

    let chest = MountSnapshotRecord::Vessel(VesselSnapshot {
        roster: VesselRoster::new(VesselKind::ChestBoat),
        pos_mm: [0, 62_500, 0],
        occupied_cargo_slots: 27,
    });
    let cbytes = encode_mount_snapshot(&chest).unwrap();
    assert_eq!(decode_mount_snapshot(&cbytes).unwrap(), chest);
}

#[test]
fn roundtrip_tamed_steed_and_pack_beast() {
    let steed = MountSnapshotRecord::TamedMount(TameProfile {
        species: MountSpecies::Steed,
        tamed: true,
        owner_id: Some(42),
        saddled: true,
        armor_tier: 3,
        steed_traits: Some(SteedTraits {
            max_hp: 26,
            speed_milli: 12_400,
            jump_milli: 8_500,
        }),
        pack_beast: None,
        pos_mm: far_pos(),
        riders: vec![42],
    });
    let bytes = encode_mount_snapshot(&steed).unwrap();
    assert_eq!(decode_mount_snapshot(&bytes).unwrap(), steed);

    let beast = MountSnapshotRecord::TamedMount(TameProfile {
        species: MountSpecies::PackBeast,
        tamed: true,
        owner_id: Some(77),
        saddled: false,
        armor_tier: 0,
        steed_traits: None,
        pack_beast: Some(PackBeastState::new(5, DrapeColor::new(15), true)),
        pos_mm: [-500_000, 70_000, 500_000],
        riders: Vec::new(),
    });
    let bbytes = encode_mount_snapshot(&beast).unwrap();
    assert_eq!(decode_mount_snapshot(&bbytes).unwrap(), beast);
}

#[test]
fn roundtrip_glider_shell_and_caravan() {
    let mut glider = SkyGliderState::new(far_pos());
    glider.equip_harness(HarnessColor::new(11).unwrap());
    glider.board(1).unwrap();
    glider.board(2).unwrap();
    glider.board(3).unwrap();
    glider.board(4).unwrap();
    let g = MountSnapshotRecord::SkyGlider(glider);
    assert_eq!(
        decode_mount_snapshot(&encode_mount_snapshot(&g).unwrap()).unwrap(),
        g
    );

    let shell = MountSnapshotRecord::TideShell(ShellSnapshot {
        state: TideShellState {
            variant: ShellVariant::Undead,
            armor: ShellArmorTier::Fireproof,
            rider: Some(9),
            charge_ms: 450,
            cooldown_ms: 1_200,
        },
        oxygen_ms: 15_000,
        oxygen_max_ms: 15_000,
        pos_mm: [1_000, -32_000, 2_000],
    });
    assert_eq!(
        decode_mount_snapshot(&encode_mount_snapshot(&shell).unwrap()).unwrap(),
        shell
    );

    let mut caravan = CaravanRoster::new(500);
    for id in 501..=510 {
        caravan.add_follower(id).unwrap();
    }
    let c = MountSnapshotRecord::Caravan(caravan);
    assert_eq!(
        decode_mount_snapshot(&encode_mount_snapshot(&c).unwrap()).unwrap(),
        c
    );
}

#[test]
fn rejects_corrupted_and_invalid_snapshots() {
    let rec = MountSnapshotRecord::Caravan(CaravanRoster::new(10));
    let mut bytes = encode_mount_snapshot(&rec).unwrap();
    bytes[8] ^= 0x01;
    assert!(matches!(
        decode_mount_snapshot(&bytes),
        Err(MountCodecError::ChecksumMismatch { .. })
    ));

    let mut trailing = encode_mount_snapshot(&rec).unwrap();
    trailing.push(0xAA);
    assert_eq!(
        decode_mount_snapshot(&trailing),
        Err(MountCodecError::TrailingBytes(1))
    );

    let mut bad_owner = TameProfile {
        species: MountSpecies::Steed,
        tamed: false,
        owner_id: Some(1),
        saddled: false,
        armor_tier: 0,
        steed_traits: None,
        pack_beast: None,
        pos_mm: [0, 0, 0],
        riders: Vec::new(),
    };
    assert_eq!(
        encode_mount_snapshot(&MountSnapshotRecord::TamedMount(bad_owner.clone())),
        Err(MountValidationError::InvalidTameOwner)
    );
    bad_owner.tamed = true;
    bad_owner.steed_traits = Some(SteedTraits {
        max_hp: 99,
        speed_milli: 8_000,
        jump_milli: 6_000,
    });
    assert_eq!(
        encode_mount_snapshot(&MountSnapshotRecord::TamedMount(bad_owner)),
        Err(MountValidationError::SteedHpOutOfRange(99))
    );

    let bad_glider = SkyGliderState {
        harness: None,
        riders: vec![1],
        pos_mm: [0, 0, 0],
    };
    assert_eq!(
        encode_mount_snapshot(&MountSnapshotRecord::SkyGlider(bad_glider)),
        Err(MountValidationError::GliderRiderWithoutHarness)
    );

    let bad_shell = ShellSnapshot {
        state: TideShellState::new(ShellVariant::Living),
        oxygen_ms: 16_000,
        oxygen_max_ms: 15_000,
        pos_mm: [0, 0, 0],
    };
    assert_eq!(
        encode_mount_snapshot(&MountSnapshotRecord::TideShell(bad_shell)),
        Err(MountValidationError::OxygenExceedsMax {
            current_ms: 16_000,
            max_ms: 15_000,
        })
    );
}
