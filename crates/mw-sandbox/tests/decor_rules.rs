//! 建筑互动装饰规则（#6248 第 1 个纯底座切片）确定性集成测试。

use std::collections::BTreeSet;

use mw_sandbox::building_palette::DyeColor;
use mw_sandbox::decor_props::{
    compute_scaffold_distances, extend_scaffold_horizontally, remove_and_collapse,
    unsupported_scaffolds, CandleCluster, CellCoord, DecorPropError, HorizontalDir,
    MAX_SCAFFOLD_DISTANCE,
};
use mw_sandbox::decor_storage::{
    linked_hotbar_span, swap_linked_shelves, BookKind, CarvedBookcase, DecorStorageError,
    DisplayShelf, ReadingLectern, StoredStack, StoredVolume, HOTBAR_LEN,
};
use mw_world::Coord;

fn make_hotbar() -> [Option<StoredStack>; HOTBAR_LEN] {
    std::array::from_fn(|i| Some(StoredStack::new(format!("hotbar_{i}"), (i + 1) as u16)))
}

#[test]
fn display_shelf_single_swap_and_bounds() {
    let mut shelf = DisplayShelf::new();
    let old = shelf
        .swap_slot(0, Some(StoredStack::new("plank", 4)))
        .expect("slot 0 valid");
    assert!(old.is_none());
    assert_eq!(shelf.slot(0), Some(&StoredStack::new("plank", 4)));

    let returned = shelf
        .swap_slot(0, Some(StoredStack::new("stone", 8)))
        .expect("slot 0 swap back");
    assert_eq!(returned, Some(StoredStack::new("plank", 4)));
    assert_eq!(shelf.slot(0), Some(&StoredStack::new("stone", 8)));
    assert_eq!(
        shelf.swap_slot(3, None),
        Err(DecorStorageError::InvalidSlot(3, 3))
    );
}

#[test]
fn display_shelf_linked_hotbar_span_3_6_9() {
    assert_eq!(linked_hotbar_span(1, false), 0);
    assert_eq!(linked_hotbar_span(0, true), 0);
    assert_eq!(linked_hotbar_span(1, true), 3);
    assert_eq!(linked_hotbar_span(2, true), 6);
    assert_eq!(linked_hotbar_span(3, true), 9);
    assert_eq!(linked_hotbar_span(5, true), 9);

    let mut shelves = [
        DisplayShelf::new(),
        DisplayShelf::new(),
        DisplayShelf::new(),
    ];
    for (si, shelf) in shelves.iter_mut().enumerate() {
        for slot in 0..3 {
            let key = format!("shelf_{si}_{slot}");
            shelf
                .swap_slot(slot, Some(StoredStack::new(key, 1)))
                .unwrap();
        }
    }

    let mut hotbar = make_hotbar();
    let untouched = hotbar.clone();
    assert_eq!(swap_linked_shelves(&mut shelves, &mut hotbar, false), Ok(0));
    assert_eq!(hotbar, untouched);

    // 2 格联动仅互换最右侧 6 格（下标 3..9）
    assert_eq!(
        swap_linked_shelves(&mut shelves[..2], &mut hotbar, true),
        Ok(6)
    );
    assert_eq!(hotbar[0], Some(StoredStack::new("hotbar_0", 1)));
    assert_eq!(hotbar[2], Some(StoredStack::new("hotbar_2", 3)));
    assert_eq!(hotbar[3], Some(StoredStack::new("shelf_0_0", 1)));
    assert_eq!(hotbar[8], Some(StoredStack::new("shelf_1_2", 1)));
    assert_eq!(shelves[0].slot(0), Some(&StoredStack::new("hotbar_3", 4)));
    assert_eq!(shelves[1].slot(2), Some(&StoredStack::new("hotbar_8", 9)));

    // 3 格联动互换全部 9 格
    let mut three = [
        DisplayShelf::new(),
        DisplayShelf::new(),
        DisplayShelf::new(),
    ];
    let mut full_bar = make_hotbar();
    assert_eq!(swap_linked_shelves(&mut three, &mut full_bar, true), Ok(9));
    assert!(full_bar.iter().all(Option::is_none));
    assert_eq!(three[0].slot(0), Some(&StoredStack::new("hotbar_0", 1)));
    assert_eq!(three[2].slot(2), Some(&StoredStack::new("hotbar_8", 9)));

    // 非法联动数量被拒绝
    assert_eq!(
        swap_linked_shelves(&mut [], &mut full_bar, true),
        Err(DecorStorageError::LinkCountInvalid(0, 3))
    );
    let mut four = std::array::from_fn::<_, 4, _>(|_| DisplayShelf::new());
    assert_eq!(
        swap_linked_shelves(&mut four, &mut full_bar, true),
        Err(DecorStorageError::LinkCountInvalid(4, 3))
    );
}

