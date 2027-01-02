//! 敌怪与工作犬最近走过的位置。
//!
//! 客户端看到的生物比服务端晚：下发间隔加一个往返。玩家照着画面出手时，怪在服务端常常已经被
//! 上一击打退出了触达。近战核对触达时，最近一小段时间里的位置够得着任何一个就算数；再早一些的，
//! 要挥击报上“当时看到它在哪”，且那个位置确实是它走过的。报的位置对不上历史就不认。

use crate::authority::wildlife::Wildlife;
use mw_coord::Coord;
use mw_mod_combat::host::{HOUND_KIND, MOB_KINDS};
use std::collections::{BTreeMap, VecDeque};

/// 不报看到的位置时回看多久。
const LOOKBACK_MS: u64 = 1_500;
/// 报了看到的位置时最多倒回多久。再长就能隔着很远打到早已跑开的怪。
const REWIND_MS: u64 = 4_000;
/// 画面位置在两次下发之间是插出来的，允许偏离走过的位置这么远。
const SEEN_TOLERANCE_MM: f64 = 1_500.0;

#[derive(Default)]
pub(super) struct Trail {
    now: u64,
    seen: BTreeMap<u64, VecDeque<(u64, [Coord; 3])>>,
}

impl Trail {
    /// 记下此刻的位置，丢掉过期的和已经不在的。
    pub(super) fn record(&mut self, now: u64, wildlife: &Wildlife) {
        let mut kinds = [""; MOB_KINDS.len() + 1];
        kinds[..MOB_KINDS.len()].copy_from_slice(&MOB_KINDS);
        kinds[MOB_KINDS.len()] = HOUND_KIND;
        for (id, pose) in wildlife.active_of_any(&kinds) {
            self.push(now, id, pose.pos_mm);
        }
        if self.seen.is_empty() {
            self.now = now;
        } else {
            self.expire(now);
        }
    }

    fn expire(&mut self, now: u64) {
        self.now = now;
        self.seen.retain(|_, seen| {
            while seen
                .front()
                .is_some_and(|&(at, _)| at.saturating_add(REWIND_MS) < now)
            {
                seen.pop_front();
            }
            !seen.is_empty()
        });
    }

    #[cfg(test)]
    pub(super) fn set_now(&mut self, now: u64) {
        self.now = now;
    }

    pub(super) fn push(&mut self, now: u64, id: u64, pos: [Coord; 3]) {
        self.seen.entry(id).or_default().push_back((now, pos));
    }

    /// 短回看期内的位置，先旧后新。
    pub(super) fn recent(&self, id: u64) -> impl Iterator<Item = [Coord; 3]> + '_ {
        let from = self.now.saturating_sub(LOOKBACK_MS);
        self.kept(id)
            .filter(move |&&(at, _)| at >= from)
            .map(|&(_, pos)| pos)
    }

    /// 这只生物在最长倒回期内到过 `pos` 附近。
    pub(super) fn was_at(&self, id: u64, pos: [Coord; 3]) -> bool {
        self.kept(id).any(|&(_, p)| {
            let square: f64 = (0..3).map(|k| (p[k] - pos[k]) as f64).map(|d| d * d).sum();
            square <= SEEN_TOLERANCE_MM * SEEN_TOLERANCE_MM
        })
    }

    fn kept(&self, id: u64) -> impl Iterator<Item = &(u64, [Coord; 3])> + '_ {
        self.seen.get(&id).into_iter().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_are_kept_for_the_lookback_only() {
        let mut trail = Trail::default();
        trail.push(1_000, 3, [1_000, 0, 0]);
        trail.push(2_000, 3, [9_000, 0, 0]);
        trail.expire(2_400);
        assert_eq!(trail.recent(3).count(), 2);
        trail.expire(2_600);
        assert_eq!(trail.recent(3).collect::<Vec<_>>(), [[9_000, 0, 0]]);
        // 过了短回看期，报得出看到的位置还认，但只认走过的地方。
        assert!(trail.was_at(3, [1_900, 0, 0]));
        assert!(!trail.was_at(3, [3_000, 0, 0]));
        trail.expire(5_200);
        assert!(!trail.was_at(3, [1_000, 0, 0]));
        assert!(trail.was_at(3, [9_000, 0, 0]));
        trail.expire(9_000);
        assert!(!trail.was_at(3, [9_000, 0, 0]));
    }
}
