//! 生存便利装备与背包升级的开关集合、运行状态快照及不变量校验。

use mw_coord::WORLD_LIMIT;

use super::auto_feed::FeedCooldown;
use super::auto_repair::RepairTier;
use super::death_ward::{DeathWard, DeathWardState};
use super::mobility_tier::{mobility_for_era, MobilityEra};

const FLAG_AUTO_FEED: u8 = 1 << 0;
const FLAG_AUTO_REPAIR: u8 = 1 << 1;
const FLAG_PORTABLE_CRAFT: u8 = 1 << 2;
const FLAG_FLIGHT_ASSIST: u8 = 1 << 3;
const FLAG_NIGHT_VISION: u8 = 1 << 4;
const FLAG_HAZARD_IMMUNE: u8 = 1 << 5;
const KNOWN_FLAGS_MASK: u8 = FLAG_AUTO_FEED
    | FLAG_AUTO_REPAIR
    | FLAG_PORTABLE_CRAFT
    | FLAG_FLIGHT_ASSIST
    | FLAG_NIGHT_VISION
    | FLAG_HAZARD_IMMUNE;

/// 生存便利装备与背包升级的功能开关集合。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SurvivalGearSwitches {
    /// 自动喂食模块开关。
    pub auto_feed: bool,
    /// 自动修补模块开关。
    pub auto_repair: bool,
    /// 便携 3×3 合成格开关。
    pub portable_craft: bool,
    /// 滑翔/稳定飞行辅助开关。
    pub flight_assist: bool,
    /// 夜视开关。
    pub night_vision: bool,
    /// 极端环境免疫开关。
    pub hazard_immune: bool,
}

impl SurvivalGearSwitches {
    /// 将开关集合压缩为单字节位图。
    pub const fn to_flags(self) -> u8 {
        let mut flags = 0u8;
        if self.auto_feed {
            flags |= FLAG_AUTO_FEED;
        }
        if self.auto_repair {
            flags |= FLAG_AUTO_REPAIR;
        }
        if self.portable_craft {
            flags |= FLAG_PORTABLE_CRAFT;
        }
        if self.flight_assist {
            flags |= FLAG_FLIGHT_ASSIST;
        }
        if self.night_vision {
            flags |= FLAG_NIGHT_VISION;
        }
        if self.hazard_immune {
            flags |= FLAG_HAZARD_IMMUNE;
        }
        flags
    }

    /// 从单字节位图还原开关集合；若存在保留位则返回错误。
    pub const fn from_flags(flags: u8) -> Result<Self, GearCodecError> {
        let reserved = flags & !KNOWN_FLAGS_MASK;
        if reserved != 0 {
            return Err(GearCodecError::ReservedFlags(reserved));
        }
        Ok(Self {
            auto_feed: flags & FLAG_AUTO_FEED != 0,
            auto_repair: flags & FLAG_AUTO_REPAIR != 0,
            portable_craft: flags & FLAG_PORTABLE_CRAFT != 0,
            flight_assist: flags & FLAG_FLIGHT_ASSIST != 0,
            night_vision: flags & FLAG_NIGHT_VISION != 0,
            hazard_immune: flags & FLAG_HAZARD_IMMUNE != 0,
        })
    }
}

/// 可持久化、可网络同步的生存便利装备运行状态快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurvivalGearState {
    /// 各项升级模块开关。
    pub switches: SurvivalGearSwitches,
    /// 自动修补档位。
    pub repair_tier: RepairTier,
    /// 当前解锁的渐进机动时代。
    pub mobility_era: MobilityEra,
    /// 自动喂食下次就绪的游戏时间戳（毫秒）。
    pub feed_ready_at_ms: u64,
    /// 当前剩余悬停喷气时长（毫秒），不得超过对应机动时代上限。
    pub hover_remaining_ms: u32,
    /// 免死传送护符状态。
    pub death_ward: DeathWard,
}

impl Default for SurvivalGearState {
    fn default() -> Self {
        Self {
            switches: SurvivalGearSwitches::default(),
            repair_tier: RepairTier::Maintain,
            mobility_era: MobilityEra::Baseline,
            feed_ready_at_ms: 0,
            hover_remaining_ms: 0,
            death_ward: DeathWard::new(0, 0, None),
        }
    }
}

