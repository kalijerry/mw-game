//! 终境虚空圣所二进制编解码集成测试。

use mw_world::coords::{BlockPos, Coord, HORIZONTAL_LIMIT};
use mw_world::void_sanctum::{SanctumClearLedger, SANCTUM_MAX_OUTER_GATES};
use mw_world::void_sanctum_codec::{
    decode_sanctum_state, encode_sanctum_state, gate_mask_from_count, SanctumCodecError,
    SanctumStateSnapshot, SANCTUM_CODEC_MAGIC, SANCTUM_CODEC_VERSION, SANCTUM_GATE_MASK_ALL,
    SANCTUM_MAX_LOOTED_SHIPS,
};

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ ((crc & 1).wrapping_neg() & 0xedb8_8320);
        }
    }
    !crc
}

fn resign(bytes: &mut [u8]) {
    let body_len = bytes.len() - 4;
    let sum = crc32(&bytes[..body_len]);
    bytes[body_len..].copy_from_slice(&sum.to_le_bytes());
}

#[test]
fn roundtrip_empty_and_from_ledger() {
    let empty = SanctumStateSnapshot::new(BlockPos::new(0, 64, 0));
    let encoded = encode_sanctum_state(&empty).expect("encode empty");
    assert_eq!(&encoded[..4], SANCTUM_CODEC_MAGIC);
    assert_eq!(
        u16::from_le_bytes([encoded[4], encoded[5]]),
        SANCTUM_CODEC_VERSION
    );
    let decoded = decode_sanctum_state(&encoded).expect("decode empty");
    assert_eq!(decoded, empty);
    assert_eq!(decoded.unlocked_gate_count(), 0);

    let mut ledger = SanctumClearLedger::new();
    ledger.record_defeat(7);
    ledger.record_defeat(8);
    ledger.record_defeat(9);
    let origin = BlockPos::new(128 as Coord, 72 as Coord, -256 as Coord);
    let mut snap = SanctumStateSnapshot::from_ledger(&ledger, 2, origin);
    assert!(snap.record_ship_looted(42).expect("record ship 42"));
    assert!(snap.record_ship_looted(7).expect("record ship 7"));
    assert!(!snap.record_ship_looted(42).expect("duplicate ship 42"));
    assert!(snap.is_ship_looted(7));
    assert!(snap.is_ship_looted(42));
    assert!(!snap.is_ship_looted(99));
    assert_eq!(snap.looted_ship_ids, vec![7, 42]);
    assert_eq!(snap.unlocked_gate_count(), 3);
    assert!(snap.is_gate_unlocked(0));
    assert!(snap.is_gate_unlocked(2));
    assert!(!snap.is_gate_unlocked(3));

    let bytes = encode_sanctum_state(&snap).expect("encode snapshot");
    let decoded = decode_sanctum_state(&bytes).expect("decode snapshot");
    assert_eq!(decoded, snap);
}

#[test]
fn gate_mask_handles_twenty_gates_and_overflow() {
    assert_eq!(gate_mask_from_count(0), 0);
    assert_eq!(gate_mask_from_count(1), 0b1);
    assert_eq!(
        gate_mask_from_count(SANCTUM_MAX_OUTER_GATES),
        SANCTUM_GATE_MASK_ALL
    );
    assert_eq!(
        gate_mask_from_count(SANCTUM_MAX_OUTER_GATES + 10),
        SANCTUM_GATE_MASK_ALL
    );

    let mut snap = SanctumStateSnapshot::new(BlockPos::new(0, 64, 0));
    assert!(snap.unlock_gate(19));
    assert!(!snap.unlock_gate(19));
    assert!(!snap.unlock_gate(SANCTUM_MAX_OUTER_GATES));
    assert!(snap.is_gate_unlocked(19));
    assert_eq!(snap.unlocked_gate_count(), 1);

    snap.unlocked_gate_mask = 1u32 << SANCTUM_MAX_OUTER_GATES;
    assert_eq!(
        encode_sanctum_state(&snap),
        Err(SanctumCodecError::InvalidGateMask(
            1u32 << SANCTUM_MAX_OUTER_GATES
        ))
    );
}

#[test]
fn roundtrip_extreme_64bit_origin_coords() {
    let origin = BlockPos::new(HORIZONTAL_LIMIT, -12345 as Coord, -HORIZONTAL_LIMIT);
    let mut snap = SanctumStateSnapshot::new(origin);
    snap.first_clear_done = true;
    snap.first_clear_run_id = Some(u64::MAX);
    snap.total_clears = u64::MAX;
    snap.resummon_count = u64::MAX - 1;
    snap.unlocked_gate_mask = SANCTUM_GATE_MASK_ALL;

    let bytes = encode_sanctum_state(&snap).expect("encode extreme");
    let decoded = decode_sanctum_state(&bytes).expect("decode extreme");
    assert_eq!(decoded, snap);
    assert_eq!(decoded.gate_origin, origin);
}

#[test]
fn rejects_corrupt_header_checksum_and_trailing_bytes() {
    let snap = SanctumStateSnapshot::new(BlockPos::new(0, 64, 0));
    let valid = encode_sanctum_state(&snap).expect("encode valid");

    assert_eq!(
        decode_sanctum_state(&valid[..5]),
        Err(SanctumCodecError::Truncated)
    );

    let mut bad_magic = valid.clone();
    bad_magic[0] = b'X';
    resign(&mut bad_magic);
    assert_eq!(
        decode_sanctum_state(&bad_magic),
        Err(SanctumCodecError::BadMagic)
    );

    let mut bad_ver = valid.clone();
    bad_ver[4..6].copy_from_slice(&99u16.to_le_bytes());
    resign(&mut bad_ver);
    assert_eq!(
        decode_sanctum_state(&bad_ver),
        Err(SanctumCodecError::UnsupportedVersion(99))
    );

    let mut bad_crc = valid.clone();
    bad_crc[6] ^= 0x01;
    assert!(matches!(
        decode_sanctum_state(&bad_crc),
        Err(SanctumCodecError::BadChecksum(_, _))
    ));

    let mut trailing = valid.clone();
    trailing.push(0xAA);
    resign(&mut trailing);
    assert_eq!(
        decode_sanctum_state(&trailing),
        Err(SanctumCodecError::TrailingBytes(1))
    );
}

#[test]
fn rejects_inconsistent_clear_and_unsorted_ships() {
    let mut bad_clear = SanctumStateSnapshot::new(BlockPos::new(0, 64, 0));
    bad_clear.first_clear_done = true;
    bad_clear.first_clear_run_id = None;
    assert_eq!(
        encode_sanctum_state(&bad_clear),
        Err(SanctumCodecError::InconsistentFirstClear)
    );

    let mut bad_ships = SanctumStateSnapshot::new(BlockPos::new(0, 64, 0));
    bad_ships.looted_ship_ids = vec![10, 10];
    assert_eq!(
        encode_sanctum_state(&bad_ships),
        Err(SanctumCodecError::UnsortedOrDuplicateShipId(10, 10))
    );

    bad_ships.looted_ship_ids = (0..(SANCTUM_MAX_LOOTED_SHIPS as u64 + 1)).collect();
    assert_eq!(
        encode_sanctum_state(&bad_ships),
        Err(SanctumCodecError::TooManyLootedShips(
            SANCTUM_MAX_LOOTED_SHIPS + 1
        ))
    );
}
