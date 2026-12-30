//! 工作犬的驯服进度、敌情警戒与倒下恢复计时规则。

use mw_coord::Coord;

/// 工作犬驯服状态与倒下恢复计时。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hound {
    pub(crate) feeds: u8,
    pub(crate) down_until: u64,
}
impl Hound {
    /// 创建尚未驯服的工作犬。
    pub fn new() -> Self {
        Self::default()
    }
    /// 已连续喂对的次数，驯服前给界面显示进度。
    pub fn feeds(&self) -> u8 {
        self.feeds
    }
    /// 是否已完成驯服（连续喂对 `base:fat` 三次）。
    pub fn tamed(&self) -> bool {
        self.feeds == 3
    }
    /// 喂食一次物品；非 `base:fat` 会重置连击计数，返回当前是否已驯服。
    pub fn feed(&mut self, item: &str) -> bool {
        if self.tamed() {
            return true;
        }
        if item != "base:fat" {
            self.feeds = 0;
        } else {
            self.feeds += 1;
        }
        self.tamed()
    }
    /// 几何警戒查询：返回 8 格内最近的敌对坐标（忽略倒下状态）。
    pub fn alert(&self, me: [Coord; 3], hostiles: &[[Coord; 3]]) -> Option<[Coord; 3]> {
        if !self.tamed() {
            return None;
        }
        hostiles
            .iter()
            .filter_map(|&p| Some((crate::within(me, p, 8)?, p)))
            .min()
            .map(|(_, p)| p)
    }
    /// 在计入倒下状态的前提下查询 8 格内最近的敌对坐标。
    pub fn alert_at(
        &self,
        me: [Coord; 3],
        hostiles: &[[Coord; 3]],
        now_ms: u64,
    ) -> Option<[Coord; 3]> {
        if self.is_down(now_ms) {
            None
        } else {
            self.alert(me, hostiles)
        }
    }
    /// 使工作犬倒下 60 秒（只延长到期时刻，不缩短）。
    pub fn knock_down(&mut self, now_ms: u64) {
        self.down_until = self.down_until.max(now_ms.saturating_add(60000));
    }
    /// 判断工作犬在 `now_ms` 时刻是否仍处于倒下状态。
    pub fn is_down(&self, now_ms: u64) -> bool {
        now_ms < self.down_until
    }
}
