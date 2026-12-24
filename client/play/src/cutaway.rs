//! 指挥视角的分层切开：高于切面的方块不进网格，露出屋里和地下。
//!
//! 只记切面高度，画面侧不再按切面改网格（网格包装已随本地开局移除）。

use crate::game::VoxelGame;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;

/// 没有切开。
const OFF: i32 = i32::MAX;

/// 一个维度当前的切面高度，网格线程和游戏共用。
#[derive(Clone)]
pub(crate) struct Cut(Arc<AtomicI32>);

impl Default for Cut {
    fn default() -> Self {
        Self(Arc::new(AtomicI32::new(OFF)))
    }
}

impl Cut {
    fn level(&self) -> Option<i32> {
        Some(self.0.load(Ordering::Relaxed)).filter(|&y| y != OFF)
    }
}

impl VoxelGame {
    /// 切面高度：这一层及以下看得见。没切开时为 `None`。
    pub fn cutaway(&self) -> Option<i32> {
        self.dim.cut.level()
    }

    /// 切开到某一层，`None` 恢复原样。
    pub fn set_cutaway(&mut self, top: Option<i32>) {
        let old = self.dim.cut.0.load(Ordering::Relaxed);
        let new = top.unwrap_or(OFF);
        if old == new {
            return;
        }
        self.dim.cut.0.store(new, Ordering::Relaxed);
        // 只有较低那个切面以上的区块画面会变。
        self.dim.streamer.redraw_from(old.min(new));
    }
}
