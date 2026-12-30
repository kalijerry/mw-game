use mw_cheats::creator_blocks::{
    crc32_ieee, decode_snapshot, encode_snapshot, BlockFacing, CommandBlockKind, CommandBlockState,
    CreatorBlockSnapshot, JigsawConfig, SnapshotCodecError, StructureBlockConfig, StructureMirror,
    StructureMode, StructureRotation, MAX_CODEC_STRING_LEN, MAX_INTEGRITY_BP, SNAPSHOT_MAGIC,
    SNAPSHOT_VERSION,
};
use mw_coord::Coord;

fn resign(frame: &mut [u8]) {
    let body_end = frame.len() - 4;
    let crc = crc32_ieee(&frame[..body_end]);
    frame[body_end..].copy_from_slice(&crc.to_le_bytes());
}

#[test]
fn command_block_snapshot_roundtrip_and_determinism() {
    let state = CommandBlockState {
        kind: CommandBlockKind::Chain,
        conditional: true,
        always_active: true,
        command: "execute as @p run score add @s pts 1\nsay done".to_owned(),
        last_signal: true,
        last_success: false,
        success_count: 42,
    };
    let snap = CreatorBlockSnapshot::Command(state);
    let encoded_a = encode_snapshot(&snap).expect("encode command snapshot");
    let encoded_b = encode_snapshot(&snap).expect("deterministic re-encode");
    assert_eq!(encoded_a, encoded_b);
    assert_eq!(&encoded_a[0..4], &SNAPSHOT_MAGIC);
    assert_eq!(encoded_a[4], SNAPSHOT_VERSION);
    let decoded = decode_snapshot(&encoded_a).expect("decode command snapshot");
    assert_eq!(decoded, snap);
}

#[test]
fn structure_block_snapshot_preserves_64bit_coords() {
    let offset: [Coord; 3] = [1_000_000_000_000, -42, Coord::MIN / 2];
    let size: [Coord; 3] = [64, 128, 3_000_000_000];
    let cfg = StructureBlockConfig {
        name: "courtyard_gate".to_owned(),
        mode: StructureMode::Load,
        offset,
        size,
        rotation: StructureRotation::Cw90,
        mirror: StructureMirror::LeftRight,
        integrity_bp: 7_500,
        seed: 0x1234_5678_9abc_def0,
        metadata: "anchor=north".to_owned(),
        include_entities: true,
        show_bounding_box: false,
    };
    let snap = CreatorBlockSnapshot::Structure(cfg);
    let encoded = encode_snapshot(&snap).expect("encode structure snapshot");
    let decoded = decode_snapshot(&encoded).expect("decode structure snapshot");
    assert_eq!(decoded, snap);
}

#[test]
fn jigsaw_snapshot_roundtrip_and_validation() {
    let valid = JigsawConfig {
        target_pool: "village/houses".to_owned(),
        name: "door_front".to_owned(),
        target_name: "street_edge".to_owned(),
        final_state: "stone_brick".to_owned(),
        facing: BlockFacing::East,
    };
    let snap = CreatorBlockSnapshot::Jigsaw(valid);
    let encoded = encode_snapshot(&snap).expect("encode jigsaw snapshot");
    let decoded = decode_snapshot(&encoded).expect("decode jigsaw snapshot");
    assert_eq!(decoded, snap);

    let invalid = JigsawConfig {
        target_pool: "bad pool".to_owned(),
        ..JigsawConfig::default()
    };
    assert_eq!(
        encode_snapshot(&CreatorBlockSnapshot::Jigsaw(invalid)),
        Err(SnapshotCodecError::InvalidJigsawField("target_pool"))
    );
}

#[test]
fn rejects_corrupt_header_checksum_and_trailing_bytes() {
    let cmd = CreatorBlockSnapshot::Command(CommandBlockState::new(
        CommandBlockKind::Impulse,
        false,
        false,
        "say hi",
    ));
    let raw = encode_snapshot(&cmd).expect("encode base");

    assert_eq!(
        decode_snapshot(&raw[..4]),
        Err(SnapshotCodecError::TooShort)
    );

    let mut bad_magic = raw.clone();
    bad_magic[0] ^= 0x01;
    assert_eq!(
        decode_snapshot(&bad_magic),
        Err(SnapshotCodecError::BadMagic([b'L', b'W', b'C', b'B']))
    );

    let mut bad_version = raw.clone();
    bad_version[4] = 99;
    assert_eq!(
        decode_snapshot(&bad_version),
        Err(SnapshotCodecError::UnsupportedVersion(99))
    );

    let mut bad_crc = raw.clone();
    bad_crc[6] ^= 0xff;
    assert!(matches!(
        decode_snapshot(&bad_crc),
        Err(SnapshotCodecError::ChecksumMismatch { .. })
    ));

    let mut unknown_tag = raw.clone();
    unknown_tag[5] = 77;
    resign(&mut unknown_tag);
    assert_eq!(
        decode_snapshot(&unknown_tag),
        Err(SnapshotCodecError::UnknownTag(77))
    );

    let mut trailing = raw.clone();
    trailing.insert(trailing.len() - 4, 0xaa);
    resign(&mut trailing);
    assert_eq!(
        decode_snapshot(&trailing),
        Err(SnapshotCodecError::TrailingBytes(1))
    );
}

#[test]
fn rejects_invalid_flags_enums_integrity_and_negative_size() {
    let mut cmd_frame = encode_snapshot(&CreatorBlockSnapshot::Command(CommandBlockState::new(
        CommandBlockKind::Repeat,
        false,
        false,
        "noop",
    )))
    .expect("encode cmd");
    cmd_frame[7] = 0x80;
    resign(&mut cmd_frame);
    assert_eq!(
        decode_snapshot(&cmd_frame),
        Err(SnapshotCodecError::InvalidFlags("command", 0x80))
    );

    let bad_integrity = StructureBlockConfig {
        integrity_bp: MAX_INTEGRITY_BP + 1,
        ..StructureBlockConfig::default()
    };
    assert_eq!(
        encode_snapshot(&CreatorBlockSnapshot::Structure(bad_integrity)),
        Err(SnapshotCodecError::InvalidIntegrity(MAX_INTEGRITY_BP + 1))
    );

    let bad_size = StructureBlockConfig {
        size: [1, -1, 1],
        ..StructureBlockConfig::default()
    };
    assert_eq!(
        encode_snapshot(&CreatorBlockSnapshot::Structure(bad_size)),
        Err(SnapshotCodecError::NegativeSize([1, -1, 1]))
    );

    let long_cmd = CommandBlockState::new(
        CommandBlockKind::Impulse,
        false,
        false,
        "x".repeat(MAX_CODEC_STRING_LEN + 1),
    );
    assert_eq!(
        encode_snapshot(&CreatorBlockSnapshot::Command(long_cmd)),
        Err(SnapshotCodecError::StringTooLong(MAX_CODEC_STRING_LEN + 1))
    );
}

#[test]
fn crc32_ieee_matches_standard_vector() {
    assert_eq!(crc32_ieee(b"123456789"), 0xcbf4_3926);
}
