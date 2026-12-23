//! 元胞阵：阵核上方摆几个图形，阵核贴着线缆给析谐炉供电。

use crate::scenes::{at, id, stand};
use mw_play::VoxelGame;
use mw_showcase::ctx::{put, settle};

/// 阵核所在的行。
const Z: i32 = -9;
/// 阵面上的初始图形（相对阵核的 x、z）：两个静物和一个摆动物。
const PATTERN: [(i32, i32); 11] = [
    (-4, -4),
    (-3, -4),
    (-4, -3),
    (-3, -3),
    (2, 2),
    (3, 2),
    (2, 3),
    (3, 3),
    (2, -3),
    (3, -3),
    (4, -3),
];

fn place(game: &mut VoxelGame, x: i32, y: i32, z: i32, name: &str) -> Result<(), String> {
    let block = id(game, name)?;
    put(game, at(x, y, z), block)
}

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    place(game, 0, 1, Z, "lattice_core")?;
    place(game, 1, 1, Z, "cable")?;
    place(game, 2, 1, Z, "essence_furnace")?;
    for (x, z) in PATTERN {
        place(game, x, 2, Z + z, "lattice_cell")?;
    }
    stand(game, 2, Z + 3)?;
    crate::infusion::feed(game, at(2, 1, Z), "log", 32)?;
    settle(game, 60);
    stand(game, 0, 0)
}
