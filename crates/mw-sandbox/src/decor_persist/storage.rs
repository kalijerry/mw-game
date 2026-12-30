//! 木质置物架、雕纹书架与讲台的二进制存档编解码与恢复校验。

use crate::decor_storage::{
    BookKind, CarvedBookcase, DecorStorageError, DisplayShelf, ReadingLectern, StoredStack,
    StoredVolume, BOOKCASE_SLOTS, SHELF_SLOTS,
};

use super::wire::{Reader, Writer};
use super::DecorPersistError;

pub(super) const TAG_SHELF: u8 = 1;
pub(super) const TAG_BOOKCASE: u8 = 2;
pub(super) const TAG_LECTERN: u8 = 3;

fn book_kind_to_u8(kind: BookKind) -> u8 {
    match kind {
        BookKind::PlainBook => 0,
        BookKind::Scroll => 1,
        BookKind::SignedBook => 2,
        BookKind::DraftBook => 3,
    }
}

fn book_kind_from_u8(code: u8) -> Result<BookKind, DecorPersistError> {
    match code {
        0 => Ok(BookKind::PlainBook),
        1 => Ok(BookKind::Scroll),
        2 => Ok(BookKind::SignedBook),
        3 => Ok(BookKind::DraftBook),
        other => Err(DecorPersistError::InvalidTag("book_kind", other)),
    }
}

/// 编码木质置物架的 3 个展示槽状态。
pub fn encode_display_shelf(shelf: &DisplayShelf) -> Vec<u8> {
    let mut w = Writer::new_record(TAG_SHELF);
    write_display_shelf(&mut w, shelf);
    w.finish()
}

pub(super) fn write_display_shelf(w: &mut Writer, shelf: &DisplayShelf) {
    for slot in shelf.slots() {
        match slot {
            Some(stack) => {
                w.put_bool(true);
                w.put_str(&stack.item_key);
                w.put_u16(stack.count);
            }
            None => w.put_bool(false),
        }
    }
}

/// 解码木质置物架状态并校验非空键名与正数量。
pub fn decode_display_shelf(bytes: &[u8]) -> Result<DisplayShelf, DecorPersistError> {
    let mut r = Reader::new_record(bytes, TAG_SHELF, "display_shelf")?;
    let shelf = read_display_shelf(&mut r)?;
    r.finish()?;
    Ok(shelf)
}

pub(super) fn read_display_shelf(r: &mut Reader<'_>) -> Result<DisplayShelf, DecorPersistError> {
    let mut shelf = DisplayShelf::new();
    for idx in 0..SHELF_SLOTS {
        if r.take_bool()? {
            let item_key = r.take_non_empty_str()?;
            let count = r.take_u16()?;
            if count == 0 {
                return Err(DecorPersistError::InvalidCount {
                    field: "shelf_stack",
                    got: 0,
                    max: usize::from(u16::MAX),
                });
            }
            shelf.swap_slot(idx, Some(StoredStack::new(item_key, count)))?;
        }
    }
    Ok(shelf)
}

/// 编码雕纹书架的 6 格书籍与最后交互槽信号。
pub fn encode_carved_bookcase(bookcase: &CarvedBookcase) -> Vec<u8> {
    let mut w = Writer::new_record(TAG_BOOKCASE);
    write_carved_bookcase(&mut w, bookcase);
    w.finish()
}

pub(super) fn write_carved_bookcase(w: &mut Writer, bookcase: &CarvedBookcase) {
    for idx in 0..BOOKCASE_SLOTS {
        match bookcase.slot(idx) {
            Some(vol) => {
                w.put_bool(true);
                w.put_u8(book_kind_to_u8(vol.kind));
                w.put_str(&vol.title);
            }
            None => w.put_bool(false),
        }
    }
    w.put_u8(bookcase.comparator_signal());
}

/// 解码雕纹书架状态并还原比较器输出的最后交互槽号。
pub fn decode_carved_bookcase(bytes: &[u8]) -> Result<CarvedBookcase, DecorPersistError> {
    let mut r = Reader::new_record(bytes, TAG_BOOKCASE, "carved_bookcase")?;
    let bookcase = read_carved_bookcase(&mut r)?;
    r.finish()?;
    Ok(bookcase)
}

pub(super) fn read_carved_bookcase(
    r: &mut Reader<'_>,
) -> Result<CarvedBookcase, DecorPersistError> {
    let mut bookcase = CarvedBookcase::new();
    let mut any_occupied = false;
    for idx in 0..BOOKCASE_SLOTS {
        if r.take_bool()? {
            let kind = book_kind_from_u8(r.take_u8()?)?;
            let title = r.take_str()?;
            bookcase.insert(idx, StoredVolume::new(kind, title))?;
            any_occupied = true;
        }
    }
    let last_signal = r.take_u8()?;
    if usize::from(last_signal) > BOOKCASE_SLOTS {
        return Err(DecorPersistError::InvalidTag(
            "bookcase_last_slot",
            last_signal,
        ));
    }
    if last_signal == 0 {
        if any_occupied {
            return Err(DecorPersistError::InvalidTag("bookcase_last_slot", 0));
        }
    } else {
        let idx = usize::from(last_signal - 1);
        if let Some(vol) = bookcase.take(idx)? {
            bookcase.insert(idx, vol)?;
        } else {
            bookcase.insert(idx, StoredVolume::new(BookKind::PlainBook, ""))?;
            let _ = bookcase.take(idx)?;
        }
    }
    Ok(bookcase)
}

/// 编码讲台成书页数、当前页码与翻页信号脉冲状态。
pub fn encode_reading_lectern(lectern: &ReadingLectern) -> Vec<u8> {
    let mut w = Writer::new_record(TAG_LECTERN);
    write_reading_lectern(&mut w, lectern);
    w.finish()
}

pub(super) fn write_reading_lectern(w: &mut Writer, lectern: &ReadingLectern) {
    w.put_bool(lectern.has_book());
    w.put_u16(lectern.page_count());
    w.put_u16(lectern.current_page());
    w.put_bool(lectern.pulse_active());
}

/// 解码讲台状态并校验页码区间与脉冲一致性。
pub fn decode_reading_lectern(bytes: &[u8]) -> Result<ReadingLectern, DecorPersistError> {
    let mut r = Reader::new_record(bytes, TAG_LECTERN, "reading_lectern")?;
    let lectern = read_reading_lectern(&mut r)?;
    r.finish()?;
    Ok(lectern)
}

pub(super) fn read_reading_lectern(
    r: &mut Reader<'_>,
) -> Result<ReadingLectern, DecorPersistError> {
    let has_book = r.take_bool()?;
    let page_count = r.take_u16()?;
    let current_page = r.take_u16()?;
    let pulse_active = r.take_bool()?;
    let mut lectern = ReadingLectern::new();
    if !has_book {
        if page_count != 0 || current_page != 0 || pulse_active {
            return Err(DecorPersistError::InvalidTag("empty_lectern", 1));
        }
        return Ok(lectern);
    }
    lectern.place_book(page_count)?;
    if current_page == 0 || current_page > page_count {
        return Err(DecorPersistError::Storage(DecorStorageError::InvalidPage(
            current_page,
            page_count,
        )));
    }
    if current_page > 1 {
        let _ = lectern.turn_page(current_page)?;
    } else if pulse_active {
        if page_count < 2 {
            return Err(DecorPersistError::InvalidTag("single_page_pulse", 1));
        }
        let _ = lectern.turn_page(2)?;
        let _ = lectern.turn_page(1)?;
    }
    if !pulse_active {
        lectern.advance_step();
    }
    Ok(lectern)
}
