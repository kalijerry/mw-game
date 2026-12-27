//! 挑周围环境的配方：要拉开距离的、要恒温的，和只在不恒温时走的降级做法。

use std::collections::BTreeSet;

/// 一种机器里挑环境的配方号。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Standoff {
    /// 旁边不能挤着别的机器。
    pub crowd: BTreeSet<u32>,
    /// 只在附近没有热源时做。
    pub steady: BTreeSet<u32>,
    /// 只在附近有热源时做。
    pub drift: BTreeSet<u32>,
}

impl Standoff {
    /// 按配方的两个标记记下它。
    pub fn note(&mut self, recipe: u32, crowd: bool, steady: Option<bool>) {
        if crowd {
            self.crowd.insert(recipe);
        }
        match steady {
            Some(true) => self.steady.insert(recipe),
            Some(false) => self.drift.insert(recipe),
            None => false,
        };
    }
}
