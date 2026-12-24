//! 饥饿与进食：把饮食域的饱腹条接到玩家上。
//!
//! 规则（强度预设、下降节奏、饱腹为 0 的影响）都在 `mw-diet`，状态由饮食域持有；
//! 这里负责“玩家做了什么”：右键长按手里的食物累计进食时间，吃满经 `run_life` 的 `Eat`
//! 扣一件并加饱腹，饱腹随游戏时间的下降由每帧的 `Tick` 一并推进，饱腹为 0 时停止自然回复
//! （严格强度还不能疾跑）。创造模式不消耗。任何强度下都不扣生命值。

use crate::game::VoxelGame;
use mw_diet::{DietRules, Intensity, Preset};
use mw_items::ItemId;
use mw_mod_diet::Nutrition;
pub use mw_mod_diet::{level_key, level_of};

/// 默认吃一件食物要按住右键的毫秒数。
pub const EAT_MS: u32 = 1600;
/// 进食期间的移动速度倍率。
pub const EATING_SPEED_SCALE: f32 = 0.35;

/// 给界面画饱腹条用的快照。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HungerView {
    pub bar: u8,
    pub max: u8,
    /// 隐藏饱和度（毫点，`0..=20_000`）。
    pub saturation: u32,
    /// 饱和度耗尽且正在消耗或饱食偏低时，界面图标轻微抖动提示。
    pub shaking: bool,
    /// 正在吃时的进度，0..=1。
    pub eating: f32,
    pub intensity: Intensity,
}

pub(crate) struct HungerHost {
    eating_ms: u32,
    eating_goal_ms: u32,
    eating_item: Option<ItemId>,
    last_warn_tier: u8,
}

impl HungerHost {
    pub fn new() -> Self {
        Self {
            eating_ms: 0,
            eating_goal_ms: EAT_MS,
            eating_item: None,
            last_warn_tier: 0,
        }
    }

    /// 取消进食进度。
    pub(crate) fn reset_eating(&mut self) {
        self.eating_ms = 0;
        self.eating_goal_ms = EAT_MS;
        self.eating_item = None;
    }

    /// 当前是否正在读条进食。
    pub(crate) fn is_eating(&self) -> bool {
        self.eating_ms > 0
    }

    /// 联机用：手持食物 `item` 按住右键又过了 `ms` 毫秒，按 `goal_ms` 结算。
    /// 吃满返回真并清零，换食物从头计。
    pub(crate) fn hold_for(&mut self, item: ItemId, ms: u32, goal_ms: u32) -> bool {
        if self.eating_item != Some(item) {
            self.reset_eating();
            self.eating_item = Some(item);
        }
        self.eating_goal_ms = goal_ms.max(1);
        self.eating_ms = self.eating_ms.saturating_add(ms);
        let done = self.eating_ms >= self.eating_goal_ms;
        if done {
            self.reset_eating();
        }
        done
    }

    /// 按默认 [`EAT_MS`] 累计进食时间。
    #[allow(dead_code)]
    pub(crate) fn hold(&mut self, item: ItemId, ms: u32) -> bool {
        self.hold_for(item, ms, EAT_MS)
    }
}

impl VoxelGame {
    fn preset(&self) -> Preset {
        self.life.dom.player_diet().level().preset()
    }

    /// 低饱食提示：档位变差时说一次，不能跑时按疾跑再说一次。单机和联机共用。
    pub(crate) fn warn_hunger(&mut self, playing: bool, sprint: bool, notices: &mut Vec<String>) {
        if !playing || self.life.dom.rec().is_dead() {
            self.life.hunger.last_warn_tier = 0;
            return;
        }
        let tier = match self.life.dom.player_diet().bar() {
            0 => 2,
            1..=6 => 1,
            _ => 0,
        };
        if tier > self.life.hunger.last_warn_tier {
            let key = if tier == 2 {
                "play.hunger.starving"
            } else {
                "play.hunger.low_no_sprint"
            };
            notices.push(crate::i18n::tr(key));
        }
        self.life.hunger.last_warn_tier = tier;
        if sprint && self.life.dom.limits().sprint_blocked {
            notices.push(crate::i18n::tr("play.hunger.low_no_sprint"));
        }
    }

    /// 饱腹条快照。
    pub fn hunger_view(&self) -> HungerView {
        let h = &self.life.hunger;
        HungerView {
            bar: self.life.dom.player_diet().bar(),
            max: self.preset().bar_max.unwrap_or(0),
            saturation: self.life.dom.player_diet().saturation(),
            shaking: self.life.dom.player_diet().shaking(),
            eating: (h.eating_ms as f32 / h.eating_goal_ms.max(1) as f32).min(1.0),
            intensity: self.life.dom.player_diet().level(),
        }
    }

    pub fn diet(&self) -> Intensity {
        self.life.dom.player_diet().level()
    }

    /// 改饮食强度。调高需要 `force`（命令、世界设置里明确允许时）；调低随时可以。
    /// 换强度后饱腹条重新装满。返回是否生效。
    pub fn set_diet(&mut self, to: Intensity, force: bool) -> bool {
        if !self.life.dom.change_level(to, force) {
            return false;
        }
        self.life.hunger.reset_eating();
        true
    }

    /// 四类营养和十二餐多样性，供界面读取。
    pub fn nutrition(&self) -> Nutrition {
        self.life.dom.player_diet().nutrition(&DietRules {
            nutrients: true,
            variety: true,
        })
    }

    /// 原有两列文本可读，额外记录营养、进食历史及不足衰减周期的余量。
    pub fn hunger_text(&self) -> String {
        self.life.dom.player_diet().text()
    }
    /// 损坏的饮食存档不得部分覆盖本局数据。
    pub fn restore_hunger(&mut self, text: &str) {
        if self.life.dom.restore_diet(text) {
            self.life.hunger.reset_eating();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hold_for_respects_per_food_duration_and_resets_on_item_change() {
        let mut h = HungerHost::new();
        let (a, b) = (ItemId(1), ItemId(2));
        assert!(!h.hold_for(a, 500, 800));
        assert!(h.is_eating());
        // 换食物重计。
        assert!(!h.hold_for(b, 500, 800));
        assert!(h.hold_for(b, 300, 800));
        assert!(!h.is_eating());
    }
}
