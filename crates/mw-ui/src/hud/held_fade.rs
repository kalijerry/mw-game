//! 手持物品名自动淡出计时器（从 `hud.rs` 拆出，纯帧间隔推进，无墙钟读取）。

use mw_items::ItemId;

/// 切换手持物品后名字完全显示时长（秒）。
pub const HELD_HOLD_SECS: f32 = 2.5;
/// 手持物品名淡出时长（秒）。
pub const HELD_FADE_SECS: f32 = 0.22;

/// 手持物品名自动淡出计时器。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HeldFade {
    last: Option<(usize, Option<ItemId>)>,
    elapsed: f32,
}

impl HeldFade {
    /// 推进一帧并返回当前应使用的不透明度（`0.0..=1.0`）。
    pub fn step(
        &mut self,
        selected: usize,
        item: Option<ItemId>,
        dt: f32,
        reduced_motion: bool,
    ) -> f32 {
        let key = (selected, item);
        if self.last != Some(key) {
            self.last = Some(key);
            self.elapsed = 0.0;
        } else if dt.is_finite() && dt > 0.0 {
            self.elapsed += dt;
        }
        if item.is_none() {
            return 0.0;
        }
        if reduced_motion {
            return if self.elapsed < HELD_HOLD_SECS {
                1.0
            } else {
                0.0
            };
        }
        if self.elapsed <= HELD_HOLD_SECS {
            1.0
        } else {
            let t = (self.elapsed - HELD_HOLD_SECS) / HELD_FADE_SECS;
            (1.0 - t).clamp(0.0, 1.0)
        }
    }
}
