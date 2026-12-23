//! 一格的六个邻面，各种口找挨着的箱子和机器时用。

use mw_world::{coord, Coord};

/// 六个面的方向，按下、上、西、东、北、南排。
pub(crate) const SIDES: [[i32; 3]; 6] = [
    [0, -1, 0],
    [0, 1, 0],
    [-1, 0, 0],
    [1, 0, 0],
    [0, 0, -1],
    [0, 0, 1],
];

/// `here` 朝 `side` 那一面挨着的格子。
pub(crate) fn beside(here: [Coord; 3], side: [i32; 3]) -> [Coord; 3] {
    [0, 1, 2].map(|i| here[i] + coord(side[i]))
}
