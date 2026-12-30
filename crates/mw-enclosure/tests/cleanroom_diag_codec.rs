#[allow(dead_code)]
mod common;

use mw_enclosure::{
    decode_diag_snapshot, encode_diag_snapshot, inspect_cleanroom, CleanroomDiagSnapshot,
    CleanroomParams, CleanroomStatus, DiagCodecError, Disturbance, PollutionKind, PollutionSource,
    RepairAction, StabilityConfig, StabilityPhase, StabilitySnapshot, StabilityState,
    DIAG_CODEC_MAGIC, DIAG_CODEC_VERSION,
};
use mw_world::{BlockPos, Coord, AIR};

use common::{p, Grid};

fn re_sign(buf: &mut [u8]) {
    let body_len = buf.len() - 8;
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &b in &buf[..body_len] {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    buf[body_len..].copy_from_slice(&hash.to_le_bytes());
}

fn sample_failed_snapshot() -> CleanroomDiagSnapshot {
    let mut g = Grid::default();
    let origin = BlockPos::new(5_000_000_000 as Coord, 64 as Coord, -5_000_000_000 as Coord);
    g.boxed(origin, 3, 3, 3);
    let hole = origin.offset([2, 3, 1]);
    g.put(hole, AIR);

    let verdict = g.check(origin.offset([1, 1, 1]));
    let missing_door = origin.offset([0, 0, 1]);
    let open_door = origin.offset([3, 0, 1]);
    let dust = origin.offset([1, 1, 2]);
    let params = CleanroomParams {
        current_cleanliness_pct: 82,
        target_cleanliness_pct: 95,
        open_doors: vec![open_door],
        missing_doors: vec![missing_door],
        filter_present: true,
        filter_life_pct: 15,
        power_supplied: true,
        power_available_w: 700,
        power_required_w: 1000,
        pollution_sources: vec![PollutionSource {
            pos: dust,
            kind: PollutionKind::DustSource,
            penalty_pct: 10,
            note: "移除产尘设备或加装隔离罩",
        }],
    };

    let report = inspect_cleanroom(&verdict, &params);
    assert_eq!(report.status, CleanroomStatus::Failed);

    let config = StabilityConfig::default();
    let mut state = StabilityState::new(100);
    let snap = state.step(
        20,
        Disturbance {
            door_open: true,
            ..Disturbance::default()
        },
        &config,
    );
    CleanroomDiagSnapshot::from_report(&report, Some(snap))
}

#[test]
fn round_trip_ready_report_without_stability() {
    let mut g = Grid::default();
    g.boxed(p(0, 0, 0), 4, 3, 4);
    let verdict = g.check(p(1, 1, 1));
    let report = inspect_cleanroom(&verdict, &CleanroomParams::default());
    let snapshot = CleanroomDiagSnapshot::from_report(&report, None);

    let bytes = encode_diag_snapshot(&snapshot).expect("encode ready snapshot");
    assert_eq!(&bytes[..4], &DIAG_CODEC_MAGIC);
    assert_eq!(bytes[4], DIAG_CODEC_VERSION);

    let decoded = decode_diag_snapshot(&bytes).expect("decode ready snapshot");
    assert_eq!(decoded, snapshot);
    assert_eq!(decoded.status, CleanroomStatus::Ready);
    assert_eq!(decoded.stability, None);
}

#[test]
fn round_trip_failed_64bit_snapshot_is_deterministic() {
    let snapshot = sample_failed_snapshot();
    let first = encode_diag_snapshot(&snapshot).expect("first encode");
    let second = encode_diag_snapshot(&snapshot).expect("second encode");
    assert_eq!(first, second);

    let decoded = decode_diag_snapshot(&first).expect("decode failed snapshot");
    assert_eq!(decoded, snapshot);
    assert_eq!(decoded.leak_coords[0].x, 5_000_000_002 as Coord);
    assert_eq!(decoded.leak_coords[0].z, -4_999_999_999 as Coord);
    assert_eq!(
        decoded.stability.map(|s| s.hint),
        Some(RepairAction::CloseDoor)
    );
}

#[test]
fn round_trip_stability_without_countdown() {
    let mut g = Grid::default();
    g.boxed(p(0, 0, 0), 3, 3, 3);
    let verdict = g.check(p(1, 1, 1));
    let report = inspect_cleanroom(&verdict, &CleanroomParams::default());
    let stable = StabilitySnapshot {
        phase: StabilityPhase::Stable,
        cleanliness_pct: 100,
        cleanliness_milli: 100_000,
        disturbance_ticks: 0,
        countdown_ticks: None,
        hint: RepairAction::None,
    };
    let snapshot = CleanroomDiagSnapshot::from_report(&report, Some(stable));
    let bytes = encode_diag_snapshot(&snapshot).expect("encode stable");
    let decoded = decode_diag_snapshot(&bytes).expect("decode stable");
    assert_eq!(decoded.stability, Some(stable));
}

#[test]
fn rejects_corrupted_header_checksum_and_framing() {
    let snapshot = sample_failed_snapshot();
    let bytes = encode_diag_snapshot(&snapshot).expect("encode");

    let mut bad_sum = bytes.clone();
    bad_sum[10] ^= 0x01;
    assert_eq!(
        decode_diag_snapshot(&bad_sum),
        Err(DiagCodecError::ChecksumMismatch)
    );

    let mut bad_magic = bytes.clone();
    bad_magic[0] = b'X';
    re_sign(&mut bad_magic);
    assert_eq!(
        decode_diag_snapshot(&bad_magic),
        Err(DiagCodecError::BadMagic)
    );

    let mut bad_ver = bytes.clone();
    bad_ver[4] = 99;
    re_sign(&mut bad_ver);
    assert_eq!(
        decode_diag_snapshot(&bad_ver),
        Err(DiagCodecError::UnsupportedVersion(99))
    );

    let mut bad_flags = bytes.clone();
    bad_flags[5] |= 0x80;
    re_sign(&mut bad_flags);
    assert_eq!(
        decode_diag_snapshot(&bad_flags),
        Err(DiagCodecError::InvalidFlags(bad_flags[5]))
    );

    assert_eq!(
        decode_diag_snapshot(&bytes[..5]),
        Err(DiagCodecError::Truncated)
    );

    let mut trailing = bytes[..bytes.len() - 8].to_vec();
    trailing.push(0x42);
    trailing.extend_from_slice(&[0u8; 8]);
    re_sign(&mut trailing);
    assert_eq!(
        decode_diag_snapshot(&trailing),
        Err(DiagCodecError::TrailingBytes(1))
    );
}

#[test]
fn rejects_invalid_ranges_and_unsorted_coords() {
    let mut snapshot = sample_failed_snapshot();
    snapshot.cleanliness_pct = 101;
    assert_eq!(
        encode_diag_snapshot(&snapshot),
        Err(DiagCodecError::ValueOutOfRange {
            field: "cleanliness_pct",
            value: 101,
        })
    );

    let mut dup = sample_failed_snapshot();
    let pos = dup.leak_coords[0];
    dup.leak_coords.push(pos);
    assert_eq!(
        encode_diag_snapshot(&dup),
        Err(DiagCodecError::UnsortedOrDuplicate("leak_coords"))
    );

    let mut unsorted = sample_failed_snapshot();
    unsorted.open_door_coords = vec![p(10, 0, 0), p(2, 0, 0)];
    assert_eq!(
        encode_diag_snapshot(&unsorted),
        Err(DiagCodecError::UnsortedOrDuplicate("open_door_coords"))
    );
}
