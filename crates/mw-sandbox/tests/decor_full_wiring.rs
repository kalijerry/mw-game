//! 建筑互动装饰全集跨类型统一快照、确定性排序与异常载荷拒收集成测试。

use std::collections::{BTreeMap, BTreeSet};

use mw_sandbox::building_palette::DyeColor;
use mw_sandbox::decor_book::{DraftBook, SignedBook};
use mw_sandbox::decor_display::{
    ArmorStand, DecoratedPot, DisplayFrame, FlowerPot, FrameFacing, FrameKind, PotFace, StandSlot,
};
use mw_sandbox::decor_painting::select_painting;
use mw_sandbox::decor_persist::{
    decode_anchored_snapshot, encode_anchored_snapshot, DecorPersistError, DecorSnapshot,
    DECOR_PERSIST_MAGIC,
};
use mw_sandbox::decor_props::{CellCoord, HorizontalDir};
use mw_sandbox::decor_sign::{SignKind, SignSide, SignState, SignWood};
use mw_sandbox::decor_storage::{
    BookKind, CarvedBookcase, DisplayShelf, ReadingLectern, StoredStack, StoredVolume,
};
use mw_world::Coord;

fn build_signed_manual() -> SignedBook {
    let mut draft = DraftBook::new();
    draft.set_page(0, "工坊总则\n第一条：稳态优先").unwrap();
    draft.append_page("第二条：核对坐标精度").unwrap();
    draft.append_page("第三条：存档校验闭环").unwrap();
    draft.sign("北境工坊志", "甲班记录员").unwrap()
}

fn build_all_snapshots(book: &SignedBook) -> Vec<(CellCoord, DecorSnapshot)> {
    let mut shelf = DisplayShelf::new();
    let _ = shelf
        .swap_slot(0, Some(StoredStack::new("spruce_beam", 6)))
        .unwrap();
    let _ = shelf
        .swap_slot(1, Some(StoredStack::new("brass_gear", 3)))
        .unwrap();

    let mut bookcase = CarvedBookcase::new();
    bookcase
        .insert(0, StoredVolume::new(BookKind::SignedBook, book.title()))
        .unwrap();
    bookcase
        .insert(2, StoredVolume::new(BookKind::Scroll, "引水渠图纸"))
        .unwrap();
    bookcase
        .insert(5, StoredVolume::new(BookKind::PlainBook, "材料清单"))
        .unwrap();

    let mut lectern = ReadingLectern::new();
    lectern.place_book(book.page_count() as u16).unwrap();
    let _ = lectern.turn_page(2).unwrap();

    let mut frame = DisplayFrame::new(FrameKind::Luminous, FrameFacing::West);
    frame.set_invisible(true);
    let _ = frame.place_item("wind_dial");
    let _ = frame.rotate();
    let _ = frame.rotate();

    let mut stand = ArmorStand::new();
    stand.show_arms = true;
    stand
        .equip(StandSlot::Head, Some("iron_helmet".to_string()))
        .unwrap();
    stand
        .equip(StandSlot::MainHand, Some("copper_pick".to_string()))
        .unwrap();
    let _ = stand.apply_signal_pose(4);

    let mut flower_pot = FlowerPot::new();
    flower_pot.plant("blue_orchid").unwrap();

    let shards = [
        Some("shard_wave".to_string()),
        Some("shard_sun".to_string()),
        None,
        Some("shard_arch".to_string()),
    ];
    let mut decorated_pot = DecoratedPot::with_capacity(shards, 24).unwrap();
    assert_eq!(decorated_pot.insert("clay_ball", 15).unwrap(), 15);
    assert_eq!(decorated_pot.shard(PotFace::Right), Some("shard_sun"));

    let far_pos: Coord = 9_000_000_000_017;
    let far_neg: Coord = -8_500_000_000_023;
    vec![
        ((far_pos, 128, far_neg), DecorSnapshot::Shelf(shelf)),
        (
            (i64::MIN + 3, 0, i64::MAX - 5),
            DecorSnapshot::Bookcase(bookcase),
        ),
        ((far_neg, -64, far_pos), DecorSnapshot::Lectern(lectern)),
        ((0, 64, far_neg), DecorSnapshot::Frame(frame)),
        ((far_pos, 64, 0), DecorSnapshot::Stand(stand)),
        ((-42, 32, -99), DecorSnapshot::FlowerPot(flower_pot)),
        (
            (i64::MAX - 9, 16, i64::MIN + 13),
            DecorSnapshot::DecoratedPot(decorated_pot),
        ),
    ]
}

