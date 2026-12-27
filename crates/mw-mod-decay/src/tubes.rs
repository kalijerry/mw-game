//! 转移管：两台设备之间沿管道最快要几秒。

use mw_world::BlockPos;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

const AROUND: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// `from` 到每台通得到的设备各要几秒。`tubes` 是每格管道走多少毫秒；直接挨着的也要一秒。
/// 设备本身不过路。
pub(crate) fn reach(
    from: BlockPos,
    tubes: &BTreeMap<BlockPos, u32>,
    device: impl Fn(BlockPos) -> bool,
) -> BTreeMap<BlockPos, u32> {
    let mut best: BTreeMap<BlockPos, u32> = BTreeMap::new();
    let mut out: BTreeMap<BlockPos, u32> = BTreeMap::new();
    let mut queue = BinaryHeap::from([Reverse((0, from))]);
    while let Some(Reverse((ms, at))) = queue.pop() {
        if best.get(&at).is_some_and(|&b| b < ms) {
            continue;
        }
        for offset in AROUND {
            let next = at.offset(offset);
            if next != from && device(next) {
                let secs = ms.div_ceil(1_000).max(1);
                let known = out.entry(next).or_insert(secs);
                *known = secs.min(*known);
            } else if let Some(&cost) = tubes.get(&next) {
                let total = ms + cost;
                if best.get(&next).is_none_or(|&b| total < b) {
                    best.insert(next, total);
                    queue.push(Reverse((total, next)));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quickest_way_wins_and_devices_do_not_pass_through() {
        let p = |x: i64, z: i64| BlockPos::new(x, 0, z);
        // 直路十格慢管 5 秒，绕路十四格快管不到 2 秒。
        let mut tubes: BTreeMap<_, _> = (1..=10).map(|x| (p(x, 0), 500)).collect();
        tubes.extend((0..=11).map(|x| (p(x, 1), 125)));
        let ends = [p(0, 0), p(11, 0), p(12, 0), p(0, -1)];
        let found = reach(p(0, 0), &tubes, |q| ends.contains(&q));
        assert_eq!(found[&p(11, 0)], 2);
        assert_eq!(found[&p(0, -1)], 1);
        assert!(!found.contains_key(&p(12, 0)), "只挨着另一台设备的到不了");
    }
}
