//! 底座四幕主线 HUD 只读展示模型、本地化辅助与通关结算流程入口。
//!
//! 本模块不依赖任何可选玩法包，也不接触网络、世界状态或墙钟；只消费由宿主传入的
//! 只读快照数据并输出 `DrawList`，复用 [`crate::VictoryOverlay`] 与 [`crate::CreditsPage`]。

mod draw;
#[cfg(test)]
mod tests;
mod victory;

pub use draw::{draw_act_card, draw_boss_bar};
pub use victory::MainlineVictoryFlow;

use crate::victory_overlay::{VictoryStat, VictorySummary, VictoryTrack};

/// 四幕主线 HUD 的纯只读快照（与权威端 `MWM2` 帧字段一一对应）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MainlineHudView {
    /// 当前幕数（`1..=4`）。
    pub act: u8,
    /// 圣所方位与距离提示（未定位或无位置时为空串）。
    pub sanctum_hint: String,
    /// 已点亮门座数量（`0..=4`）。
    pub pedestals_lit: u8,
    /// 是否正在进行界核守卫首领战。
    pub boss_active: bool,
    /// 首领当前生命值。
    pub boss_hp: u32,
    /// 首领最大生命值。
    pub boss_max_hp: u32,
    /// 剩余存活护盾晶柱数量（`0..=4`）。
    pub crystals_alive: u8,
    /// 是否已完成归途星门通关结算。
    pub victory: bool,
}

impl MainlineHudView {
    /// 返回夹紧至 `1..=4` 的幕数序号。
    pub fn act_clamped(&self) -> u8 {
        self.act.clamp(1, 4)
    }

    /// 返回当前是否处于护盾晶柱生效态。
    pub fn boss_shielded(&self) -> bool {
        self.boss_active && self.crystals_alive > 0
    }
}

/// 返回指定幕数对应的标题语言键。
pub fn act_title_key(act: u8) -> &'static str {
    match act.clamp(1, 4) {
        1 => "ui.mainline.act1.title",
        2 => "ui.mainline.act2.title",
        3 => "ui.mainline.act3.title",
        _ => "ui.mainline.act4.title",
    }
}

/// 返回指定幕数对应的目标提示语言键。
pub fn act_hint_key(act: u8) -> &'static str {
    match act.clamp(1, 4) {
        1 => "ui.mainline.act1.hint",
        2 => "ui.mainline.act2.hint",
        3 => "ui.mainline.act3.hint",
        _ => "ui.mainline.act4.hint",
    }
}

/// 以整数毫秒确定性地格式化通关耗时（`MM:SS` 或 `H:MM:SS`）。
pub fn format_clear_time(clear_ms: u64) -> String {
    let total_sec = clear_ms / 1000;
    let hours = total_sec / 3600;
    let mins = (total_sec % 3600) / 60;
    let secs = total_sec % 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

/// 构建供 [`crate::VictoryOverlay`] 使用的底座主线通关结算数据。
pub fn build_base_victory_summary(
    clear_ms: u64,
    death_count: u32,
    clear_count: u32,
) -> VictorySummary {
    VictorySummary {
        track: VictoryTrack::BaseMainline,
        title: crate::i18n::tr("ui.mainline.victory_title"),
        summary: crate::i18n::tr("ui.mainline.victory_summary"),
        stats: vec![
            VictoryStat {
                label: crate::i18n::tr("ui.mainline.stat_clear_time"),
                value: format_clear_time(clear_ms),
            },
            VictoryStat {
                label: crate::i18n::tr("ui.mainline.stat_deaths"),
                value: death_count.to_string(),
            },
            VictoryStat {
                label: crate::i18n::tr("ui.mainline.stat_clears"),
                value: clear_count.max(1).to_string(),
            },
        ],
        credits_label: None,
        continue_label: None,
        return_label: None,
    }
}
/// 构建供 [`crate::VictoryOverlay`] 使用的工业终局（跃迁门）通关结算数据。
pub fn build_factory_victory_summary(at_ms: u64, medal_count: usize) -> VictorySummary {
    VictorySummary {
        track: VictoryTrack::FactoryWarpGate,
        title: crate::i18n::tr("ui.victory.track.factory_warp_gate"),
        summary: crate::i18n::tr("ui.site.title.warp_gate"),
        stats: vec![
            VictoryStat {
                label: crate::i18n::tr("ui.mainline.stat_clear_time"),
                value: format_clear_time(at_ms),
            },
            VictoryStat {
                label: crate::i18n::tr("ui.site.label.endgame_medals"),
                value: medal_count.to_string(),
            },
        ],
        credits_label: None,
        continue_label: None,
        return_label: None,
    }
}

/// 构建版本终局任务完成时的通关结算数据。
pub fn build_edition_victory_summary(at_ms: u64) -> VictorySummary {
    VictorySummary {
        track: VictoryTrack::Pack("light"),
        title: crate::i18n::tr("ui.victory.edition_light.title"),
        summary: crate::i18n::tr("ui.victory.edition_light.summary"),
        stats: vec![VictoryStat {
            label: crate::i18n::tr("ui.mainline.stat_clear_time"),
            value: format_clear_time(at_ms),
        }],
        credits_label: None,
        continue_label: None,
        return_label: None,
    }
}
