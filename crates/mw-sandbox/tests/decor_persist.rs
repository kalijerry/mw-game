//! 建筑互动装饰二进制存档编解码与恢复校验集成测试。

use mw_sandbox::decor_display::{
    ArmorStand, DecoratedPot, DisplayFrame, FlowerPot, FrameFacing, FrameKind, PotFace, StandPose,
    StandSlot,
};
use mw_sandbox::decor_persist::{
    decode_anchored_snapshot, decode_armor_stand, decode_carved_bookcase, decode_decorated_pot,
    decode_display_frame, decode_display_shelf, decode_flower_pot, decode_reading_lectern,
    encode_anchored_snapshot, encode_armor_stand, encode_carved_bookcase, encode_decorated_pot,
    encode_display_frame, encode_display_shelf, encode_flower_pot, encode_reading_lectern,
    DecorPersistError, DecorSnapshot, DECOR_PERSIST_MAGIC,
};
use mw_sandbox::decor_storage::{
    BookKind, CarvedBookcase, DisplayShelf, ReadingLectern, StoredStack, StoredVolume,
};
use mw_world::Coord;

#[test]
fn shelf_and_bookcase_round_trip() {
    let mut shelf = DisplayShelf::new();
    let _ = shelf
        .swap_slot(0, Some(StoredStack::new("oak_plank", 12)))
        .unwrap();
    let _ = shelf
        .swap_slot(2, Some(StoredStack::new("iron_ingot", 4)))
        .unwrap();
    let bytes = encode_display_shelf(&shelf);
    assert_eq!(decode_display_shelf(&bytes).unwrap(), shelf);

    let mut bookcase = CarvedBookcase::new();
    bookcase
        .insert(1, StoredVolume::new(BookKind::SignedBook, "工坊手记"))
        .unwrap();
    bookcase
        .insert(4, StoredVolume::new(BookKind::Scroll, "矿脉图"))
        .unwrap();
    bookcase
        .insert(5, StoredVolume::new(BookKind::DraftBook, "草稿"))
        .unwrap();
    let _ = bookcase.take(5).unwrap();
    assert_eq!(bookcase.comparator_signal(), 6);

    let bc_bytes = encode_carved_bookcase(&bookcase);
    let restored = decode_carved_bookcase(&bc_bytes).unwrap();
    assert_eq!(restored, bookcase);
    assert_eq!(restored.comparator_signal(), 6);
    assert!(restored.slot(5).is_none());

    let empty_bc = CarvedBookcase::new();
    assert_eq!(
        decode_carved_bookcase(&encode_carved_bookcase(&empty_bc)).unwrap(),
        empty_bc
    );
}

#[test]
fn lectern_round_trip_and_pulse() {
    let empty = ReadingLectern::new();
    assert_eq!(
        decode_reading_lectern(&encode_reading_lectern(&empty)).unwrap(),
        empty
    );

    let mut lectern = ReadingLectern::new();
    lectern.place_book(10).unwrap();
    assert!(lectern.turn_page(7).unwrap());
    assert!(lectern.pulse_active());
    let decoded = decode_reading_lectern(&encode_reading_lectern(&lectern)).unwrap();
    assert_eq!(decoded, lectern);
    assert!(decoded.pulse_active());
    assert_eq!(decoded.current_page(), 7);

    lectern.advance_step();
    assert!(!lectern.pulse_active());
    let settled = decode_reading_lectern(&encode_reading_lectern(&lectern)).unwrap();
    assert_eq!(settled, lectern);
    assert!(!settled.pulse_active());

    let mut first_page_pulse = ReadingLectern::new();
    first_page_pulse.place_book(3).unwrap();
    let _ = first_page_pulse.turn_page(2).unwrap();
    let _ = first_page_pulse.turn_page(1).unwrap();
    assert!(first_page_pulse.pulse_active());
    assert_eq!(
        decode_reading_lectern(&encode_reading_lectern(&first_page_pulse)).unwrap(),
        first_page_pulse
    );
}