fn build_sign_record() -> (CellCoord, SignState) {
    let mut sign = SignState::new(SignKind::Hanging, SignWood::Cherry);
    sign.set_line(SignSide::Front, 0, "展厅总览").unwrap();
    sign.set_line(SignSide::Back, 3, "请勿触碰展品").unwrap();
    sign.dye_face(SignSide::Front, DyeColor::Cyan).unwrap();
    sign.apply_glow_ink(SignSide::Front).unwrap();
    assert!(sign.wax());
    ((-1_234_567_890_123, 72, 2_345_678_901_234), sign)
}

#[test]
fn all_snapshot_variants_round_trip_and_sort_deterministically() {
    let book = build_signed_manual();
    let entries = build_all_snapshots(&book);
    assert_eq!(entries.len(), 7);

    // 分别按正序与逆序写入有序映射，序列化结果与键序必须完全一致。
    let mut forward = BTreeMap::new();
    for (coord, snap) in &entries {
        forward.insert(*coord, encode_anchored_snapshot(*coord, snap));
    }
    let mut reverse = BTreeMap::new();
    for (coord, snap) in entries.iter().rev() {
        reverse.insert(*coord, encode_anchored_snapshot(*coord, snap));
    }

    assert_eq!(forward.len(), 7);
    assert_eq!(
        forward.keys().copied().collect::<Vec<_>>(),
        reverse.keys().copied().collect::<Vec<_>>()
    );
    assert_eq!(forward, reverse);

    // 按原始条目逐一核对锚点与语义状态完全还原。
    for (expected_coord, expected_snap) in &entries {
        let bytes = &forward[expected_coord];
        let (decoded_coord, decoded_snap) = decode_anchored_snapshot(bytes).unwrap();
        assert_eq!(decoded_coord, *expected_coord);
        assert_eq!(&decoded_snap, expected_snap);
    }

    // 同一份快照重复编码应逐字节相同。
    let (sample_coord, sample_snap) = &entries[1];
    assert_eq!(
        encode_anchored_snapshot(*sample_coord, sample_snap),
        encode_anchored_snapshot(*sample_coord, sample_snap)
    );
}

#[test]
fn book_sign_painting_and_snapshots_wire_together_deterministically() {
    let original = build_signed_manual();
    let copy1 = original.duplicate().unwrap();
    let decoded_book = SignedBook::decode(&copy1.encode()).unwrap();
    assert_eq!(decoded_book, copy1);

    let mut bookcase = CarvedBookcase::new();
    bookcase
        .insert(
            3,
            StoredVolume::new(BookKind::SignedBook, decoded_book.title()),
        )
        .unwrap();
    let mut lectern = ReadingLectern::new();
    lectern
        .place_book(decoded_book.page_count() as u16)
        .unwrap();
    let _ = lectern.turn_page(3).unwrap();

    let bc_anchor: CellCoord = (-5_000_000_000_000, 64, 5_000_000_000_000);
    let lc_anchor: CellCoord = (-5_000_000_000_001, 64, 5_000_000_000_000);
    let (_, bc_restored) = decode_anchored_snapshot(&encode_anchored_snapshot(
        bc_anchor,
        &DecorSnapshot::Bookcase(bookcase.clone()),
    ))
    .unwrap();
    let (_, lc_restored) = decode_anchored_snapshot(&encode_anchored_snapshot(
        lc_anchor,
        &DecorSnapshot::Lectern(lectern.clone()),
    ))
    .unwrap();
    assert_eq!(bc_restored, DecorSnapshot::Bookcase(bookcase));
    assert_eq!(lc_restored, DecorSnapshot::Lectern(lectern));

    // 告示牌双面文本编码往返并与快照锚点互不冲突。
    let (sign_anchor, sign) = build_sign_record();
    let sign_restored = SignState::decode(&sign.encode()).unwrap();
    assert_eq!(sign_restored, sign);
    assert!(sign_restored.is_waxed());

    // 画作在大负坐标上确定性选型，占用格无重复且与装饰锚点集合互斥。
    let painting_anchor: CellCoord = (4_000_000_000_000, 70, -4_000_000_000_000);
    let painting_a =
        select_painting(painting_anchor, HorizontalDir::South, 4, 2, None, 2026).unwrap();
    let painting_b =
        select_painting(painting_anchor, HorizontalDir::South, 4, 2, None, 2026).unwrap();
    assert_eq!(painting_a, painting_b);

    let mut all_anchors: BTreeSet<CellCoord> =
        [bc_anchor, lc_anchor, sign_anchor].into_iter().collect();
    for cell in painting_a.occupied_cells() {
        assert!(
            all_anchors.insert(cell),
            "unexpected anchor collision: {cell:?}"
        );
    }
}

