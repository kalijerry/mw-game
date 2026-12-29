//! 展示与陈列件 + 书面成书规则（#6248 第 2 个纯底座切片）确定性集成测试。

use mw_sandbox::decor_book::{
    BookError, CopyGeneration, DraftBook, SignedBook, MAX_BOOK_AUTHOR_CHARS, MAX_BOOK_PAGES,
    MAX_BOOK_TITLE_CHARS, MAX_PAGE_CHARS,
};
use mw_sandbox::decor_display::{
    can_equip_in_slot, is_pottable, ArmorStand, DecoratedPot, DisplayError, DisplayFrame,
    FlowerPot, FrameFacing, FrameKind, PotFace, StandPose, StandSlot, DEFAULT_POT_CAPACITY,
    PLAIN_POT_BRICK_KEY,
};
use mw_world::Coord;

#[test]
fn display_frame_six_faces_rotation_and_comparator() {
    let normals: [(Coord, Coord, Coord); 6] = FrameFacing::ALL.map(FrameFacing::normal);
    assert_eq!(
        normals,
        [
            (0, -1, 0),
            (0, 1, 0),
            (0, 0, -1),
            (0, 0, 1),
            (-1, 0, 0),
            (1, 0, 0),
        ]
    );

    let mut frame = DisplayFrame::new(FrameKind::Luminous, FrameFacing::North);
    assert!(frame.is_luminous());
    assert!(!frame.is_invisible());
    frame.set_invisible(true);
    assert!(frame.is_invisible());
    assert_eq!(frame.comparator_signal(), 0);
    assert_eq!(frame.rotate(), None);

    assert_eq!(frame.place_item("compass"), None);
    assert_eq!(frame.item(), Some("compass"));
    assert_eq!(frame.rotation(), 0);
    assert_eq!(frame.comparator_signal(), 1);

    for step in 1..8u8 {
        assert_eq!(frame.rotate(), Some(step));
        assert_eq!(frame.comparator_signal(), step + 1);
    }
    assert_eq!(frame.rotate(), Some(0));
    assert_eq!(frame.comparator_signal(), 1);

    assert_eq!(frame.place_item("map_sheet"), Some("compass".to_string()));
    assert_eq!(frame.take_item(), Some("map_sheet".to_string()));
    assert_eq!(frame.rotation(), 0);
    assert_eq!(frame.comparator_signal(), 0);
}

#[test]
fn armor_stand_equip_validation_and_signal_poses() {
    assert!(can_equip_in_slot(StandSlot::Head, "carved_gourd"));
    assert!(can_equip_in_slot(StandSlot::Head, "iron_helmet"));
    assert!(can_equip_in_slot(StandSlot::Chest, "wing_glider"));
    assert!(can_equip_in_slot(StandSlot::Legs, "copper_leggings"));
    assert!(can_equip_in_slot(StandSlot::Feet, "leather_boots"));
    assert!(!can_equip_in_slot(StandSlot::Head, "leather_boots"));
    assert!(!can_equip_in_slot(StandSlot::Chest, "iron_helmet"));
    assert!(!can_equip_in_slot(StandSlot::MainHand, ""));

    let mut stand = ArmorStand::new();
    assert!(!stand.show_arms);
    assert!(stand.has_base_plate);
    stand.show_arms = true;

    stand
        .equip(StandSlot::Head, Some("iron_helmet".into()))
        .unwrap();
    stand
        .equip(StandSlot::Chest, Some("wing_glider".into()))
        .unwrap();
    stand
        .equip(StandSlot::Legs, Some("iron_leggings".into()))
        .unwrap();
    stand
        .equip(StandSlot::Feet, Some("iron_boots".into()))
        .unwrap();
    stand
        .equip(StandSlot::MainHand, Some("torch".into()))
        .unwrap();
    stand
        .equip(StandSlot::OffHand, Some("lantern".into()))
        .unwrap();
    assert_eq!(
        stand.equip(StandSlot::Head, Some("iron_boots".into())),
        Err(DisplayError::InvalidStandEquip {
            slot: StandSlot::Head,
            item_key: "iron_boots".into(),
        })
    );
    assert_eq!(
        stand.equipped_items(),
        vec![
            "iron_helmet",
            "wing_glider",
            "iron_leggings",
            "iron_boots",
            "torch",
            "lantern",
        ]
    );

    assert_eq!(stand.pose(), StandPose::Default);
    assert_eq!(stand.cycle_pose(), StandPose::Standing);
    assert_eq!(stand.apply_signal_pose(0), StandPose::Default);
    assert_eq!(stand.apply_signal_pose(3), StandPose::Alert);
    assert_eq!(stand.apply_signal_pose(7), StandPose::Bow);
    assert_eq!(stand.apply_signal_pose(15), StandPose::Bow);
}

