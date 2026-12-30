//! 试炼刷怪笼与宝库按玩家账本的确定性纯底座规则。
//!
//! 通用刷怪笼与半径判定见 [`crate::spawner`]。

use std::collections::BTreeSet;

use mw_world::{BlockPos, Coord};

/// 试炼等级：普通试炼与不祥试炼。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrialTier {
    Standard,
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
    TrialKey,
    OminousTrialKey,
}

/// 试炼刷怪笼阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrialPhase {
    WaitingForPlayers,
    Active {
        current_wave: u32,
        total_waves: u32,
        remaining_in_wave: u32,
    },
    Rewarding {
        keys_to_eject: u32,
        key_kind: TrialKeyKind,
    },
    Cooldown {
        remaining_ticks: u64,
    },
}

/// 试炼刷怪笼配置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrialSpawnerConfig {
    pub activation_radius: Coord,
    pub base_waves: u32,
    pub base_mobs_per_wave: u32,
    pub extra_mobs_per_player: u32,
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

/// 试炼刷怪笼状态机。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrialSpawnerState {
    pub pos: BlockPos,
    pub tier: TrialTier,
    pub config: TrialSpawnerConfig,
    pub phase: TrialPhase,
    pub participants: BTreeSet<u64>,
}

impl TrialSpawnerState {
    pub fn new(pos: BlockPos, config: TrialSpawnerConfig) -> Self {
        Self {
            pos,
            tier: TrialTier::Standard,
            config,
            phase: TrialPhase::WaitingForPlayers,
            participants: BTreeSet::new(),
        }
    }

    pub fn scaled_waves(&self, player_count: u32, tier: TrialTier) -> u32 {
        let extra = u32::from(tier == TrialTier::Ominous) + u32::from(player_count >= 3);
        self.config.base_waves.max(1).saturating_add(extra)
    }

    pub fn scaled_mobs_per_wave(&self, player_count: u32, tier: TrialTier) -> u32 {
        let extra_players = player_count.saturating_sub(1);
        let base = self
            .config
            .base_mobs_per_wave
            .max(1)
            .saturating_add(extra_players.saturating_mul(self.config.extra_mobs_per_player));
        let scaled = u64::from(base) * u64::from(tier.difficulty_bps());
        scaled.div_ceil(10_000) as u32
    }

    pub fn scaled_total_mobs(&self, player_count: u32, tier: TrialTier) -> u32 {
        self.scaled_waves(player_count, tier)
            .saturating_mul(self.scaled_mobs_per_wave(player_count, tier))
    }

    pub fn activate(&mut self, player_ids: &[u64], tier: TrialTier) -> bool {
        if self.phase != TrialPhase::WaitingForPlayers || player_ids.is_empty() {
            return false;
        }
        self.participants.clear();
        for &id in player_ids {
            self.participants.insert(id);
        }
        let count = self.participants.len() as u32;
        self.tier = tier;
        let total_waves = self.scaled_waves(count, tier);
        let mobs = self.scaled_mobs_per_wave(count, tier);
        self.phase = TrialPhase::Active {
            current_wave: 1,
            total_waves,
            remaining_in_wave: mobs,
        };
        true
    }

    pub fn record_defeat(&mut self, defeated: u32) -> TrialPhase {
        if let TrialPhase::Active {
            current_wave,
            total_waves,
            remaining_in_wave,
        } = self.phase
        {
            let left = remaining_in_wave.saturating_sub(defeated);
            if left > 0 {
                self.phase = TrialPhase::Active {
                    current_wave,
                    total_waves,
                    remaining_in_wave: left,
                };
            } else if current_wave < total_waves {
                let count = self.participants.len() as u32;
                self.phase = TrialPhase::Active {
                    current_wave: current_wave + 1,
                    total_waves,
                    remaining_in_wave: self.scaled_mobs_per_wave(count, self.tier),
                };
            } else {
                let keys = (self.participants.len() as u32).max(1);
                self.phase = TrialPhase::Rewarding {
                    keys_to_eject: keys,
                    key_kind: self.tier.reward_key(),
                };
            }
        }
        self.phase
    }

    pub fn claim_reward_eject(&mut self) -> Option<(TrialKeyKind, u32)> {
        if let TrialPhase::Rewarding {
            keys_to_eject,
            key_kind,
        } = self.phase
        {
            self.phase = TrialPhase::Cooldown {
                remaining_ticks: self.config.cooldown_ticks,
            };
            Some((key_kind, keys_to_eject))
        } else {
            None
        }
    }

    pub fn tick_cooldown(&mut self, elapsed_ticks: u64) -> TrialPhase {
        if let TrialPhase::Cooldown { remaining_ticks } = self.phase {
            let left = remaining_ticks.saturating_sub(elapsed_ticks);
            if left == 0 {
                self.participants.clear();
                self.phase = TrialPhase::WaitingForPlayers;
            } else {
                self.phase = TrialPhase::Cooldown {
                    remaining_ticks: left,
                };
            }
        }
        self.phase
    }
}

/// 宝库种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VaultKind {
    Standard,
    Ominous,
}

impl VaultKind {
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
    AlreadyClaimed {
        player_id: u64,
    },
    WrongKey {
        expected: TrialKeyKind,
        provided: TrialKeyKind,
    },
}

/// 宝库按玩家已领账本（每人每宝库限开一次）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultLedger {
    pub pos: BlockPos,
    pub kind: VaultKind,
    claimed_players: BTreeSet<u64>,
}

impl VaultLedger {
    pub fn new(pos: BlockPos, kind: VaultKind) -> Self {
        Self {
            pos,
            kind,
            claimed_players: BTreeSet::new(),
        }
    }

    pub fn from_claimed_ids(
        pos: BlockPos,
        kind: VaultKind,
        claimed_ids: impl IntoIterator<Item = u64>,
    ) -> Self {
        Self {
            pos,
            kind,
            claimed_players: claimed_ids.into_iter().collect(),
        }
    }

    pub fn has_claimed(&self, player_id: u64) -> bool {
        self.claimed_players.contains(&player_id)
    }

    pub fn claimed_count(&self) -> usize {
        self.claimed_players.len()
    }

    pub fn claimed_ids(&self) -> Vec<u64> {
        self.claimed_players.iter().copied().collect()
    }

    pub fn try_open(&mut self, player_id: u64, key: TrialKeyKind) -> Result<(), VaultOpenError> {
        let expected = self.kind.required_key();
        if key != expected {
            return Err(VaultOpenError::WrongKey {
                expected,
                provided: key,
            });
        }
        if !self.claimed_players.insert(player_id) {
            return Err(VaultOpenError::AlreadyClaimed { player_id });
        }
        Ok(())
    }
}