#[test]
fn anchored_snapshot_rejects_corrupt_and_malformed_payloads() {
    let coord: CellCoord = (-999_999_999_999, 64, 888_888_888_888);
    let mut frame = DisplayFrame::new(FrameKind::Standard, FrameFacing::North);
    let _ = frame.place_item("lantern_core");
    let valid = encode_anchored_snapshot(coord, &DecorSnapshot::Frame(frame));

    // 魔数错误与版本不支持。
    let mut bad_magic = valid.clone();
    bad_magic[0] ^= 0xFF;
    assert_eq!(
        decode_anchored_snapshot(&bad_magic),
        Err(DecorPersistError::BadHeader)
    );

    let mut bad_ver = valid.clone();
    bad_ver[DECOR_PERSIST_MAGIC.len()] = 77;
    assert_eq!(
        decode_anchored_snapshot(&bad_ver),
        Err(DecorPersistError::UnsupportedVersion(77))
    );

    // 外层记录标签错误与内层 snapshot_kind 标签未知。
    let mut bad_outer_tag = valid.clone();
    bad_outer_tag[DECOR_PERSIST_MAGIC.len() + 1] = 200;
    assert_eq!(
        decode_anchored_snapshot(&bad_outer_tag),
        Err(DecorPersistError::InvalidTag("anchored_snapshot", 200))
    );

    let kind_offset = DECOR_PERSIST_MAGIC.len() + 2 + 3 * 8;
    let mut bad_kind = valid.clone();
    bad_kind[kind_offset] = 99;
    assert_eq!(
        decode_anchored_snapshot(&bad_kind),
        Err(DecorPersistError::InvalidTag("snapshot_kind", 99))
    );

    // 截断（头部/坐标/载荷）与多余尾字节。
    for cut in [0, 4, DECOR_PERSIST_MAGIC.len() + 2 + 12, valid.len() - 1] {
        assert_eq!(
            decode_anchored_snapshot(&valid[..cut]),
            Err(DecorPersistError::UnexpectedEof)
        );
    }
    let mut trailing = valid.clone();
    trailing.extend_from_slice(&[0xDE, 0xAD]);
    assert_eq!(
        decode_anchored_snapshot(&trailing),
        Err(DecorPersistError::TrailingBytes(2))
    );

    // 非法布尔标志与非法展示框旋转档位。
    let mut bad_bool = valid.clone();
    bad_bool[kind_offset + 3] = 2;
    assert_eq!(
        decode_anchored_snapshot(&bad_bool),
        Err(DecorPersistError::InvalidBool(2))
    );

    let mut bad_rot = valid.clone();
    bad_rot[kind_offset + 4] = 8;
    assert_eq!(
        decode_anchored_snapshot(&bad_rot),
        Err(DecorPersistError::InvalidRotation(8))
    );

    // 陶罐储物数量超出上限必须拒收。
    let pot = DecoratedPot::with_capacity([None, None, None, None], 8).unwrap();
    let mut pot_bytes = encode_anchored_snapshot(coord, &DecorSnapshot::DecoratedPot(pot));
    pot_bytes.pop();
    pot_bytes.push(1);
    let key = b"clay_ball";
    pot_bytes.extend_from_slice(&(key.len() as u16).to_le_bytes());
    pot_bytes.extend_from_slice(key);
    pot_bytes.extend_from_slice(&9u16.to_le_bytes());
    assert_eq!(
        decode_anchored_snapshot(&pot_bytes),
        Err(DecorPersistError::InvalidCount {
            field: "pot_stored",
            got: 9,
            max: 8,
        })
    );
}