#[test]
fn flower_pot_valid_and_invalid_plants() {
    assert!(is_pottable("oak_sapling"));
    assert!(is_pottable("desert_cactus"));
    assert!(is_pottable("bamboo_shoot"));
    assert!(!is_pottable("cobblestone"));

    let mut pot = FlowerPot::new();
    assert_eq!(pot.current(), None);
    assert_eq!(
        pot.plant("cobblestone"),
        Err(DisplayError::NotPottable("cobblestone".into()))
    );
    pot.plant("red_tulip").unwrap();
    assert_eq!(pot.current(), Some("red_tulip"));
    assert_eq!(pot.plant("oak_sapling"), Err(DisplayError::PotOccupied));
    assert_eq!(pot.take(), Some("red_tulip".into()));
    assert_eq!(pot.current(), None);
}

#[test]
fn decorated_pot_shards_storage_comparator_and_shatter() {
    assert_eq!(
        DecoratedPot::with_capacity([None, None, None, None], 0),
        Err(DisplayError::InvalidPotCapacity(0))
    );

    let mut pot = DecoratedPot::new([
        Some("shard_wave".into()),
        None,
        Some("shard_sun".into()),
        None,
    ]);
    pot.set_shard(PotFace::Right, Some("shard_leaf".into()));
    assert_eq!(pot.shard(PotFace::Front), Some("shard_wave"));
    assert_eq!(pot.shard(PotFace::Right), Some("shard_leaf"));
    assert_eq!(pot.shard(PotFace::Back), Some("shard_sun"));
    assert_eq!(pot.shard(PotFace::Left), None);
    assert_eq!(pot.comparator_signal(), 0);

    assert_eq!(pot.insert("clay_ball", 1), Ok(1));
    assert_eq!(pot.comparator_signal(), 1);
    assert_eq!(pot.insert("clay_ball", 31), Ok(31));
    assert_eq!(pot.stored(), Some(("clay_ball", 32)));
    assert_eq!(pot.comparator_signal(), 8);
    assert_eq!(
        pot.insert("sand", 1),
        Err(DisplayError::PotItemMismatch {
            existing: "clay_ball".into(),
            attempted: "sand".into(),
        })
    );
    assert_eq!(pot.insert("clay_ball", 50), Ok(32));
    assert_eq!(pot.stored(), Some(("clay_ball", DEFAULT_POT_CAPACITY)));
    assert_eq!(pot.comparator_signal(), 15);
    assert_eq!(pot.take(10), Some(("clay_ball".into(), 10)));
    assert_eq!(pot.stored(), Some(("clay_ball", 54)));

    let drop = pot.shatter_by_projectile();
    assert_eq!(
        drop.wall_pieces,
        vec!["shard_wave", "shard_leaf", "shard_sun", PLAIN_POT_BRICK_KEY,]
    );
    assert_eq!(drop.contents, Some(("clay_ball".into(), 54)));
}

