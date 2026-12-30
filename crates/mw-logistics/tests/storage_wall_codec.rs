use mw_coord::coord;
use mw_logistics::logistics_bulk_barrels::Barrel;
use mw_logistics::storage_wall::{
    decode_compress_ladder, decode_wall_snapshot, encode_compress_ladder, encode_wall_snapshot,
    BulkSlotRecord, CompressBarrel, CompressLadder, CompressSlotRecord, StorageWall,
    WallCodecError, WallSlotRecord, WallSnapshot, WallUnit, MAX_LABEL_BYTES, WALL_CODEC_VERSION,
};
use mw_logistics::Cell;

const NUGGET: u32 = 10;
const INGOT: u32 = 11;
const BLOCK: u32 = 12;
const ORE: u32 = 20;

fn far_origin() -> Cell {
    [coord(5_000_000_000), coord(64), coord(-3_000_000_000)]
}

#[test]
fn compress_ladder_round_trip_and_errors() {
    let ladder = CompressLadder::triad(NUGGET, INGOT, BLOCK).unwrap();
    let encoded = encode_compress_ladder(&ladder).unwrap();
    assert_eq!(encoded[0], WALL_CODEC_VERSION);
    let decoded = decode_compress_ladder(&encoded).unwrap();
    assert_eq!(decoded, ladder);

    assert_eq!(decode_compress_ladder(&[]), Err(WallCodecError::Empty));
    let mut bad_ver = encoded.clone();
    bad_ver[0] = WALL_CODEC_VERSION + 1;
    assert_eq!(
        decode_compress_ladder(&bad_ver),
        Err(WallCodecError::UnsupportedVersion(WALL_CODEC_VERSION + 1))
    );
    let mut trailing = encoded.clone();
    trailing.push(0xAA);
    assert_eq!(
        decode_compress_ladder(&trailing),
        Err(WallCodecError::TrailingBytes(1))
    );
    assert_eq!(
        decode_compress_ladder(&encoded[..encoded.len() - 1]),
        Err(WallCodecError::Truncated)
    );
}

#[test]
fn wall_snapshot_round_trip_with_far_coords_and_determinism() {
    let origin = far_origin();
    let mut wall = StorageWall::new(origin).with_range(4);

    let mut bulk = Barrel::new();
    bulk.add_expander().unwrap();
    bulk.insert(ORE, 5_000);
    bulk.fit_void(ORE).unwrap();
    bulk.insert(ORE, 4_000); // 3,192 kept (cap 8,192), 808 voided
    bulk.label = Some("ore-main".to_string());
    let bulk_cell = [origin[0] + coord(1), origin[1], origin[2]];
    wall.connect(bulk_cell, WallUnit::Bulk(bulk)).unwrap();

    let ladder = CompressLadder::triad(NUGGET, INGOT, BLOCK).unwrap();
    let mut comp = CompressBarrel::new(ladder, 200)
        .with_locked(true)
        .with_void_overflow(true);
    let out = comp.insert(INGOT, 25); // cap 200 base -> 22 ingots (198) stored, 3 (27) voided
    assert_eq!(out.stored, 22);
    assert_eq!(out.voided, 3);
    let comp_cell = [origin[0] - coord(2), origin[1] + coord(1), origin[2]];
    wall.connect(comp_cell, WallUnit::Compress(comp.clone()))
        .unwrap();

    let snap = WallSnapshot::from_wall(&wall);
    let bytes_a = encode_wall_snapshot(&snap).unwrap();
    let bytes_b = encode_wall_snapshot(&snap).unwrap();
    assert_eq!(bytes_a, bytes_b);

    let decoded = decode_wall_snapshot(&bytes_a).unwrap();
    assert_eq!(decoded, snap);

    let restored_comp = match &decoded.slots[0].1 {
        WallSlotRecord::Compress(rec) => rec.to_barrel().unwrap(),
        WallSlotRecord::Bulk(_) => panic!("expected compress slot first"),
    };
    assert_eq!(restored_comp, comp);
}

