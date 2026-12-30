//! 试炼刷怪笼与宝库的枚举、配置与错误类型定义。

use mw_world::Coord;

/// 试炼等级：普通试炼与不祥试炼。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrialTier {
    /// 普通试炼。
    Standard,
    /// 不祥试炼。
    Ominous,
}

impl TrialTier {
    /// 整数万分比难度系数（普通 1.0x，不祥 1.5x）。
    pub const fn difficulty_bps(self) -> u32 {
        match self {
            Self::Standard => 10_000,
            Self::Ominous => 15_000,
        }
    }

    /// 返回完成该等级试炼后喷出的钥匙种类。
    pub const fn reward_key(self) -> TrialKeyKind {
        match self {
            Self::Standard => TrialKeyKind::TrialKey,
            Self::Ominous => TrialKeyKind::OminousTrialKey,
        }
    }
}

/// 试炼钥匙类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrialKeyKind {
    /// 普通试炼钥匙。
    TrialKey,
    /// 不祥试炼钥匙。
    OminousTrialKey,
}

/// 试炼刷怪笼阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrialPhase {
    /// 等待玩家进入激活范围。
    WaitingForPlayers,
    /// 战斗进行中。
    Active {
        /// 当前波次（从 1 开始）。
        current_wave: u32,
        /// 本次试炼总波次。
        total_waves: u32,
        /// 当前波次剩余待击败数量。
        remaining_in_wave: u32,
    },
    /// 战斗结束，等待喷出钥匙奖励。
    Rewarding {
        /// 待喷出的钥匙数量。
        keys_to_eject: u32,
        /// 喷出的钥匙种类。
        key_kind: TrialKeyKind,
    },
    /// 奖励发放后的冷却阶段。
    Cooldown {
        /// 距重置回等待状态的剩余刻数。
        remaining_ticks: u64,
    },
}

/// 试炼刷怪笼配置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrialSpawnerConfig {
    /// 玩家触发试炼的激活半径（格）。
    pub activation_radius: Coord,
    /// 单人普通试炼的基础波次数。
    pub base_waves: u32,
    /// 单人普通试炼每波基础怪物数。
    pub base_mobs_per_wave: u32,
    /// 每额外增加一名参与玩家时每波增加的怪物数。
    pub extra_mobs_per_player: u32,
    /// 奖励发放后的冷却刻数。
    pub cooldown_ticks: u64,
}

impl Default for TrialSpawnerConfig {
    fn default() -> Self {
        Self {
            activation_radius: 14,
            base_waves: 2,
            base_mobs_per_wave: 2,
            extra_mobs_per_player: 1,
            cooldown_ticks: 36_000,
        }
    }
}

/// 宝库种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VaultKind {
    /// 普通宝库。
    Standard,
    /// 不祥宝库。
    Ominous,
}

impl VaultKind {
    /// 返回开启该宝库所需的钥匙种类。
    pub const fn required_key(self) -> TrialKeyKind {
        match self {
            Self::Standard => TrialKeyKind::TrialKey,
            Self::Ominous => TrialKeyKind::OminousTrialKey,
        }
    }
}

/// 宝库开启失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultOpenError {
    /// 该玩家已经开启过此宝库。
    AlreadyClaimed {
        /// 尝试重复开启的玩家 ID。
        player_id: u64,
    },
    /// 提供的钥匙与宝库等级不匹配。
    WrongKey {
        /// 宝库要求的钥匙种类。
        expected: TrialKeyKind,
        /// 实际提供的钥匙种类。
        provided: TrialKeyKind,
    },
}
