//! 设置页里小地图那一组控件。

use super::layout::Cell;
use crate::settings::{Field, MiniField};

const fn row(f: MiniField) -> Cell {
    Cell::Field(Field::Minimap(f))
}

/// 按页面上的先后。
pub(super) const MINI: [Cell; 9] = [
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
