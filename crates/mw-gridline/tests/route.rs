use std::collections::BTreeMap;

use mw_gridline::{ringed, trace, Cell, Fault, Ground, Line, Pos};

#[derive(Default)]
struct Map(BTreeMap<Pos, Cell>);

impl Ground for Map {
    fn cell(&self, pos: Pos) -> Cell {
        self.0.get(&pos).copied().unwrap_or(Cell::Air)
    }
}

impl Map {
    fn put(&mut self, x: i64, z: i64, cell: Cell) {
        self.0.insert([x, 0, z], cell);
    }

    /// 间隔在 `(x, z)`，开关柜和变压器向 `away` 方向排。
    fn bay(&mut self, x: i64, z: i64, away: i64) {
        self.put(x, z, Cell::Bay);
        self.put(x + away, z, Cell::Switchgear);
        self.put(x + 2 * away, z, Cell::Transformer);
    }

    fn straight_line(&mut self, z: i64) {
        self.bay(0, z, -1);
        for (x, cell) in [
            (2, Cell::Terminal),
            (18, Cell::Straight),
            (30, Cell::Terminal),
        ] {
            self.put(x, z, cell);
        }
        self.bay(32, z, 1);
    }
}

fn built(map: &Map, z: i64) -> Line {
    trace(map, [0, 0, z]).unwrap()
}

#[test]
fn a_line_runs_from_bay_to_bay_and_two_circuits_make_a_ring() {
    let mut map = Map::default();
    map.straight_line(0);
    map.straight_line(4);
    let (a, b) = (built(&map, 0), built(&map, 4));
    assert_eq!(a.bays, [[0, 0, 0], [32, 0, 0]]);
    assert_eq!((a.towers.len(), a.length), (3, 32));
    assert!(ringed(&a, [&b]) && !ringed(&a, [&a]));
}

#[test]
fn turns_need_a_corner_tower_and_long_spans_need_tall_towers() {
    let mut map = Map::default();
    map.bay(0, 0, -1);
    map.put(2, 0, Cell::Terminal);
    map.put(18, 0, Cell::Straight);
    map.put(18, 10, Cell::Terminal);
    map.put(18, 12, Cell::Bay);
    map.put(18, 13, Cell::Switchgear);
    map.put(18, 14, Cell::Transformer);
    assert_eq!(trace(&map, [0, 0, 0]), Err(Fault::Broken([18, 0, 0])));
    map.put(18, 0, Cell::Corner);
    assert_eq!(trace(&map, [0, 0, 0]).unwrap().bays[1], [18, 0, 12]);
    // 终端塔挪到 30 格外：矮塔跨不过去，两端摞高就行。
    for z in [10, 12, 13, 14] {
        map.0.remove(&[18, 0, z]);
    }
    map.put(18, 30, Cell::Terminal);
    map.put(18, 32, Cell::Bay);
    map.put(18, 33, Cell::Switchgear);
    map.put(18, 34, Cell::Transformer);
    assert_eq!(trace(&map, [0, 0, 0]), Err(Fault::Broken([18, 0, 0])));
    map.0.insert([18, 1, 0], Cell::Corner);
    map.0.insert([18, 1, 30], Cell::Terminal);
    assert!(trace(&map, [0, 0, 0]).is_ok());
}

/// 同样的件，紧挨着摆没有检修通道，隔一格就通。
#[test]
fn bays_packed_side_by_side_block_each_other() {
    let mut tight = Map::default();
    tight.straight_line(0);
    tight.straight_line(1);
    assert_eq!(trace(&tight, [0, 0, 0]), Err(Fault::Blocked));
    let mut spaced = Map::default();
    spaced.straight_line(0);
    spaced.straight_line(2);
    assert!(trace(&spaced, [0, 0, 0]).is_ok());
    spaced.put(-2, 0, Cell::Other);
    assert_eq!(trace(&spaced, [0, 0, 0]), Err(Fault::NoTransformer));
}