#[test]
fn display_frame_and_armor_stand_round_trip() {
    let mut frame = DisplayFrame::new(FrameKind::Luminous, FrameFacing::East);
    frame.set_invisible(true);
    let _ = frame.place_item("compass_dial");
    let _ = frame.rotate();
    let _ = frame.rotate();
    let _ = frame.rotate();
    let f_bytes = encode_display_frame(&frame);
    let decoded_frame = decode_display_frame(&f_bytes).unwrap();
    assert_eq!(decoded_frame, frame);
    assert_eq!(decoded_frame.comparator_signal(), 4);

    let mut stand = ArmorStand::new();
    stand.show_arms = true;
    stand.has_base_plate = false;
    stand
        .equip(StandSlot::Head, Some("iron_helmet".to_string()))
        .unwrap();
    stand
        .equip(StandSlot::Chest, Some("wind_glider".to_string()))
        .unwrap();
    stand
        .equip(StandSlot::MainHand, Some("copper_pick".to_string()))
        .unwrap();
    assert_eq!(stand.apply_signal_pose(5), StandPose::Wave);
    let s_bytes = encode_armor_stand(&stand);
    assert_eq!(decode_armor_stand(&s_bytes).unwrap(), stand);
}

#[test]
fn flower_pot_and_decorated_pot_round_trip() {
    let mut flower = FlowerPot::new();
    flower.plant("blue_orchid").unwrap();
    assert_eq!(
        decode_flower_pot(&encode_flower_pot(&flower)).unwrap(),
        flower
    );

    let shards = [
        Some("shard_wave".to_string()),
        None,
        Some("shard_leaf".to_string()),
        Some("shard_arch".to_string()),
    ];
    let mut pot = DecoratedPot::with_capacity(shards, 32).unwrap();
    assert_eq!(pot.insert("clay_ball", 19).unwrap(), 19);
    assert_eq!(pot.shard(PotFace::Front), Some("shard_wave"));
    let p_bytes = encode_decorated_pot(&pot);
    let decoded_pot = decode_decorated_pot(&p_bytes).unwrap();
    assert_eq!(decoded_pot, pot);
    assert_eq!(decoded_pot.max_stack(), 32);
    assert_eq!(decoded_pot.comparator_signal(), pot.comparator_signal());
}

#[test]
fn anchored_snapshot_preserves_64bit_coord() {
    let coord: (Coord, Coord, Coord) = (i64::MIN + 7, 64, i64::MAX - 11);
    let mut frame = DisplayFrame::new(FrameKind::Standard, FrameFacing::North);
    let _ = frame.place_item("lantern_core");
    let snap = DecorSnapshot::Frame(frame);
    let bytes = encode_anchored_snapshot(coord, &snap);
    let (decoded_coord, decoded_snap) = decode_anchored_snapshot(&bytes).unwrap();
    assert_eq!(decoded_coord, coord);
    assert_eq!(decoded_snap, snap);
}

#[test]
fn rejects_corrupt_truncated_and_invalid_payloads() {
    let shelf = DisplayShelf::new();
    let valid = encode_display_shelf(&shelf);
    assert_eq!(
        decode_display_shelf(&valid[..valid.len() - 1]),
        Err(DecorPersistError::UnexpectedEof)
    );
    let mut trailing = valid.clone();
    trailing.push(0xAA);
    assert_eq!(
        decode_display_shelf(&trailing),
        Err(DecorPersistError::TrailingBytes(1))
    );
    let mut bad_magic = valid.clone();
    bad_magic[0] = b'X';
    assert_eq!(
        decode_display_shelf(&bad_magic),
        Err(DecorPersistError::BadHeader)
    );
    let mut bad_ver = valid.clone();
    bad_ver[DECOR_PERSIST_MAGIC.len()] = 99;
    assert_eq!(
        decode_display_shelf(&bad_ver),
        Err(DecorPersistError::UnsupportedVersion(99))
    );
    assert!(matches!(
        decode_reading_lectern(&valid),
        Err(DecorPersistError::InvalidTag("reading_lectern", _))
    ));

    let mut bad_pot = encode_flower_pot(&FlowerPot::new());
    bad_pot.pop();
    bad_pot.push(1);
    let key = b"not_a_plant";
    bad_pot.extend_from_slice(&(key.len() as u16).to_le_bytes());
    bad_pot.extend_from_slice(key);
    assert!(matches!(
        decode_flower_pot(&bad_pot),
        Err(DecorPersistError::Display(_))
    ));
}
