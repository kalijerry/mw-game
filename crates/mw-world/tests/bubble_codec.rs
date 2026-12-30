use mw_world::bubble_codec::{
    decode_bubble_snapshot, encode_bubble_snapshot, validate_geyser_state, BubbleColumnRecord,
    BubbleSnapshot, GeyserRecord, RegenRecord, BUBBLE_CODEC_MAGIC, BUBBLE_CODEC_VERSION,
};
use mw_world::{
    BlockPos, BubbleKind, Coord, GeyserMode, GeyserState, RegenProduct, MAX_BUBBLE_COLUMN_HEIGHT,
};

fn sample_snapshot() -> BubbleSnapshot {
    let big_x: Coord = 1_000_000_000_000;
    let big_z: Coord = -2_000_000_000_000;
    BubbleSnapshot {
        columns: vec![
            BubbleColumnRecord {
                pos: BlockPos::new(big_x, 12, big_z),
                kind: BubbleKind::Up,
                height: 8,
            },
            BubbleColumnRecord {
                pos: BlockPos::new(big_x + 4, 20, big_z),
                kind: BubbleKind::Down,
                height: MAX_BUBBLE_COLUMN_HEIGHT as u8,
            },
        ],
        geysers: vec![
            GeyserRecord {
                pos: BlockPos::new(-50, 40, -10),
                state: GeyserState {
                    mode: GeyserMode::DormantToxic,
                    water_depth: 2,
                    erupting: false,
                    lift_height: 0,
                    emits_toxic_gas: true,
                },
            },
            GeyserRecord {
                pos: BlockPos::new(10, 40, 0),
                state: GeyserState {
                    mode: GeyserMode::Periodic,
                    water_depth: 4,
                    erupting: true,
                    lift_height: 20,
                    emits_toxic_gas: false,
                },
            },
            GeyserRecord {
                pos: BlockPos::new(big_x, 40, big_z),
                state: GeyserState {
                    mode: GeyserMode::Continuous,
                    water_depth: 3,
                    erupting: true,
                    lift_height: 15,
                    emits_toxic_gas: false,
                },
            },
        ],
        regens: vec![
            RegenRecord {
                pos: BlockPos::new(0, 64, 0),
                product: RegenProduct::Cobblestone,
                scheduled_ms: 1_500,
            },
            RegenRecord {
                pos: BlockPos::new(1, 64, 0),
                product: RegenProduct::Stone,
                scheduled_ms: 2_000,
            },
            RegenRecord {
                pos: BlockPos::new(2, 64, 0),
                product: RegenProduct::Obsidian,
                scheduled_ms: 3_000,
            },
            RegenRecord {
                pos: BlockPos::new(3, 64, 0),
                product: RegenProduct::Basalt,
                scheduled_ms: 4_000,
            },
            RegenRecord {
                pos: BlockPos::new(4, 64, 0),
                product: RegenProduct::BrittleIce,
                scheduled_ms: 5_000,
            },
        ],
    }
}

#[test]
fn roundtrip_and_determinism() {
    let snap = sample_snapshot();
    let a = encode_bubble_snapshot(&snap).expect("encode a");
    let b = encode_bubble_snapshot(&snap).expect("encode b");
    assert_eq!(a, b);
    assert_eq!(&a[..4], BUBBLE_CODEC_MAGIC);
    assert_eq!(a[4], BUBBLE_CODEC_VERSION);
    let decoded = decode_bubble_snapshot(&a).expect("decode");
    assert_eq!(decoded, snap);

    let empty = BubbleSnapshot::default();
    let empty_bytes = encode_bubble_snapshot(&empty).expect("encode empty");
    assert_eq!(
        decode_bubble_snapshot(&empty_bytes).expect("decode empty"),
        empty
    );
}

#[test]
fn rejects_corrupt_header_checksum_and_trailing_bytes() {
    let snap = sample_snapshot();
    let bytes = encode_bubble_snapshot(&snap).expect("encode");

    let mut bad_magic = bytes.clone();
    bad_magic[0] ^= 0xff;
    assert!(decode_bubble_snapshot(&bad_magic).is_err());

    let mut bad_ver = bytes.clone();
    bad_ver[4] = BUBBLE_CODEC_VERSION + 1;
    assert!(decode_bubble_snapshot(&bad_ver).is_err());

    let mut bad_crc = bytes.clone();
    let last = bad_crc.len() - 1;
    bad_crc[last] ^= 0x01;
    assert!(decode_bubble_snapshot(&bad_crc).is_err());

    let mut trailing = bytes.clone();
    trailing.push(0);
    assert!(decode_bubble_snapshot(&trailing).is_err());

    assert!(decode_bubble_snapshot(&bytes[..bytes.len() - 1]).is_err());
    assert!(decode_bubble_snapshot(&[]).is_err());
}

#[test]
fn rejects_unsorted_and_invalid_invariants() {
    let mut unsorted = sample_snapshot();
    unsorted.columns.swap(0, 1);
    assert!(encode_bubble_snapshot(&unsorted).is_err());

    let mut duplicate = sample_snapshot();
    duplicate.regens[1].pos = duplicate.regens[0].pos;
    assert!(encode_bubble_snapshot(&duplicate).is_err());

    let mut bad_height = sample_snapshot();
    bad_height.columns[0].height = 0;
    assert!(encode_bubble_snapshot(&bad_height).is_err());
    bad_height.columns[0].height = MAX_BUBBLE_COLUMN_HEIGHT as u8 + 1;
    assert!(encode_bubble_snapshot(&bad_height).is_err());

    assert!(validate_geyser_state(GeyserState {
        mode: GeyserMode::DormantToxic,
        water_depth: 2,
        erupting: true,
        lift_height: 10,
        emits_toxic_gas: true,
    })
    .is_err());
    assert!(validate_geyser_state(GeyserState {
        mode: GeyserMode::Periodic,
        water_depth: 0,
        erupting: true,
        lift_height: 0,
        emits_toxic_gas: false,
    })
    .is_err());
    assert!(validate_geyser_state(GeyserState {
        mode: GeyserMode::Continuous,
        water_depth: 2,
        erupting: true,
        lift_height: 20,
        emits_toxic_gas: false,
    })
    .is_err());
    assert!(validate_geyser_state(GeyserState {
        mode: GeyserMode::Continuous,
        water_depth: 2,
        erupting: false,
        lift_height: 0,
        emits_toxic_gas: true,
    })
    .is_err());
}
