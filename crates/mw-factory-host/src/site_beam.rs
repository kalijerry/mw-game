//! 光束链：把中继连成链，算末端能拿到多少、末端用掉时源头要出多少。纯整数运算。
//!
//! 损耗按设计《魔法 21》第 4 条：收到 x 时，本段损失 `(x + 余数) / 分母` 取整，新余数留在段内，
//! 只把 x 减损失传下去（设计验收样例 1000 → 950、903、858）。

use mw_runtime::sites::power_link::{BeamHop, BEAM_AXES};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

/// 全部中继。
pub(crate) type Hops = BTreeMap<BlockPos, BeamHop>;

/// 一条从链头到一个末端的路。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Path {
    /// 依次经过的中继，首个是链头。
    pub relays: Vec<BlockPos>,
    /// 经过分流镜后这一路分到几分之一。
    pub share: u64,
}

/// 中继 `at` 的 `(朝向, 格数)` 指向的格子。
pub(crate) fn target(at: BlockPos, (axis, dist): (u8, u32)) -> BlockPos {
    let d = BEAM_AXES[usize::from(axis) % 6];
    let n = i32::try_from(dist).unwrap_or(0);
    at.offset(d.map(|v| v * n))
}

/// 没有别的中继射向它的那些是链头；从链头走到底。每座中继只属于最先到达它的那一路，
/// 所以绕成圈或两路汇合都不会重复取能。整圈没有链头的不传。
pub(crate) fn paths(hops: &Hops) -> Vec<Path> {
    let fed: BTreeSet<BlockPos> = hops
        .iter()
        .flat_map(|(&p, h)| h.outputs.iter().map(move |&o| target(p, o)))
        .collect();
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for &head in hops.keys().filter(|p| !fed.contains(p)) {
        seen.insert(head);
        let mut stack = vec![Path {
            relays: vec![head],
            share: 1,
        }];
        while let Some(path) = stack.pop() {
            let at = *path.relays.last().expect("路上至少有链头");
            let next: Vec<BlockPos> = hops[&at]
                .outputs
                .iter()
                .map(|&o| target(at, o))
                .filter(|n| hops.contains_key(n) && seen.insert(*n))
                .collect();
            if next.is_empty() {
                out.push(path);
                continue;
            }
            let share = path.share * next.len() as u64;
            for n in next {
                let mut relays = path.relays.clone();
                relays.push(n);
                stack.push(Path { relays, share });
            }
        }
    }
    out
}

/// 一段：输入 `x`，带余数 `carry`，传出多少。
fn pass(x: u64, hop: &BeamHop, carry: u64) -> u64 {
    x - (x + carry) / hop.loss_den
}

/// 链头给 `x` 时末端能拿到多少（不改余数）。
pub(crate) fn forward(x: u64, path: &Path, hops: &Hops) -> u64 {
    path.relays.iter().fold(x, |x, p| {
        let h = &hops[p];
        pass(x, h, h.carry)
    })
}

/// 链头最大功率 `x` 时末端最大功率（按整数向下取）。
pub(crate) fn rating(x: u64, path: &Path, hops: &Hops) -> u64 {
    path.relays.iter().fold(x, |x, p| {
        let den = hops[p].loss_den;
        x - x / den
    })
}

/// 末端用掉 `used` 时链头要给多少（最小的那个），同时更新沿途余数。
pub(crate) fn draw(used: u64, path: &Path, hops: &mut Hops) -> u64 {
    path.relays.iter().rev().fold(used, |y, p| {
        if y == 0 {
            return 0;
        }
        let h = hops.get_mut(p).expect("路上的中继都在表里");
        let den = h.loss_den;
        // 使 x - (x + 余数) / 分母 == y 的那个 x。
        let x = y + (y + h.carry) / (den - 1);
        h.carry = (x + h.carry) % den;
        x
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hop(outputs: &[(u8, u32)]) -> BeamHop {
        BeamHop {
            loss_den: 20,
            carry: 0,
            outputs: outputs.to_vec(),
            meter: None,
        }
    }

    fn at(x: mw_world::Coord) -> BlockPos {
        BlockPos::new(x, 0, 0)
    }

    fn line() -> Hops {
        let east = hop(&[(0, 5)]);
        [(at(0), east.clone()), (at(5), east), (at(10), hop(&[]))].into()
    }

    #[test]
    fn three_relays_lose_as_the_design_says() {
        let hops = line();
        let paths = paths(&hops);
        assert_eq!(paths.len(), 1);
        for (n, expected) in [(1, 950), (2, 903), (3, 858)] {
            let part = Path {
                relays: paths[0].relays[..n].to_vec(),
                share: 1,
            };
            assert_eq!(forward(1000, &part, &hops), expected);
        }
    }

    #[test]
    fn small_draws_cost_the_source_what_one_big_draw_does() {
        let mut hops = line();
        let path = paths(&hops).remove(0);
        let once = draw(857_000, &path, &mut hops.clone());
        let many: u64 = (0..857).map(|_| draw(1000, &path, &mut hops)).sum();
        assert!(once.abs_diff(many) <= 3, "{once} {many}");
        assert!((999_000..=1_000_100).contains(&many), "{many}");
        assert!((999_000..=1_000_100).contains(&once), "{once}");
    }

    #[test]
    fn a_splitter_halves_and_a_loop_feeds_nothing() {
        let hops: Hops = [
            (at(0), hop(&[(0, 2), (4, 2)])),
            (at(2), hop(&[])),
            (BlockPos::new(0, 0, 2), hop(&[])),
        ]
        .into();
        let out = paths(&hops);
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|p| p.share == 2 && p.relays[0] == at(0)));
        let ring: Hops = [(at(0), hop(&[(0, 3)])), (at(3), hop(&[(1, 3)]))].into();
        assert!(paths(&ring).is_empty());
    }
}
