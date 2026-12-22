//! 电路重算：从变化的格子出发，只算受影响的线和贴着它们的用电件。
//!
//! 信号从信号源出发，沿线每走一格减一，最远 [`SIGNAL_RANGE`] 格，所以一次重算的范围有界。
//! 线与线在六个面方向，以及水平方向上下错一格时相连；信号源与用电件只认六个面。

use crate::names::{is_live_source, is_wire, LAMP, LAMP_ON, WIRE, WIRE_ON};
use mw_sandbox::doors::{
    WOODEN_DOOR_LOWER_CLOSED, WOODEN_DOOR_LOWER_OPEN, WOODEN_DOOR_UPPER_CLOSED,
    WOODEN_DOOR_UPPER_OPEN,
};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 信号沿线能走的最远格数。
pub const SIGNAL_RANGE: u8 = 15;

/// 要写入的一格：位置与目标方块全名。
pub type Write = (BlockPos, &'static str);

type NameAt<'a> = &'a dyn Fn(BlockPos) -> Option<String>;
type Key = [i32; 3];

const FACES: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];
const STEPS: [[i32; 3]; 8] = [
    [1, 1, 0],
    [-1, 1, 0],
    [0, 1, 1],
    [0, 1, -1],
    [1, -1, 0],
    [-1, -1, 0],
    [0, -1, 1],
    [0, -1, -1],
];

fn add(p: Key, d: [i32; 3]) -> Key {
    [p[0] + d[0], p[1] + d[1], p[2] + d[2]]
}

fn pos(p: Key) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

/// 一次重算里的读缓存。
struct Cells<'a> {
    read: NameAt<'a>,
    seen: BTreeMap<Key, Option<String>>,
}

impl Cells<'_> {
    fn name(&mut self, p: Key) -> &str {
        let read = self.read;
        self.seen
            .entry(p)
            .or_insert_with(|| read(pos(p)))
            .as_deref()
            .unwrap_or("")
    }

    fn links(&mut self, p: Key) -> Vec<Key> {
        let mut out = Vec::new();
        for d in FACES.iter().chain(&STEPS) {
            let n = add(p, *d);
            if is_wire(self.name(n)) {
                out.push(n);
            }
        }
        out
    }

    fn beside_source(&mut self, p: Key) -> bool {
        FACES.iter().any(|d| is_live_source(self.name(add(p, *d))))
    }
}

/// 从 `start` 沿线扩展，返回每根线离起点的步数（不超过 `limit`）。
fn spread(cells: &mut Cells<'_>, start: &BTreeSet<Key>, limit: u16) -> BTreeMap<Key, u16> {
    let mut depth: BTreeMap<Key, u16> = start.iter().map(|&p| (p, 0)).collect();
    let mut queue: VecDeque<Key> = start.iter().copied().collect();
    while let Some(p) = queue.pop_front() {
        let d = depth[&p];
        if d == limit {
            continue;
        }
        for n in cells.links(p) {
            if let std::collections::btree_map::Entry::Vacant(slot) = depth.entry(n) {
                slot.insert(d + 1);
                queue.push_back(n);
            }
        }
    }
    depth
}

/// 区域内每根线的信号强度，0 为不通电。
fn levels(cells: &mut Cells<'_>, region: &BTreeMap<Key, u16>) -> BTreeMap<Key, u8> {
    let mut level: BTreeMap<Key, u8> = BTreeMap::new();
    let mut queue = VecDeque::new();
    for &p in region.keys() {
        if cells.beside_source(p) {
            level.insert(p, SIGNAL_RANGE);
            queue.push_back(p);
        }
    }
    while let Some(p) = queue.pop_front() {
        let next = level[&p] - 1;
        if next == 0 {
            continue;
        }
        for n in cells.links(p) {
            if region.contains_key(&n) && level.get(&n).is_none_or(|&v| v < next) {
                level.insert(n, next);
                queue.push_back(n);
            }
        }
    }
    level
}

/// 用电件占的格子与通电、断电时各格应有的名字。
fn consumer(cells: &mut Cells<'_>, p: Key) -> Option<Vec<(Key, &'static str, &'static str)>> {
    let name = cells.name(p);
    let lower = match name {
        LAMP | LAMP_ON => return Some(vec![(p, LAMP_ON, LAMP)]),
        WOODEN_DOOR_LOWER_CLOSED | WOODEN_DOOR_LOWER_OPEN => p,
        WOODEN_DOOR_UPPER_CLOSED | WOODEN_DOOR_UPPER_OPEN => add(p, [0, -1, 0]),
        _ => return None,
    };
    Some(vec![
        (lower, WOODEN_DOOR_LOWER_OPEN, WOODEN_DOOR_LOWER_CLOSED),
        (
            add(lower, [0, 1, 0]),
            WOODEN_DOOR_UPPER_OPEN,
            WOODEN_DOOR_UPPER_CLOSED,
        ),
    ])
}

/// `seeds` 是电路部件刚出现、消失或换挡的格子（见 [`crate::relevant`]）。`read` 按全名读世界，
/// 未加载返回 `None`（当作没有）。返回值只含确实要换名的格子。
pub fn settle(read: NameAt<'_>, seeds: &[BlockPos]) -> Vec<Write> {
    let mut cells = Cells {
        read,
        seen: BTreeMap::new(),
    };
    let seeds: Vec<Key> = seeds.iter().map(|p| [p.x, p.y, p.z]).collect();
    let mut start = BTreeSet::new();
    for &s in &seeds {
        let around = FACES.iter().chain(&STEPS).map(|d| add(s, *d));
        for n in around.chain([s]) {
            if is_wire(cells.name(n)) {
                start.insert(n);
            }
        }
    }
    let range = u16::from(SIGNAL_RANGE);
    // 受影响的线在起点 RANGE 步内；能给它们供电的源还可能再远 RANGE 步。
    let region = spread(&mut cells, &start, range * 2);
    let level = levels(&mut cells, &region);
    let affected: Vec<Key> = region
        .iter()
        .filter(|(_, &d)| d <= range)
        .map(|(&p, _)| p)
        .collect();

    let mut writes = BTreeMap::new();
    for &p in &affected {
        let want = if level.contains_key(&p) {
            WIRE_ON
        } else {
            WIRE
        };
        if cells.name(p) != want {
            writes.insert(p, want);
        }
    }
    let mut near: BTreeSet<Key> = seeds.iter().copied().collect();
    for &p in affected.iter().chain(&seeds) {
        near.extend(FACES.iter().map(|d| add(p, *d)));
    }
    for p in near {
        let Some(parts) = consumer(&mut cells, p) else {
            continue;
        };
        let powered = parts.iter().any(|&(cell, ..)| {
            FACES.iter().any(|d| {
                let n = add(cell, *d);
                if is_live_source(cells.name(n)) {
                    return true;
                }
                // 区域内的线看这次算出的结果，区域外的线沿用现状。
                if region.contains_key(&n) {
                    level.contains_key(&n)
                } else {
                    cells.name(n) == WIRE_ON
                }
            })
        });
        for (cell, on, off) in parts {
            let want = if powered { on } else { off };
            if cells.name(cell) != want {
                writes.insert(cell, want);
            }
        }
    }
    writes.into_iter().map(|(p, n)| (pos(p), n)).collect()
}
