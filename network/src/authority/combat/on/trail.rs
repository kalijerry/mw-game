//! 敌怪与工作犬最近走过的位置。
//!
//! 客户端看到的生物比服务端晚：下发间隔加一个往返。玩家照着画面出手时，怪在服务端常常已经被
//! 上一击打退出了触达。近战核对触达时，回看一小段时间里的位置，够得着其中任何一个就算数。

use crate::authority::wildlife::Wildlife;
use mw_coord::Coord;
use mw_mod_combat::host::{HOUND_KIND, MOB_KINDS};
use std::collections::{BTreeMap, VecDeque};

/// 回看多久。再长就能隔着很远打到早已跑开的怪。
const LOOKBACK_MS: u64 = 1_500;

#[derive(Default)]
pub(super) struct Trail(BTreeMap<u64, VecDeque<(u64, [Coord; 3])>>);

impl Trail {
    /// 记下此刻的位置，丢掉过期的和已经不在的。
    pub(super) fn record(&mut self, now: u64, wildlife: &Wildlife) {
        let kinds = [&MOB_KINDS[..], &[HOUND_KIND]].concat();
        for (id, pose) in wildlife.active_of_any(&kinds) {
            self.push(now, id, pose.pos_mm);
        }
        self.expire(now);
    }

    fn expire(&mut self, now: u64) {
        self.0.retain(|_, seen| {
            while seen
                .front()
                .is_some_and(|&(at, _)| at.saturating_add(LOOKBACK_MS) < now)
            {
                seen.pop_front();
            }
            !seen.is_empty()
        });
    }

    pub(super) fn push(&mut self, now: u64, id: u64, pos: [Coord; 3]) {
        self.0.entry(id).or_default().push_back((now, pos));
    }

    /// 回看期内的位置，先旧后新。
    pub(super) fn recent(&self, id: u64) -> impl Iterator<Item = [Coord; 3]> + '_ {
        self.0.get(&id).into_iter().flatten().map(|&(_, pos)| pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_are_kept_for_the_lookback_only() {
        let mut trail = Trail::default();
        trail.push(1_000, 3, [1, 0, 0]);
        trail.push(2_000, 3, [2, 0, 0]);
        trail.expire(2_400);
        assert_eq!(trail.recent(3).count(), 2);
        trail.expire(2_600);
        assert_eq!(trail.recent(3).collect::<Vec<_>>(), [[2, 0, 0]]);
        trail.expire(4_000);
        assert_eq!(trail.recent(3).count(), 0);
    }
}
