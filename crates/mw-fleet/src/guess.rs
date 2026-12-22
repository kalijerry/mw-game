//! 本机先画出来的改动：玩家在载具上挖放后不等服务端回话，先按成了显示。
//!
//! 服务端说不行、或者迟迟没有结果，就换回服务端最后给的方块。
use crate::mirror::Playback;
use mw_space_store::{SpaceKey, Spaces};
use mw_world::{BlockId, BlockPos};

/// 等服务端结果最多多久，毫秒（服务端时间）。
const PATIENCE: f64 = 2000.0;

/// 一处还没有结果的改动。
pub(crate) struct Guess {
    key: SpaceKey,
    at: BlockPos,
    /// 服务端认的方块。
    truth: BlockId,
    shown: BlockId,
    until: f64,
}

impl Playback {
    /// 先把 `at` 画成 `block`。没有这辆载具，或那一格已经画成它时返回假，什么也不做。
    ///
    /// 那一格还在等上一次的结果也可以接着改，例如刚挖开就补上：命令按先后到服务端，
    /// 换回去时仍换成服务端最后给的方块。
    pub fn guess(
        &mut self,
        spaces: &mut Spaces,
        key: SpaceKey,
        at: BlockPos,
        block: BlockId,
    ) -> bool {
        let until = self.latest + PATIENCE;
        let mut waiting = self.guesses.iter_mut();
        if let Some(g) = waiting.find(|g| (g.key, g.at) == (key, at)) {
            let Some(space) = spaces.get_mut(key).filter(|_| g.shown != block) else {
                return false;
            };
            space.set(at, block);
            (g.shown, g.until) = (block, until);
            return true;
        }
        let Some(truth) = spaces.get_mut(key).and_then(|s| s.set(at, block)) else {
            return false;
        };
        self.guesses.push(Guess {
            key,
            at,
            truth,
            shown: block,
            until,
        });
        true
    }

    /// 服务端拒绝了：还没有结果的改动全部换回去。
    pub fn unguess(&mut self, spaces: &mut Spaces) {
        for g in std::mem::take(&mut self.guesses) {
            if let Some(space) = spaces.get_mut(g.key) {
                space.set(g.at, g.truth);
            }
        }
    }

    /// 要写进服务端给的 `key` 的方块了：先把猜的换回去。写完调用 [`Self::recheck`]。
    pub fn withdraw(&self, spaces: &mut Spaces, key: SpaceKey) {
        if let Some(space) = spaces.get_mut(key) {
            for g in self.guesses.iter().filter(|g| g.key == key) {
                space.set(g.at, g.truth);
            }
        }
    }

    /// `key` 的方块刚换成服务端给的：对上的有了结果，没对上的可能还在路上，接着按本机的画。
    pub fn recheck(&mut self, spaces: &mut Spaces, key: SpaceKey) {
        let Some(space) = spaces.get_mut(key) else {
            return;
        };
        self.guesses.retain_mut(|g| {
            if g.key != key {
                return true;
            }
            g.truth = space.get(g.at);
            if g.truth == g.shown {
                return false;
            }
            space.set(g.at, g.shown);
            true
        });
    }

    /// 等太久的换回去，载具已经没了的不用再等。
    pub(crate) fn expire(&mut self, spaces: &mut Spaces) {
        let now = self.latest;
        self.guesses.retain(|g| {
            let Some(space) = spaces.get_mut(g.key) else {
                return false;
            };
            if g.until < now {
                space.set(g.at, g.truth);
            }
            g.until >= now
        });
    }
}
