//! 守护方块被挖掘时触发附近守护生物敌对的怒气记录表。

use mw_coord::Coord;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// 守护方块与对应守护生物的绑定关系。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuardLink {
    /// 被守护的方块标识。
    pub block: String,
    /// 负责守护该方块的生物标识。
    pub creature: String,
}

/// 挖掘守护方块时触发敌对的球形半径（格）。
pub const ANGER_RADIUS: u32 = 16;
/// 守护生物转入敌对状态的持续时间（游戏毫秒）。
pub const ANGER_MS: u64 = 60_000;
/// 按生物编号记录敌对到期时刻的怒气状态表。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AngerBoard {
    pub(crate) until: BTreeMap<u64, u64>,
}
impl AngerBoard {
    /// 创建空的怒气记录表。
    pub fn new() -> Self {
        Self::default()
    }
    /// 处理挖掘事件：将半径内对应守护生物标为敌对并返回受影响编号列表。
    pub fn on_dig(
        &mut self,
        links: &[GuardLink],
        block: &str,
        at: [Coord; 3],
        creatures: &[(u64, &str, [Coord; 3])],
        now_ms: u64,
    ) -> Vec<u64> {
        let Some(guard) = Self::warning(links, block) else {
            return Vec::new();
        };
        let mut targets = BTreeSet::new();
        self.until.retain(|_, expiry| *expiry > now_ms);
        for &(id, kind, pos) in creatures {
            if kind == guard && crate::within(pos, at, ANGER_RADIUS).is_some() {
                let end = self.until.entry(id).or_default();
                *end = (*end).max(now_ms.saturating_add(ANGER_MS));
                targets.insert(id);
            }
        }
        targets.into_iter().collect()
    }
    /// 判断指定生物在 `now_ms` 时刻是否仍处于敌对期。
    pub fn is_hostile(&self, id: u64, now_ms: u64) -> bool {
        self.until.get(&id).is_some_and(|&until| now_ms < until)
    }
    /// 查询某个方块对应的守护生物标识；无守护关系返回 `None`。
    pub fn warning<'a>(links: &'a [GuardLink], block: &str) -> Option<&'a str> {
        links
            .iter()
            .find(|l| l.block == block)
            .map(|l| l.creature.as_str())
    }
}
