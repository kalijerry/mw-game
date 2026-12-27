//! 两格之间直线穿过的格子。

use crate::Cell;

/// `a` 到 `b` 的直线每一步穿过的格子，不含两端。
///
/// 按最长轴逐格取样，整数运算，方向反过来得到同一组格子。
pub fn line_cells(a: Cell, b: Cell) -> impl Iterator<Item = Cell> {
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    let d = [0, 1, 2].map(|k| i128::from(b[k]) - i128::from(a[k]));
    let steps = d.iter().map(|v| v.abs()).max().unwrap_or(0);
    (1..steps).map(move |i| {
        [0, 1, 2].map(|k| {
            let off = (d[k] * i * 2 + steps).div_euclid(steps * 2);
            (i128::from(a[k]) + off) as mw_coord::Coord
        })
    })
}
