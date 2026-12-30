use mw_power::bottleneck::{BottleneckBoard, BottleneckEntry, BottleneckKind, Coord};
use mw_power::hysteresis::{HysteresisController, HysteresisError};
use mw_power::hysteresis_codec::{
    checksum_fnv1a64, decode_hysteresis, decode_overview, encode_hysteresis, encode_overview,
    CodecError, HysteresisRecord, PowerOverviewSnapshot, HYSTERESIS_RECORD_BYTES, SNAPSHOT_MAGIC,
    SNAPSHOT_VERSION,
};

fn sample_snapshot() -> PowerOverviewSnapshot {
    let mut c1 = HysteresisController::from_permille(200, 800).unwrap();
    c1.update(150);
    let c2 = HysteresisController::new(10_000, 50_000, false).unwrap();

    let far_x: Coord = 10_000_000_000;
    let far_z: Coord = -9_876_543_210;
    let entries = [
        BottleneckEntry {
            device_id: 30,
            kind: BottleneckKind::Starved,
            pos: [far_x, 64, far_z],
            detail_code: 4,
            since_ms: 900,
        },
        BottleneckEntry {
            device_id: 10,
            kind: BottleneckKind::Undervoltage,
            pos: [-far_x, 80, 5],
            detail_code: 1,
            since_ms: 100,
        },
        BottleneckEntry {
            device_id: 20,
            kind: BottleneckKind::ByproductBlocked,
            pos: [0, 72, 0],
            detail_code: 2,
            since_ms: 200,
        },
        BottleneckEntry {
            device_id: 25,
            kind: BottleneckKind::OutputFull,
            pos: [12, 70, 34],
            detail_code: 3,
            since_ms: 300,
        },
    ];

    PowerOverviewSnapshot {
        controllers: vec![
            HysteresisRecord {
                device_id: 200,
                controller: c2,
            },
            HysteresisRecord {
                device_id: 100,
                controller: c1,
            },
        ],
        bottlenecks: BottleneckBoard::from_entries(entries),
    }
}

fn rewrite_checksum(bytes: &mut [u8]) {
    let split = bytes.len() - 8;
    let sum = checksum_fnv1a64(&bytes[..split]);
    bytes[split..].copy_from_slice(&sum.to_le_bytes());
}

#[test]
fn single_controller_roundtrip_and_errors() {
    let mut ctrl = HysteresisController::from_permille(250, 750).unwrap();
    ctrl.update(200);
    let raw = encode_hysteresis(&ctrl);
    assert_eq!(raw.len(), HYSTERESIS_RECORD_BYTES);
    assert_eq!(decode_hysteresis(&raw), Ok(ctrl));

    assert_eq!(
        decode_hysteresis(&raw[..HYSTERESIS_RECORD_BYTES - 1]),
        Err(CodecError::Truncated)
    );

    let mut extra = raw.to_vec();
    extra.push(0);
    assert_eq!(decode_hysteresis(&extra), Err(CodecError::TrailingBytes));

    let mut bad_bool = raw;
    bad_bool[16] = 2;
    assert_eq!(
        decode_hysteresis(&bad_bool),
        Err(CodecError::InvalidBool(2))
    );

    let mut bad_range = raw;
    bad_range[0..8].copy_from_slice(&900u64.to_le_bytes());
    bad_range[8..16].copy_from_slice(&100u64.to_le_bytes());
    assert_eq!(
        decode_hysteresis(&bad_range),
        Err(CodecError::InvalidHysteresis(HysteresisError::LowAboveHigh))
    );
}

#[test]
fn snapshot_roundtrip_is_canonical_and_preserves_64bit_coords() {
    let a = sample_snapshot();
    let mut b = a.clone();
    b.controllers.reverse();

    let encoded_a = encode_overview(&a).unwrap();
    let encoded_b = encode_overview(&b).unwrap();
    assert_eq!(encoded_a, encoded_b);
    assert_eq!(&encoded_a[0..4], &SNAPSHOT_MAGIC);
    assert_eq!(encoded_a[4], SNAPSHOT_VERSION);

    let decoded = decode_overview(&encoded_a).unwrap();
    assert_eq!(decoded.controllers[0].device_id, 100);
    assert_eq!(decoded.controllers[1].device_id, 200);
    assert!(decoded.controllers[0].controller.is_running());
    assert!(!decoded.controllers[1].controller.is_running());
    assert_eq!(decoded.bottlenecks, a.bottlenecks);

    let starved = decoded.bottlenecks.by_kind(BottleneckKind::Starved)[0];
    assert_eq!(starved.pos, [10_000_000_000, 64, -9_876_543_210]);
}

#[test]
fn snapshot_rejects_duplicates_corruption_and_invalid_fields() {
    let mut dup = sample_snapshot();
    dup.controllers[1].device_id = dup.controllers[0].device_id;
    assert_eq!(
        dup.encode(),
        Err(CodecError::DuplicateDeviceId(dup.controllers[0].device_id))
    );

    let encoded = sample_snapshot().encode().unwrap();
    assert_eq!(decode_overview(&encoded[..10]), Err(CodecError::Truncated));

    let mut bad_magic = encoded.clone();
    bad_magic[0] = b'X';
    assert_eq!(decode_overview(&bad_magic), Err(CodecError::BadMagic));

    let mut bad_ver = encoded.clone();
    bad_ver[4] = SNAPSHOT_VERSION + 1;
    assert_eq!(
        decode_overview(&bad_ver),
        Err(CodecError::UnsupportedVersion(SNAPSHOT_VERSION + 1))
    );

    let mut tampered = encoded.clone();
    tampered[20] ^= 0x01;
    assert_eq!(
        decode_overview(&tampered),
        Err(CodecError::ChecksumMismatch)
    );

    let mut trailing = encoded.clone();
    trailing.insert(trailing.len() - 8, 0xaa);
    rewrite_checksum(&mut trailing);
    assert_eq!(decode_overview(&trailing), Err(CodecError::TrailingBytes));

    let mut bad_kind = encoded.clone();
    let kind_offset = 13 + 2 * (8 + HYSTERESIS_RECORD_BYTES) + 8;
    bad_kind[kind_offset] = 9;
    rewrite_checksum(&mut bad_kind);
    assert_eq!(decode_overview(&bad_kind), Err(CodecError::InvalidKind(9)));
}
