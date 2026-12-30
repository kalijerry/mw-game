//! 按序投料计划与供给中断耗时计算。

use crate::millis;
/// 管道最大输料速率（单位每秒）。
pub const PIPE_RATE: u32 = 10;
/// 陶罐供料速率（单位每秒）。
pub const JAR_RATE: u32 = 5;
/// 陶罐有效供料距离上限（格）。
pub const JAR_RANGE: i32 = 4;
/// 普通陶罐容量（单位）。
pub const JAR_CAP: u32 = 64;
/// 加固陶罐容量（普通陶罐的 4 倍）。
pub const REINFORCED_JAR_CAP: u32 = 4 * JAR_CAP;

/// 单种谐质的供给源描述。
#[derive(Default, Debug, Clone)]
pub struct Source {
    /// 供料速率（单位每秒），计算时受 [`PIPE_RATE`] 上限约束。
    pub rate_per_s: u32,
    /// 断供时间窗口列表，每项为 `[开始毫秒, 结束毫秒)`。
    pub outages: Vec<(u64, u64)>,
}
impl Source {
    /// 距离在 `0..=JAR_RANGE` 范围内时构造无断供的陶罐供给源，否则返回 `None`。
    pub fn jar(distance: i32) -> Option<Self> {
        (0..=JAR_RANGE).contains(&distance).then(|| Self {
            rate_per_s: JAR_RATE,
            outages: Vec::new(),
        })
    }
    fn finish(&self, mut at: u64, amount: u32) -> u64 {
        let mut left = millis(amount, self.rate_per_s.min(PIPE_RATE));
        let mut windows = self.outages.clone();
        windows.sort_unstable();
        for (from, to) in windows {
            if from >= to || to <= at {
                continue;
            }
            let gap = from.saturating_sub(at);
            if left <= gap {
                return at.saturating_add(left);
            }
            left -= gap;
            at = to;
        }
        at.saturating_add(left)
    }
}

/// 按顺序执行的投料与制作计划。
pub struct FeedPlan {
    /// 投料步骤列表，每项为 `(谐质下标, 数量)`。
    pub steps: Vec<(usize, u32)>,
    /// 投料完成后的制作耗时（毫秒）。
    pub craft_ms: u64,
}
/// An invalid component or permanently disconnected source cannot finish.
pub fn feed_finish_ms(plan: &FeedPlan, sources: &[Source; 10]) -> u64 {
    let mut at = 0;
    for &(kind, n) in &plan.steps {
        let Some(source) = sources.get(kind) else {
            return u64::MAX;
        };
        at = source.finish(at, n);
    }
    at.saturating_add(plan.craft_ms)
}
