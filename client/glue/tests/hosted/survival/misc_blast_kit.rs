//! 爆炸测试共用：摆场、走拍、数坑。位置都相对出生点。
use super::misc_flat::loaded;
use mw_net_glue::Stepper;
use mw_world::AIR;
use std::ops::RangeInclusive;

pub(super) type Cell = [i32; 3];

pub(super) fn add(p: Cell, d: Cell) -> Cell {
    [p[0] + d[0], p[1] + d[1], p[2] + d[2]]
}

pub(super) fn cells(
    x: RangeInclusive<i32>,
    y: RangeInclusive<i32>,
    z: RangeInclusive<i32>,
) -> impl Iterator<Item = Cell> {
    x.flat_map(move |x| {
        let z = z.clone();
        y.clone()
            .flat_map(move |y| z.clone().map(move |z| [x, y, z]))
    })
}

/// 等 `p` 周围 14 格的场地到手。
pub(super) fn site(b: &mut Stepper, p: Cell) {
    for d in cells(-1..=1, -1..=1, -1..=1) {
        loaded(b, add(p, d.map(|v| v * 14)));
    }
}

pub(super) fn put(b: &mut Stepper, p: Cell, name: &str) {
    loaded(b, p);
    b.set(p, name).unwrap();
}

pub(super) fn is(b: &Stepper, [x, y, z]: Cell, name: &str) -> bool {
    b.game.block(b.at(x, y, z)) == Some(b.block_id(name))
}

/// 还立着的炸药（含点着的）有几格。
pub(super) fn charges(b: &Stepper, laid: &[Cell]) -> usize {
    laid.iter()
        .filter(|&&p| is(b, p, "base:tnt") || is(b, p, "base:tnt_lit"))
        .count()
}

/// `p` 周围地表以下的空格，记相对 `p` 的位置。先等改动到齐。
pub(super) fn holes(b: &mut Stepper, p: Cell) -> Vec<Cell> {
    let near = b.at(p[0], p[1], p[2]);
    b.sync(near).unwrap();
    let surface = b.at(0, 0, 0).y;
    cells(-14..=14, -14..=14, -14..=14)
        .filter(|&d| {
            let [x, y, z] = add(p, d);
            let q = b.at(x, y, z);
            q.y < surface && b.game.block(q) == Some(AIR)
        })
        .collect()
}
