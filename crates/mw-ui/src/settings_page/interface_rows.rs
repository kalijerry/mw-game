//! 设置页“界面”页签上的控件。

use super::layout::Cell;
use super::minimap_rows::MINI;
use crate::settings::{Field, InfoField, LightField, MapMark};

const fn info(f: InfoField) -> Cell {
    Cell::Field(Field::MapInfo(f))
}

const fn light(f: LightField) -> Cell {
    Cell::Field(Field::LightGrid(f))
}

const fn radar(m: MapMark) -> Cell {
    Cell::Field(Field::MapMark(m))
}

/// 这一页签的下标。
pub(super) const TAB: usize = 4;

/// 按页面上的先后。
pub(super) const INTERFACE: &[Cell] = &[
    Cell::Field(Field::GuiScale),
    Cell::Field(Field::UiStyle),
    Cell::Field(Field::UiBrightness),
    Cell::Field(Field::Language),
    Cell::Field(Field::LookPanel),
    Cell::Field(Field::BuildGhostPreview),
    Cell::Field(Field::SceneHints),
    Cell::Field(Field::AdvancedTips),
    Cell::Field(Field::PrivacyMode),
    Cell::Field(Field::ShowLocatorBar),
    Cell::Field(Field::KeepDeathHistory),
    info(InfoField::Coords),
    info(InfoField::Biome),
    info(InfoField::Light),
    info(InfoField::Time),
    info(InfoField::Hour12),
    info(InfoField::Angle),
    light(LightField::On),
    light(LightField::Min),
    light(LightField::Max),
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