impl SurvivalGearState {
    /// 由当前记录的就绪时间戳还原 [`FeedCooldown`]。
    pub fn feed_cooldown(&self) -> FeedCooldown {
        let mut cd = FeedCooldown::new();
        if self.feed_ready_at_ms > 0 {
            cd.trigger(0, self.feed_ready_at_ms);
        }
        cd
    }

    /// 根据外部游戏时间与 [`FeedCooldown`] 同步下次就绪时间戳。
    pub fn sync_feed_cooldown(&mut self, now_ms: u64, cooldown: &FeedCooldown) {
        self.feed_ready_at_ms = now_ms.saturating_add(cooldown.remaining_ms(now_ms));
    }
}

/// 编解码与状态校验错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GearCodecError {
    /// 字节提前结束。
    Truncated,
    /// 解码结束后存在多余字节。
    TrailingBytes,
    /// 魔数不匹配。
    BadMagic,
    /// 不支持的载荷版本。
    UnsupportedVersion(u8),
    /// 开关位图中存在非零保留位。
    ReservedFlags(u8),
    /// 未知的自动修补档位编码。
    InvalidRepairTier(u8),
    /// 未知的机动时代编码。
    InvalidMobilityEra(u8),
    /// 未知的免死护符状态编码。
    InvalidWardState(u8),
    /// 非法的锚点存在标记（仅允许 `0` 或 `1`）。
    InvalidAnchorFlag(u8),
    /// 锚点坐标字节编码非法。
    InvalidCoord,
    /// 免死护符锚点水平坐标超出世界边界。
    AnchorOutOfBounds,
    /// 免死护符剩余充能大于最大充能。
    WardChargesExceedMax {
        /// 当前剩余充能。
        charges: u32,
        /// 最大充能上限。
        max_charges: u32,
    },
    /// 免死护符状态与充能数矛盾。
    WardStateMismatch,
    /// 悬停余量超出当前机动时代允许上限。
    HoverExceedsEraMax {
        /// 载荷中的悬停余量（毫秒）。
        hover_ms: u32,
        /// 该时代上限（毫秒）。
        max_ms: u32,
    },
    /// 启用了当前机动时代尚未解锁的能力开关。
    CapabilityLocked {
        /// 被拒绝的能力名称。
        capability: &'static str,
        /// 当前机动时代。
        era: MobilityEra,
    },
}

/// 校验 [`SurvivalGearState`] 的所有业务不变量。
pub fn validate_survival_gear(state: &SurvivalGearState) -> Result<(), GearCodecError> {
    let profile = mobility_for_era(state.mobility_era);
    if state.hover_remaining_ms > profile.hover_ms {
        return Err(GearCodecError::HoverExceedsEraMax {
            hover_ms: state.hover_remaining_ms,
            max_ms: profile.hover_ms,
        });
    }
    if state.switches.flight_assist && !(profile.can_glide || profile.can_stable_flight) {
        return Err(GearCodecError::CapabilityLocked {
            capability: "flight_assist",
            era: state.mobility_era,
        });
    }
    if state.switches.night_vision && !profile.night_vision {
        return Err(GearCodecError::CapabilityLocked {
            capability: "night_vision",
            era: state.mobility_era,
        });
    }
    if state.switches.hazard_immune && !profile.hazard_immune {
        return Err(GearCodecError::CapabilityLocked {
            capability: "hazard_immune",
            era: state.mobility_era,
        });
    }
    let ward = state.death_ward;
    if ward.charges > ward.max_charges {
        return Err(GearCodecError::WardChargesExceedMax {
            charges: ward.charges,
            max_charges: ward.max_charges,
        });
    }
    match ward.state {
        DeathWardState::Ready | DeathWardState::Cooldown { .. } if ward.charges == 0 => {
            return Err(GearCodecError::WardStateMismatch);
        }
        DeathWardState::Depleted if ward.charges > 0 => {
            return Err(GearCodecError::WardStateMismatch);
        }
        DeathWardState::Ready | DeathWardState::Cooldown { .. } | DeathWardState::Depleted => {}
    }
    if let Some(pos) = ward.anchor {
        let limit = WORLD_LIMIT as u64;
        if pos.x.unsigned_abs() > limit || pos.z.unsigned_abs() > limit {
            return Err(GearCodecError::AnchorOutOfBounds);
        }
    }
    Ok(())
}
