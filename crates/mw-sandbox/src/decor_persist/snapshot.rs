//! 带 64 位 [`CellCoord`] 锚点的统一互动装饰快照编解码。

use crate::decor_display::{ArmorStand, DecoratedPot, DisplayFrame, FlowerPot};
use crate::decor_props::CellCoord;
use crate::decor_storage::{CarvedBookcase, DisplayShelf, ReadingLectern};

use super::display::{
    read_armor_stand, read_decorated_pot, read_display_frame, read_flower_pot, write_armor_stand,
    write_decorated_pot, write_display_frame, write_flower_pot, TAG_DECORATED_POT, TAG_FLOWER_POT,
    TAG_FRAME, TAG_STAND,
};
use super::storage::{
    read_carved_bookcase, read_display_shelf, read_reading_lectern, write_carved_bookcase,
    write_display_shelf, write_reading_lectern, TAG_BOOKCASE, TAG_LECTERN, TAG_SHELF,
};
use super::wire::{Reader, Writer};
use super::DecorPersistError;

const TAG_ANCHORED: u8 = 8;

/// 统一打包的互动装饰快照（供世界存档按 64 位坐标索引）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecorSnapshot {
    /// 木质置物架。
    Shelf(DisplayShelf),
    /// 雕纹书架。
    Bookcase(CarvedBookcase),
    /// 讲台。
    Lectern(ReadingLectern),
    /// 物品展示框或发光展示框。
    Frame(DisplayFrame),
    /// 盔甲架。
    Stand(ArmorStand),
    /// 花盆。
    FlowerPot(FlowerPot),
    /// 饰纹陶罐。
    DecoratedPot(DecoratedPot),
}

/// 编码带 64 位 [`CellCoord`] 锚点的统一装饰快照。
pub fn encode_anchored_snapshot(coord: CellCoord, snapshot: &DecorSnapshot) -> Vec<u8> {
    let mut w = Writer::new_record(TAG_ANCHORED);
    w.put_i64(coord.0);
    w.put_i64(coord.1);
    w.put_i64(coord.2);
    match snapshot {
        DecorSnapshot::Shelf(v) => {
            w.put_u8(TAG_SHELF);
            write_display_shelf(&mut w, v);
        }
        DecorSnapshot::Bookcase(v) => {
            w.put_u8(TAG_BOOKCASE);
            write_carved_bookcase(&mut w, v);
        }
        DecorSnapshot::Lectern(v) => {
            w.put_u8(TAG_LECTERN);
            write_reading_lectern(&mut w, v);
        }
        DecorSnapshot::Frame(v) => {
            w.put_u8(TAG_FRAME);
            write_display_frame(&mut w, v);
        }
        DecorSnapshot::Stand(v) => {
            w.put_u8(TAG_STAND);
            write_armor_stand(&mut w, v);
        }
        DecorSnapshot::FlowerPot(v) => {
            w.put_u8(TAG_FLOWER_POT);
            write_flower_pot(&mut w, v);
        }
        DecorSnapshot::DecoratedPot(v) => {
            w.put_u8(TAG_DECORATED_POT);
            write_decorated_pot(&mut w, v);
        }
    }
    w.finish()
}

/// 解码带 64 位 [`CellCoord`] 锚点的统一装饰快照。
pub fn decode_anchored_snapshot(
    bytes: &[u8],
) -> Result<(CellCoord, DecorSnapshot), DecorPersistError> {
    let mut r = Reader::new_record(bytes, TAG_ANCHORED, "anchored_snapshot")?;
    let coord = (r.take_i64()?, r.take_i64()?, r.take_i64()?);
    let kind = r.take_u8()?;
    let snap = match kind {
        TAG_SHELF => DecorSnapshot::Shelf(read_display_shelf(&mut r)?),
        TAG_BOOKCASE => DecorSnapshot::Bookcase(read_carved_bookcase(&mut r)?),
        TAG_LECTERN => DecorSnapshot::Lectern(read_reading_lectern(&mut r)?),
        TAG_FRAME => DecorSnapshot::Frame(read_display_frame(&mut r)?),
        TAG_STAND => DecorSnapshot::Stand(read_armor_stand(&mut r)?),
        TAG_FLOWER_POT => DecorSnapshot::FlowerPot(read_flower_pot(&mut r)?),
        TAG_DECORATED_POT => DecorSnapshot::DecoratedPot(read_decorated_pot(&mut r)?),
        other => return Err(DecorPersistError::InvalidTag("snapshot_kind", other)),
    };
    r.finish()?;
    Ok((coord, snap))
}
