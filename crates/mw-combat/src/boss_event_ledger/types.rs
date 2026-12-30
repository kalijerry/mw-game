//! 首领/事件进度条快照与信标/潮涌光环增益汇总的公共常量和类型定义。

use mw_coord::Coord;
use serde::{Deserialize, Serialize};

use crate::beacon_conduit::{BeaconPower, ConduitStatus};

/// 进度条万分比缩放上限（`10_000` 表示 100%）。
pub const PROGRESS_BPS_SCALE: u16 = 10_000;
/// 凋蚀首领进度条标题本地化键。
pub const TITLE_KEY_WITHER_BOSS: &str = "boss.wither_decay";
/// 深暗盲守进度条标题本地化键。
pub const TITLE_KEY_DEEP_WARDEN: &str = "boss.deep_warden";
/// 村落劫掠进度条标题本地化键。
pub const TITLE_KEY_VILLAGE_RAID: &str = "event.village_raid";

/// 首领/事件进度条配色。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BossBarColor {
    /// 紫色。
    Purple,
    /// 蓝色。
    Blue,
    /// 红色。
    Red,
    /// 白色。
    White,
}

/// 首领/事件进度条分段样式。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BossBarStyle {
    /// 连续单条。
    Solid,
    /// 6 段刻度。
    Segments6,
    /// 10 段刻度。
    Segments10,
    /// 12 段刻度。
    Segments12,
    /// 20 段刻度。
    Segments20,
}

/// 纳入统一账本的首领或大型事件类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BossEventKind {
    /// 凋蚀首领。
    WitherBoss,
    /// 深暗盲守。
    DeepWarden,
    /// 村落劫掠。
    VillageRaid,
}

/// 进度条唯一复合标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BossBarId {
    /// 事件类别。
    pub kind: BossEventKind,
    /// 来源实体或事件实例编号。
    pub source_id: u64,
}

impl BossBarId {
    /// 由事件类别与来源编号构造进度条标识。
    pub const fn new(kind: BossEventKind, source_id: u64) -> Self {
        Self { kind, source_id }
    }
    /// 生成稳定的字符串键（如 `"wither:1"`）。
    pub fn stable_key(&self) -> String {
        let p = match self.kind {
            BossEventKind::WitherBoss => "wither",
            BossEventKind::DeepWarden => "deep_warden",
            BossEventKind::VillageRaid => "village_raid",
        };
        format!("{p}:{}", self.source_id)
    }
}

/// 供界面或网络同步消费的单个进度条快照视图。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BossBarView {
    /// 进度条唯一标识。
    pub id: BossBarId,
    /// 标题本地化键。
    pub title_key: String,
    /// 进度条配色。
    pub color: BossBarColor,
    /// 进度条分段样式。
    pub style: BossBarStyle,
    /// 当前进度（万分比 `0..=10_000`）。
    pub progress_bps: u16,
    /// 是否处于显示中的活跃状态。
    pub active: bool,
}

/// 信标与潮涌核心汇总后的光环增益类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AuraEffectKind {
    /// 移速提升。
    Speed,
    /// 急迫。
    Haste,
    /// 抗性。
    Resistance,
    /// 跳跃提升。
    JumpBoost,
    /// 力量。
    Strength,
    /// 生命再生。
    Regeneration,
    /// 水下呼吸。
    WaterBreathing,
    /// 夜视。
    NightVision,
}

impl From<BeaconPower> for AuraEffectKind {
    fn from(v: BeaconPower) -> Self {
        match v {
            BeaconPower::Speed => Self::Speed,
            BeaconPower::Haste => Self::Haste,
            BeaconPower::Resistance => Self::Resistance,
            BeaconPower::JumpBoost => Self::JumpBoost,
            BeaconPower::Strength => Self::Strength,
            BeaconPower::Regeneration => Self::Regeneration,
        }
    }
}

/// 合并同种光环后的单项增益摘要。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuraEffectSummary {
    /// 增益效果类别。
    pub effect: AuraEffectKind,
    /// 叠加后取最大值的增益等级。
    pub level: u8,
    /// 叠加后取最大值的刷新持续刻数。
    pub duration_ticks: u32,
    /// 提供该效果的活跃来源数量。
    pub source_count: u16,
}

/// 参与光环汇总的潮涌核心来源快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConduitAuraSource {
    /// 潮涌核心世界格坐标。
    pub pos: [Coord; 3],
    /// 潮涌核心激活评估结果。
    pub status: ConduitStatus,
}

/// 目标坐标处所有生效信标与潮涌光环的汇总结果。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuraStackSummary {
    /// 按效果类别升序排列的合并增益列表。
    pub effects: Vec<AuraEffectSummary>,
    /// 覆盖目标且发放增益的活跃信标数量。
    pub active_beacon_sources: u16,
    /// 覆盖目标的活跃潮涌核心数量。
    pub active_conduit_sources: u16,
}
