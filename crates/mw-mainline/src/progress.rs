//! `authority-mainline` 通关账本与客户端只读 HUD 快照。

pub use crate::acts::{
    current_act, MainlineAct, ALL_MILESTONES_MASK, MS_ALL_PEDESTALS_LIT, MS_CINDER_PORTAL_LIT,
    MS_CRYSTALS_BROKEN, MS_CRYSTAL_GEAR_CRAFTED, MS_DEEP_CRYSTAL_MINED, MS_ENTERED_CINDER_RIFT,
    MS_ENTERED_VOID_SANCTUM, MS_RETURNED_VICTORY, MS_RIFT_SENTINEL_DEFEATED, MS_SANCTUM_LOCATED,
    MS_TROPHY_GRANTED, MS_WARDEN_DEFEATED,
};
use crate::boss::WardenState;
use crate::ids::MAINLINE_SAVE_VERSION;
use crate::pedestal::{PedestalOutcome, PedestalState};
use crate::sanctum::sanctum_bearing;
use mw_coord::Coord;
use serde::{Deserialize, Serialize};

/// 主线账本与编解码错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MainlineError {
    /// 存在未知里程碑位。
    InvalidMilestone(u32),
    /// 存档格式版本不受支持。
    UnsupportedVersion(u32),
    /// 存档字节或字段不合法。
    CorruptData(String),
}

impl std::fmt::Display for MainlineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidMilestone(bit) => write!(f, "非法主线里程碑位：{bit:#x}"),
            Self::UnsupportedVersion(v) => write!(f, "不支持的主线存档版本：{v}"),
            Self::CorruptData(msg) => write!(f, "主线存档数据损坏：{msg}"),
        }
    }
}

impl std::error::Error for MainlineError {}

/// 记录界核守卫击败时的幂等指令。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WardenDefeatOutcome {
    /// 本次是否为首次记录首领击败。
    pub newly_defeated: bool,
    /// 本次是否应发放 `sanctum_trophy`（恒只首次为 `true`）。
    pub grant_trophy: bool,
    /// 本次是否应开启中央 `3×3` `base:return_portal`（首次为 `true`）。
    pub open_return_portal: bool,
}

/// 通关结算面板所需的只读汇总数据。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MainlineVictorySummary {
    /// 首次通关时的游戏耗时（毫秒）。
    pub clear_ms: u64,
    /// 累计死亡次数。
    pub death_count: u32,
    /// 累计通关计数（首次通关为 `1`）。
    pub clear_count: u32,
}

/// 同步给客户端的最小只读主线 HUD 快照。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MainlineHudSnapshot {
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

/// 权威服务端持有的四幕主线持久化账本（存档域 `authority-mainline`）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MainlineLedger {
    /// 存档格式版本（固定为 [`MAINLINE_SAVE_VERSION`]）。
    pub version: u32,
    /// 四幕里程碑位掩码。
    pub milestones_mask: u32,
    /// 主世界圣所 4 座门座点亮状态。
    pub pedestals: PedestalState,
    /// 确定性圣所锚点坐标（解析后缓存）。
    pub sanctum_anchor: Option<[Coord; 3]>,
    /// 是否已在终境圣所生成过界核守卫。
    pub warden_spawned: bool,
    /// 界核守卫是否已被击败。
    pub warden_defeated: bool,
    /// 是否已发放过 `sanctum_trophy`。
    pub trophy_granted: bool,
    /// 是否已踏入归途星门完成通关。
    pub cleared: bool,
    /// 累计通关次数（幂等结算）。
    pub clear_count: u32,
    /// 首次通关时的游戏时间（毫秒）。
    pub clear_ms: Option<u64>,
    /// 主线推进期间累计死亡次数。
    pub death_count: u32,
    /// 当前或已击败的界核守卫战斗状态。
    pub warden: Option<WardenState>,
}

impl Default for MainlineLedger {
    fn default() -> Self {
        Self::new()
    }
}

impl MainlineLedger {
    /// 创建初始空账本（版本为 [`MAINLINE_SAVE_VERSION`]）。
    pub fn new() -> Self {
        Self {
            version: MAINLINE_SAVE_VERSION,
            milestones_mask: 0,
            pedestals: PedestalState::default(),
            sanctum_anchor: None,
            warden_spawned: false,
            warden_defeated: false,
            trophy_granted: false,
            cleared: false,
            clear_count: 0,
            clear_ms: None,
            death_count: 0,
            warden: None,
        }
    }

