//! 设置页“界面”页签上的控件。

use super::layout::Cell;
use super::minimap_rows::MINI;
use crate::settings::{Field, MapMark};

const fn radar(m: MapMark) -> Cell {
    Cell::Field(Field::MapMark(m))
}

/// 按页面上的先后。
pub(super) const INTERFACE: &[Cell] = &[
    Cell::Field(Field::GuiScale),
    Cell::Field(Field::UiStyle),
    Cell::Field(Field::UiBrightness),
    Cell::Field(Field::Language),
    Cell::Field(Field::LookPanel),
    Cell::Field(Field::AdvancedTips),
    radar(MapMark::Hostile),
    radar(MapMark::Animal),
    radar(MapMark::Villager),
    radar(MapMark::Player),
    radar(MapMark::Item),
    radar(MapMark::Other),
    radar(MapMark::Heads),
    radar(MapMark::Names),
    MINI[0],
    MINI[1],
    MINI[2],
    MINI[3],
    MINI[4],
    MINI[5],
    MINI[6],
    MINI[7],
    MINI[8],
];