#[test]
fn draft_book_limits_and_validation() {
    let mut draft = DraftBook::new();
    assert!(!draft.is_locked());
    assert_eq!(draft.page_count(), 1);
    assert_eq!(
        draft.set_page(2, "out"),
        Err(BookError::PageOutOfBounds { page: 2, total: 1 })
    );

    let max_ok = "字".repeat(MAX_PAGE_CHARS);
    draft.set_page(0, max_ok).unwrap();
    let too_long = "字".repeat(MAX_PAGE_CHARS + 1);
    assert_eq!(
        draft.set_page(0, too_long),
        Err(BookError::PageTooLong {
            page: 0,
            chars: MAX_PAGE_CHARS + 1,
            max: MAX_PAGE_CHARS,
        })
    );
    assert_eq!(
        draft.set_page(0, "bad\rline"),
        Err(BookError::InvalidControlChar { page: 0, ch: '\r' })
    );
    draft.set_page(0, "第一行\n第二行").unwrap();

    while draft.page_count() < MAX_BOOK_PAGES {
        draft.append_page("页").unwrap();
    }
    assert_eq!(
        draft.append_page("溢出"),
        Err(BookError::TooManyPages {
            got: MAX_BOOK_PAGES + 1,
            max: MAX_BOOK_PAGES,
        })
    );
    assert_eq!(draft.remove_page(MAX_BOOK_PAGES - 1), Ok("页".into()));
    assert_eq!(draft.page_count(), MAX_BOOK_PAGES - 1);

    let mut single = DraftBook::new();
    single.set_page(0, "暂存").unwrap();
    assert_eq!(single.remove_page(0), Ok("暂存".into()));
    assert_eq!(single.page_count(), 1);
    assert_eq!(single.page(0), Some(""));
}

#[test]
fn signed_book_locking_generation_and_codec() {
    let mut draft = DraftBook::new();
    draft.set_page(0, "第一页：起点\n附注：北侧").unwrap();
    draft.append_page("第二页：终点").unwrap();

    assert_eq!(
        draft.clone().sign("   ", "作者"),
        Err(BookError::TitleEmpty)
    );
    assert_eq!(
        draft
            .clone()
            .sign("题".repeat(MAX_BOOK_TITLE_CHARS + 1), "作者"),
        Err(BookError::TitleTooLong {
            chars: MAX_BOOK_TITLE_CHARS + 1,
            max: MAX_BOOK_TITLE_CHARS,
        })
    );
    assert_eq!(
        draft
            .clone()
            .sign("游记", "作".repeat(MAX_BOOK_AUTHOR_CHARS + 1)),
        Err(BookError::AuthorTooLong {
            chars: MAX_BOOK_AUTHOR_CHARS + 1,
            max: MAX_BOOK_AUTHOR_CHARS,
        })
    );

    let mut original = draft.sign("工坊日志", "工匠甲").unwrap();
    assert!(original.is_locked());
    assert_eq!(original.generation(), CopyGeneration::Original);
    assert_eq!(
        original.try_edit_page(0, "篡改"),
        Err(BookError::BookLocked)
    );

    let copy1 = original.duplicate().unwrap();
    assert_eq!(copy1.generation(), CopyGeneration::FirstCopy);
    let copy2 = copy1.duplicate().unwrap();
    assert_eq!(copy2.generation(), CopyGeneration::SecondCopy);
    assert_eq!(copy2.duplicate(), Err(BookError::CopyLimitReached));

    let encoded = copy2.encode();
    let decoded = SignedBook::decode(&encoded).unwrap();
    assert_eq!(decoded, copy2);
    assert_eq!(decoded.page(0), Some("第一页：起点\n附注：北侧"));

    assert!(SignedBook::decode("BAD\n").is_err());
    assert!(SignedBook::decode(&encoded.replace("gen:2", "gen:9")).is_err());
    assert!(SignedBook::decode(&format!("{encoded}extra")).is_err());
}