#[test]
fn carved_bookcase_tracks_last_interacted_slot_signal() {
    let mut case = CarvedBookcase::new();
    assert_eq!(case.comparator_signal(), 0);
    assert_eq!(case.occupied_count(), 0);

    // 空槽取书不应改写最后交互槽号
    assert_eq!(case.take(2), Ok(None));
    assert_eq!(case.comparator_signal(), 0);

    case.insert(0, StoredVolume::new(BookKind::PlainBook, "A"))
        .unwrap();
    assert_eq!(case.comparator_signal(), 1);
    case.insert(5, StoredVolume::new(BookKind::SignedBook, "B"))
        .unwrap();
    assert_eq!(case.comparator_signal(), 6);
    case.insert(3, StoredVolume::new(BookKind::Scroll, "C"))
        .unwrap();
    assert_eq!(case.comparator_signal(), 4);
    assert_eq!(case.occupied_count(), 3);

    // 占用槽拒绝覆写且不改变信号
    assert_eq!(
        case.insert(0, StoredVolume::new(BookKind::DraftBook, "D")),
        Err(DecorStorageError::SlotOccupied(0))
    );
    assert_eq!(case.comparator_signal(), 4);

    assert_eq!(
        case.take(5).unwrap(),
        Some(StoredVolume::new(BookKind::SignedBook, "B"))
    );
    assert_eq!(case.comparator_signal(), 6);
    assert_eq!(case.occupied_count(), 2);
    assert_eq!(case.take(6), Err(DecorStorageError::InvalidSlot(6, 6)));
}

#[test]
fn lectern_page_turning_pulse_and_comparator_mapping() {
    let mut lectern = ReadingLectern::new();
    assert!(!lectern.has_book());
    assert_eq!(lectern.current_page(), 0);
    assert_eq!(lectern.comparator_signal(), 0);
    assert_eq!(lectern.turn_page(1), Err(DecorStorageError::LecternEmpty));

    // 单页成书恒输出满信号 15
    lectern.place_book(1).unwrap();
    assert_eq!(lectern.current_page(), 1);
    assert_eq!(lectern.comparator_signal(), 15);
    assert_eq!(
        lectern.place_book(3),
        Err(DecorStorageError::LecternOccupied)
    );
    assert_eq!(lectern.take_book(), Some(1));
    assert_eq!(lectern.comparator_signal(), 0);

    // 15 页成书精确一一映射 1..=15
    lectern.place_book(15).unwrap();
    for page in 1..=15u16 {
        if page > 1 {
            assert_eq!(lectern.turn_page(page), Ok(true));
            assert!(lectern.pulse_active());
            lectern.advance_step();
            assert!(!lectern.pulse_active());
        } else {
            assert_eq!(lectern.turn_page(page), Ok(false));
            assert!(!lectern.pulse_active());
        }
        assert_eq!(lectern.comparator_signal(), page as u8);
    }
    assert_eq!(
        lectern.turn_page(16),
        Err(DecorStorageError::InvalidPage(16, 15))
    );
}

#[test]
fn candle_16_colors_stack_and_lighting() {
    assert_eq!(DyeColor::ALL.len(), 16);
    for color in DyeColor::ALL {
        let mut cluster = CandleCluster::new(color, 1, false).unwrap();
        assert_eq!(cluster.light_level(), 0);
        assert!(cluster.block_key().starts_with("base:candle_"));
        assert!(cluster.light());
        assert!(!cluster.light());
        assert_eq!(cluster.light_level(), 3);
        for expected in [6, 9, 12] {
            cluster.add_candle(color).unwrap();
            assert_eq!(cluster.light_level(), expected);
        }
        assert_eq!(
            cluster.add_candle(color),
            Err(DecorPropError::CandleLimitExceeded)
        );
        assert!(cluster.extinguish());
        assert!(!cluster.extinguish());
        assert_eq!(cluster.light_level(), 0);
    }
    let mut white = CandleCluster::new(DyeColor::White, 1, false).unwrap();
    assert_eq!(
        white.add_candle(DyeColor::Red),
        Err(DecorPropError::CandleColorMismatch {
            existing: DyeColor::White,
            added: DyeColor::Red
        })
    );
    assert_eq!(
        CandleCluster::new(DyeColor::White, 0, false),
        Err(DecorPropError::InvalidCandleCount(0))
    );
    assert_eq!(
        CandleCluster::new(DyeColor::White, 5, false),
        Err(DecorPropError::InvalidCandleCount(5))
    );
}

#[test]
fn scaffold_extends_6_cells_and_collapses_on_base_removal() {
    let base_y: Coord = 10;
    let origin: CellCoord = (100, base_y, -20);
    let solid_supports = BTreeSet::from([(100, base_y - 1, -20)]);
    let mut scaffolds = BTreeSet::from([origin]);
    let blocked = BTreeSet::new();

    for step in 1..=Coord::from(MAX_SCAFFOLD_DISTANCE) {
        let placed = extend_scaffold_horizontally(
            origin,
            HorizontalDir::East,
            &scaffolds,
            &solid_supports,
            &blocked,
        );
        let expected = (100 + step, base_y, -20);
        assert_eq!(placed, Some(expected));
        scaffolds.insert(expected);
    }
    assert_eq!(
        extend_scaffold_horizontally(
            origin,
            HorizontalDir::East,
            &scaffolds,
            &solid_supports,
            &blocked
        ),
        None
    );

    let top = (106, base_y + 1, -20);
    scaffolds.insert(top);
    let distances = compute_scaffold_distances(&scaffolds, &solid_supports);
    assert_eq!(distances.get(&origin), Some(&0));
    assert_eq!(distances.get(&(106, base_y, -20)), Some(&6));
    assert_eq!(distances.get(&top), Some(&6));
    assert!(unsupported_scaffolds(&scaffolds, &solid_supports).is_empty());

    let blocked_east = BTreeSet::from([(101, base_y, -20)]);
    assert_eq!(
        extend_scaffold_horizontally(
            origin,
            HorizontalDir::East,
            &scaffolds,
            &solid_supports,
            &blocked_east
        ),
        None
    );

    let collapsed = remove_and_collapse(origin, &mut scaffolds, &solid_supports);
    assert_eq!(collapsed.len(), 7);
    assert!(scaffolds.is_empty());
}