    /// 幂等标记一个或多个合法里程碑位；若出现新置位则返回 `Ok(true)`。
    pub fn mark_milestone(&mut self, bits: u32) -> Result<bool, MainlineError> {
        if bits & !ALL_MILESTONES_MASK != 0 {
            return Err(MainlineError::InvalidMilestone(bits & !ALL_MILESTONES_MASK));
        }
        let before = self.milestones_mask;
        self.milestones_mask |= bits;
        Ok(self.milestones_mask != before)
    }

    /// 查询给定里程碑位是否已全部达成。
    pub fn has_milestone(&self, bits: u32) -> bool {
        (self.milestones_mask & bits) == bits
    }

    /// 记录一次玩家死亡（饱和自增）；通关后结算数字不再变。
    pub fn record_death(&mut self) {
        if !self.cleared {
            self.death_count = self.death_count.saturating_add(1);
        }
    }

    /// 按编号点亮圣所门座，凑齐 4 座时自动置位 [`MS_ALL_PEDESTALS_LIT`]。
    pub fn light_pedestal(&mut self, index: usize) -> PedestalOutcome {
        let out = self.pedestals.light(index);
        if matches!(out, PedestalOutcome::PortalOpened { .. }) {
            self.milestones_mask |= MS_ALL_PEDESTALS_LIT;
        }
        out
    }

    /// 按世界坐标点亮圣所门座。
    pub fn light_pedestal_at(&mut self, anchor: [Coord; 3], pos: [Coord; 3]) -> PedestalOutcome {
        let out = self.pedestals.light_at(anchor, pos);
        if matches!(out, PedestalOutcome::PortalOpened { .. }) {
            self.milestones_mask |= MS_ALL_PEDESTALS_LIT;
        }
        out
    }

    /// 幂等记录界核守卫被击败、奖杯发放与归途星门开启指令。
    pub fn record_warden_defeat(&mut self) -> WardenDefeatOutcome {
        self.record_warden_defeat_for(true)
    }

    /// 幂等记录界核守卫被击败；`allow_trophy` 为 `false` 时（如发射器箭矢击杀）不消耗一次性奖杯资格。
    pub fn record_warden_defeat_for(&mut self, allow_trophy: bool) -> WardenDefeatOutcome {
        let newly_defeated = !self.warden_defeated;
        self.warden_defeated = true;
        self.milestones_mask |= MS_WARDEN_DEFEATED;
        if let Some(warden) = self.warden.as_mut() {
            warden.hp = 0;
            warden.phase = crate::boss::WardenPhase::Defeated;
        }
        let grant_trophy = allow_trophy && !self.trophy_granted;
        if grant_trophy {
            self.trophy_granted = true;
            self.milestones_mask |= MS_TROPHY_GRANTED;
        }
        WardenDefeatOutcome {
            newly_defeated,
            grant_trophy,
            open_return_portal: newly_defeated,
        }
    }

    /// 幂等记录玩家在击败首领后踏入归途星门完成通关；仅首次返回 `true`。
    pub fn record_return_victory(&mut self, now_ms: u64) -> bool {
        if !self.warden_defeated || self.cleared {
            return false;
        }
        self.cleared = true;
        self.clear_count = 1;
        self.clear_ms = Some(now_ms);
        self.milestones_mask |= MS_RETURNED_VICTORY;
        true
    }

    /// 返回当前主线幕数。
    pub fn current_act(&self) -> MainlineAct {
        current_act(self.milestones_mask, self.cleared)
    }

    /// 已通关时返回结算面板只读摘要。
    pub fn victory_summary(&self) -> Option<MainlineVictorySummary> {
        let clear_ms = self.clear_ms?;
        self.cleared.then_some(MainlineVictorySummary {
            clear_ms,
            death_count: self.death_count,
            clear_count: self.clear_count,
        })
    }

    /// 构建同步给客户端的只读 [`MainlineHudSnapshot`]。
    pub fn hud_snapshot(&self, player_pos: Option<[Coord; 3]>) -> MainlineHudSnapshot {
        let sanctum_hint = match (self.sanctum_anchor, player_pos) {
            (Some(anchor), Some(pos)) if self.has_milestone(MS_SANCTUM_LOCATED) => {
                sanctum_bearing(pos, anchor).format_hint()
            }
            _ => String::new(),
        };
        let (boss_active, boss_hp, boss_max_hp, crystals_alive) = match self.warden {
            Some(w) => (w.is_active(), w.hp, w.max_hp, w.crystals_alive()),
            None => (false, 0, 0, 0),
        };
        MainlineHudSnapshot {
            act: self.current_act().number(),
            sanctum_hint,
            pedestals_lit: self.pedestals.lit_count(),
            boss_active,
            boss_hp,
            boss_max_hp,
            crystals_alive,
            victory: self.cleared,
        }
    }
}
