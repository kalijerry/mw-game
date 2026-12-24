//! 设置页“界面”页的控件，含小地图那一组。

use super::layout::Cell;
use crate::settings::{Field, MapMark, MiniField};

const fn row(f: MiniField) -> Cell {
    Cell::Field(Field::Minimap(f))
}

/// 按页面上的先后。
const MINI: [Cell; 9] = [
    row(MiniField::Round),
    row(MiniField::Size),
    row(MiniField::Rotate),
    row(MiniField::Grid),
    row(MiniField::EnlargeFull),
    row(MiniField::Slope),
    row(MiniField::Depth),
    row(MiniField::MapColors),
    row(MiniField::Cave),
];

/// “界面”页的控件。
pub(super) const INTERFACE: &[Cell] = &[
    Cell::Field(Field::GuiScale),
    Cell::Field(Field::UiStyle),
    Cell::Field(Field::UiBrightness),
    Cell::Field(Field::Language),
    Cell::Field(Field::LookPanel),
    Cell::Field(Field::SceneHints),
    Cell::Field(Field::AdvancedTips),
    Cell::Field(Field::MapMark(MapMark::Hostile)),
    Cell::Field(Field::MapMark(MapMark::Animal)),
    Cell::Field(Field::MapMark(MapMark::Villager)),
    Cell::Field(Field::MapMark(MapMark::Player)),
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