#[test]
fn validation_rejects_bad_bulk_and_compress_records() {
    let bad_expanders = BulkSlotRecord {
        kind: Some(ORE),
        count: 10,
        expanders: 5,
        lock_open: false,
        void_confirmed: None,
        label: None,
        destroyed: 0,
    };
    assert_eq!(
        bad_expanders.validate(),
        Err(WallCodecError::TooManyExpanders(5))
    );

    let count_no_kind = BulkSlotRecord {
        kind: None,
        count: 1,
        expanders: 0,
        lock_open: false,
        void_confirmed: None,
        label: None,
        destroyed: 0,
    };
    assert_eq!(
        count_no_kind.validate(),
        Err(WallCodecError::CountWithoutKind)
    );

    let void_no_kind = BulkSlotRecord {
        kind: None,
        count: 0,
        expanders: 0,
        lock_open: false,
        void_confirmed: Some(ORE),
        label: None,
        destroyed: 0,
    };
    assert_eq!(
        void_no_kind.validate(),
        Err(WallCodecError::VoidWithoutKind)
    );

    let void_mismatch = BulkSlotRecord {
        kind: Some(ORE),
        count: 1,
        expanders: 0,
        lock_open: false,
        void_confirmed: Some(INGOT),
        label: None,
        destroyed: 0,
    };
    assert_eq!(
        void_mismatch.validate(),
        Err(WallCodecError::VoidKindMismatch)
    );

    let long_label = BulkSlotRecord {
        kind: Some(ORE),
        count: 1,
        expanders: 0,
        lock_open: false,
        void_confirmed: None,
        label: Some("x".repeat(MAX_LABEL_BYTES + 1)),
        destroyed: 0,
    };
    assert_eq!(
        long_label.validate(),
        Err(WallCodecError::LabelTooLong(MAX_LABEL_BYTES + 1))
    );

    let ladder = CompressLadder::triad(NUGGET, INGOT, BLOCK).unwrap();
    let over_cap = CompressSlotRecord {
        ladder,
        total: 101,
        capacity: 100,
        locked: true,
        void_overflow: false,
        destroyed: 0,
    };
    assert_eq!(over_cap.validate(), Err(WallCodecError::OverCapacity));
}

#[test]
fn snapshot_validation_rejects_range_duplicate_and_unsorted_cells() {
    let origin = far_origin();
    let c1 = [origin[0] + coord(1), origin[1], origin[2]];
    let c2 = [origin[0] + coord(2), origin[1], origin[2]];
    let far = [origin[0] + coord(9), origin[1], origin[2]];
    let empty_bulk = WallSlotRecord::Bulk(BulkSlotRecord {
        kind: None,
        count: 0,
        expanders: 0,
        lock_open: false,
        void_confirmed: None,
        label: None,
        destroyed: 0,
    });

    let dup = WallSnapshot {
        origin,
        range: 4,
        slots: vec![(c1, empty_bulk.clone()), (c1, empty_bulk.clone())],
    };
    assert_eq!(dup.validate(), Err(WallCodecError::DuplicateCell(c1)));

    let unsorted = WallSnapshot {
        origin,
        range: 4,
        slots: vec![(c2, empty_bulk.clone()), (c1, empty_bulk.clone())],
    };
    assert_eq!(unsorted.validate(), Err(WallCodecError::UnsortedCells));

    let out_of_range = WallSnapshot {
        origin,
        range: 4,
        slots: vec![(far, empty_bulk.clone())],
    };
    assert_eq!(
        out_of_range.validate(),
        Err(WallCodecError::OutOfRange(far))
    );

    let bad_range = WallSnapshot {
        origin,
        range: -1,
        slots: vec![],
    };
    assert_eq!(bad_range.validate(), Err(WallCodecError::InvalidRange(-1)));
}

#[test]
fn decoder_rejects_corrupted_tag_and_flags() {
    let origin = [coord(0), coord(0), coord(0)];
    let slot_cell = [coord(1), coord(0), coord(0)];
    let snap = WallSnapshot {
        origin,
        range: 4,
        slots: vec![(
            slot_cell,
            WallSlotRecord::Bulk(BulkSlotRecord {
                kind: None,
                count: 0,
                expanders: 0,
                lock_open: false,
                void_confirmed: None,
                label: None,
                destroyed: 0,
            }),
        )],
    };
    let encoded = encode_wall_snapshot(&snap).unwrap();

    // Header: 1 (ver) + 3 (origin 0,0,0 varint) + 4 (range) + 4 (count) = 12 bytes
    // Slot: 3 (cell 1,0,0 varint) + 1 (tag at index 15) + 1 (flags at index 16)
    let mut bad_tag = encoded.clone();
    bad_tag[15] = 99;
    assert_eq!(
        decode_wall_snapshot(&bad_tag),
        Err(WallCodecError::InvalidUnitTag(99))
    );

    let mut bad_flags = encoded;
    bad_flags[16] = 0b1000_0000;
    assert_eq!(
        decode_wall_snapshot(&bad_flags),
        Err(WallCodecError::InvalidFlags(0b1000_0000))
    );
}
