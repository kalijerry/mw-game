//! 试炼刷怪笼与宝库按玩家账本的确定性纯底座规则。
//!
//! 通用刷怪笼与半径判定见 [`crate::spawner`]。

mod types;
pub use types::*;

use std::collections::BTreeSet;

use mw_world::BlockPos;

/// 试炼刷怪笼状态机。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrialSpawnerState {
    /// 试炼刷怪笼世界坐标。
    pub pos: BlockPos,
    /// 当前试炼等级。
    pub tier: TrialTier,
    /// 试炼波次、规模与冷却配置。
    pub config: TrialSpawnerConfig,
    /// 当前所处阶段。
    pub phase: TrialPhase,
    /// 本轮已参与玩家 ID 集合。
    pub participants: BTreeSet<u64>,
}

impl TrialSpawnerState {
    /// 创建处于等待玩家状态且默认普通等级的试炼刷怪笼。
    pub fn new(pos: BlockPos, config: TrialSpawnerConfig) -> Self {
        Self {
            pos,
            tier: TrialTier::Standard,
            config,
            phase: TrialPhase::WaitingForPlayers,
            participants: BTreeSet::new(),
        }
    }

    /// 计算给定参与人数与等级下的总波次数。
    pub fn scaled_waves(&self, player_count: u32, tier: TrialTier) -> u32 {
        let extra = u32::from(tier == TrialTier::Ominous) + u32::from(player_count >= 3);
        self.config.base_waves.max(1).saturating_add(extra)
    }

    /// 计算给定参与人数与等级下每波生成的怪物数量。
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

    /// 计算给定参与人数与等级下的整场试炼怪物总数。
    pub fn scaled_total_mobs(&self, player_count: u32, tier: TrialTier) -> u32 {
        self.scaled_waves(player_count, tier)
            .saturating_mul(self.scaled_mobs_per_wave(player_count, tier))
    }

    /// 当处于等待阶段且至少有一名玩家时激活试炼，返回是否成功激活。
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

    /// 记录本轮击败怪物数，并在波次或整场完成时推进阶段，返回更新后的阶段。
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

    /// 若处于发奖阶段，取出应喷出的钥匙种类与数量并进入冷却。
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

    /// 推进冷却倒计时；归零时清空参与者并回到等待阶段。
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

/// 宝库按玩家已领账本（每人每宝库限开一次）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultLedger {
    /// 宝库世界坐标。
    pub pos: BlockPos,
    /// 宝库等级种类。
    pub kind: VaultKind,
    claimed_players: BTreeSet<u64>,
}

impl VaultLedger {
    /// 创建尚未被任何玩家开启的新宝库账本。
    pub fn new(pos: BlockPos, kind: VaultKind) -> Self {
        Self {
            pos,
            kind,
            claimed_players: BTreeSet::new(),
        }
    }

    /// 从已领取玩家 ID 列表恢复宝库账本。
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

    /// 判断指定玩家是否已领取过该宝库奖励。
    pub fn has_claimed(&self, player_id: u64) -> bool {
        self.claimed_players.contains(&player_id)
    }

    /// 返回已开启过该宝库的玩家数量。
    pub fn claimed_count(&self) -> usize {
        self.claimed_players.len()
    }

    /// 按升序返回所有已开启过该宝库的玩家 ID。
    pub fn claimed_ids(&self) -> Vec<u64> {
        self.claimed_players.iter().copied().collect()
    }

    /// 尝试使用指定钥匙为玩家开启宝库；钥匙不匹配或已领取时返回错误。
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
