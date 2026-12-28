//! 画导线要的跨段：按记下的线路方块走一遍，走不通的线也画到走得到的地方。

use std::collections::{BTreeMap, BTreeSet};

use mw_gridline::{walk, Cell, Ground, Pos};

/// 断线处垂下的线头朝外伸多远，格。
const STUB: i64 = 3;

/// 一跨导线。两端是挂线点所在的格子（塔顶或间隔）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Wire {
    /// 挂着的一端。
    pub from: [i64; 3],
    /// 另一端；断线时只表示线头垂向哪边。
    pub to: [i64; 3],
    /// 这一头往下找不到下一基塔。
    pub broken: bool,
}

struct Known<'a>(&'a BTreeMap<Pos, Cell>);

impl Ground for Known<'_> {
    fn cell(&self, pos: Pos) -> Cell {
        self.0.get(&pos).copied().unwrap_or(Cell::Air)
    }
}

/// 全部间隔走出来的跨段，重复的只留一份。
pub(crate) fn spans(cells: &BTreeMap<Pos, Cell>) -> Vec<Wire> {
    let ground = Known(cells);
    let top = |mut p: Pos| {
        let kind = ground.cell(p);
        while ground.cell([p[0], p[1] + 1, p[2]]) == kind {
            p[1] += 1;
        }
        p
    };
    let mut out = BTreeSet::new();
    let mut add = |a: Pos, b: Pos, broken| {
        let (from, to) = if broken || a <= b { (a, b) } else { (b, a) };
        out.insert(Wire { from, to, broken });
    };
    for (&bay, _) in cells.iter().filter(|(_, &c)| c == Cell::Bay) {
        let Some(path) = walk(&ground, bay) else {
            continue;
        };
        add(bay, top(path.towers[0]), false);
        for pair in path.towers.windows(2) {
            add(top(pair[0]), top(pair[1]), false);
        }
        let end = top(path.towers[path.towers.len() - 1]);
        if let Some(far) = path.far {
            add(end, far, false);
        }
        if let Some([x, z]) = path.open {
            let ahead = [end[0] + x * STUB, end[1], end[2] + z * STUB];
            add(end, ahead, true);
        }
    }
    out.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(towers: &[i64]) -> BTreeMap<Pos, Cell> {
        let mut cells: BTreeMap<_, _> = towers
            .iter()
            .map(|&x| ([x, 0, 0], Cell::Terminal))
            .collect();
        cells.insert([-2, 0, 0], Cell::Bay);
        cells
    }

    #[test]
    fn a_stacked_tower_hangs_the_wire_on_top_and_a_far_bay_closes_the_line() {
        let mut cells = line(&[0, 10]);
        cells.insert([0, 1, 0], Cell::Terminal);
        cells.insert([12, 0, 0], Cell::Bay);
        let got = spans(&cells);
        assert_eq!(got.len(), 3);
        assert!(got.iter().all(|w| !w.broken));
        assert!(got
            .iter()
            .any(|w| w.from == [0, 1, 0] && w.to == [10, 0, 0]));
    }

    #[test]
    fn a_missing_tower_leaves_a_loose_end() {
        let mut cells = line(&[0]);
        cells.insert([8, 0, 0], Cell::Straight);
        let got = spans(&cells);
        let loose: Vec<_> = got.iter().filter(|w| w.broken).collect();
        assert_eq!(loose.len(), 1);
        assert_eq!((loose[0].from, loose[0].to), ([8, 0, 0], [11, 0, 0]));
    }
}
