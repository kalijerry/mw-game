//! 村落劫掠进度、参与玩家与村落英雄增益的确定性二进制编解码与恢复校验。
//!
//! 仅依赖 `mw-combat` 现有整数规则类型与 64 位 `Coord`，零新增外部依赖。
//! 编码为小端序、带魔数与版本号的规范格式：列表按 `player_id` 升序写入，
//! 解码时执行边界检查、重复项检测与状态机不变量校验。

use std::fmt;

use crate::village_raid::{VillageHeroReward, VillageRaidState};
use crate::village_raid_validate::{decode_state, encode_state, validate_snapshot, Reader};

/// 村落劫掠快照二进制魔数。
pub const VILLAGE_RAID_MAGIC: [u8; 4] = *b"MWRD";
/// 当前村落劫掠快照二进制格式版本号。
pub const VILLAGE_RAID_CODEC_VERSION: u8 = 1;
/// 单次快照允许的最大参战玩家条目数。
pub const MAX_RAID_PARTICIPANTS: usize = 64;
/// 单次快照允许的最大村落英雄记录数。
pub const MAX_HERO_RECORDS: usize = 64;

/// 参战玩家在单次村落劫掠中的累计贡献记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RaidParticipant {
    /// 玩家编号。
    pub player_id: u64,
    /// 累计击杀的劫掠敌方数量。
    pub kills: u32,
    /// 第 `1..=total_waves` 波对应第 `0..total_waves` 位。
    pub participated_waves_mask: u8,
}

/// 授予玩家的村落英雄增益持久化记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VillageHeroRecord {
    /// 玩家编号。
    pub player_id: u64,
    /// 授予的村落英雄奖励参数。
    pub reward: VillageHeroReward,
    /// 增益剩余有效游戏刻数。
    pub remaining_ticks: u64,
    /// 是否已领取职业赠礼。
    pub gift_claimed: bool,
}

/// 可独立持久化的村落劫掠完整快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VillageRaidSnapshot {
    /// 劫掠波次状态机快照。
    pub state: VillageRaidState,
    /// 参战玩家贡献列表。
    pub participants: Vec<RaidParticipant>,
    /// 已发放的村落英雄增益记录列表。
    pub hero_records: Vec<VillageHeroRecord>,
}

/// 编解码与恢复校验错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaidPersistError {
    /// 快照魔数不匹配。
    InvalidMagic,
    /// 不支持的二进制格式版本号。
    UnsupportedVersion(u8),
    /// 输入字节流被截断。
    Truncated,
    /// 存在未消费的尾随字节。
    TrailingBytes,
    /// 指定字段的枚举或布尔标签非法。
    InvalidTag(&'static str),
    /// 不祥征兆等级越界。
    InvalidOmenLevel(u8),
    /// 当前波次或总波数不合法。
    InvalidWaveBounds {
        /// 当前波次或传入波次。
        current: u8,
        /// 期望总波数。
        total: u8,
    },
    /// 劫掠阶段内部字段不满足不变量。
    InvalidPhase,
    /// 累计击杀数超出上限或低于玩家击杀总和。
    InvalidKillCount,
    /// 指定列表条目数超过上限。
    TooManyEntries {
        /// 超限字段名。
        field: &'static str,
        /// 实际条目数量。
        count: usize,
    },
    /// 出现重复的玩家编号。
    DuplicatePlayerId(u64),
    /// 参战波次位掩码包含无效高位。
    InvalidWaveMask(u8),
    /// 村落英雄奖励等级越界。
    InvalidRewardLevel(u8),
    /// 村落英雄交易折扣万分比超过上限。
    InvalidDiscountBps(u16),
    /// 村落英雄剩余刻数超过总持续刻数。
    InvalidHeroRemainingTicks,
}

impl fmt::Display for RaidPersistError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMagic => f.write_str("invalid village raid snapshot magic"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported village raid version: {v}"),
            Self::Truncated => f.write_str("truncated village raid snapshot"),
            Self::TrailingBytes => f.write_str("trailing bytes in village raid snapshot"),
            Self::InvalidTag(field) => write!(f, "invalid tag for {field}"),
            Self::InvalidOmenLevel(lv) => write!(f, "invalid omen level: {lv}"),
            Self::InvalidWaveBounds { current, total } => {
                write!(f, "invalid wave bounds: {current}/{total}")
            }
            Self::InvalidPhase => f.write_str("invalid raid phase state"),
            Self::InvalidKillCount => f.write_str("invalid raid kill count"),
            Self::TooManyEntries { field, count } => {
                write!(f, "too many {field} entries: {count}")
            }
            Self::DuplicatePlayerId(id) => write!(f, "duplicate player id: {id}"),
            Self::InvalidWaveMask(mask) => write!(f, "invalid wave participation mask: {mask:#x}"),
            Self::InvalidRewardLevel(lv) => write!(f, "invalid hero reward level: {lv}"),
            Self::InvalidDiscountBps(bps) => write!(f, "invalid hero discount bps: {bps}"),
            Self::InvalidHeroRemainingTicks => {
                f.write_str("hero remaining ticks exceed reward duration")
            }
        }
    }
}

impl std::error::Error for RaidPersistError {}

impl VillageRaidSnapshot {
    /// 创建仅含状态机、无额外玩家记录的初始快照。
    pub fn new(state: VillageRaidState) -> Self {
        Self {
            state,
            participants: Vec::new(),
            hero_records: Vec::new(),
        }
    }

    /// 登记或累加指定玩家在当前波次的参战与击杀记录。
    pub fn upsert_participant(
        &mut self,
        player_id: u64,
        kills_delta: u32,
        wave: u8,
    ) -> Result<(), RaidPersistError> {
        if wave == 0 || wave > self.state.total_waves {
            return Err(RaidPersistError::InvalidWaveBounds {
                current: wave,
                total: self.state.total_waves,
            });
        }
        let bit = 1u8 << (wave - 1);
        if let Some(entry) = self
            .participants
            .iter_mut()
            .find(|p| p.player_id == player_id)
        {
            entry.kills = entry.kills.saturating_add(kills_delta);
            entry.participated_waves_mask |= bit;
            return Ok(());
        }
        if self.participants.len() >= MAX_RAID_PARTICIPANTS {
            return Err(RaidPersistError::TooManyEntries {
                field: "participants",
                count: self.participants.len() + 1,
            });
        }
        self.participants.push(RaidParticipant {
            player_id,
            kills: kills_delta,
            participated_waves_mask: bit,
        });
        Ok(())
    }

    /// 按确定性游戏刻递减村落英雄增益剩余时间，并移除已到期记录，返回过期数量。
    pub fn tick_hero_records(&mut self, delta_ticks: u64) -> usize {
        let before = self.hero_records.len();
        self.hero_records.retain_mut(|rec| {
            rec.remaining_ticks = rec.remaining_ticks.saturating_sub(delta_ticks);
            rec.remaining_ticks > 0
        });
        before - self.hero_records.len()
    }

    /// 校验快照全部不变量，确保恢复后状态机与奖励记录一致。
    pub fn validate(&self) -> Result<(), RaidPersistError> {
        validate_snapshot(self)
    }

    /// 校验后编码为带版本号的规范小端序字节流。
    pub fn encode_binary(&self) -> Result<Vec<u8>, RaidPersistError> {
        self.validate()?;
        let mut out =
            Vec::with_capacity(96 + self.participants.len() * 13 + self.hero_records.len() * 29);
        out.extend_from_slice(&VILLAGE_RAID_MAGIC);
        out.push(VILLAGE_RAID_CODEC_VERSION);
        encode_state(&mut out, &self.state);

        let mut participants = self.participants.clone();
        participants.sort_by_key(|p| p.player_id);
        out.extend_from_slice(&(participants.len() as u16).to_le_bytes());
        for p in participants {
            out.extend_from_slice(&p.player_id.to_le_bytes());
            out.extend_from_slice(&p.kills.to_le_bytes());
            out.push(p.participated_waves_mask);
        }

        let mut heroes = self.hero_records.clone();
        heroes.sort_by_key(|h| h.player_id);
        out.extend_from_slice(&(heroes.len() as u16).to_le_bytes());
        for h in heroes {
            out.extend_from_slice(&h.player_id.to_le_bytes());
            out.push(h.reward.level);
            out.extend_from_slice(&h.reward.duration_ticks.to_le_bytes());
            out.extend_from_slice(&h.reward.discount_bps.to_le_bytes());
            out.push(u8::from(h.reward.grant_occupation_gift));
            out.extend_from_slice(&h.remaining_ticks.to_le_bytes());
            out.push(u8::from(h.gift_claimed));
        }
        Ok(out)
    }

    /// 从带版本号的二进制字节流解码并执行完整恢复校验。
    pub fn decode_binary(bytes: &[u8]) -> Result<Self, RaidPersistError> {
        let mut r = Reader(bytes);
        if r.fixed::<4>()? != VILLAGE_RAID_MAGIC {
            return Err(RaidPersistError::InvalidMagic);
        }
        let version = r.u8()?;
        if version != VILLAGE_RAID_CODEC_VERSION {
            return Err(RaidPersistError::UnsupportedVersion(version));
        }
        let state = decode_state(&mut r)?;
        let p_count = usize::from(r.u16()?);
        if p_count > MAX_RAID_PARTICIPANTS {
            return Err(RaidPersistError::TooManyEntries {
                field: "participants",
                count: p_count,
            });
        }
        let mut participants = Vec::with_capacity(p_count);
        for _ in 0..p_count {
            participants.push(RaidParticipant {
                player_id: r.u64()?,
                kills: r.u32()?,
                participated_waves_mask: r.u8()?,
            });
        }
        let h_count = usize::from(r.u16()?);
        if h_count > MAX_HERO_RECORDS {
            return Err(RaidPersistError::TooManyEntries {
                field: "hero_records",
                count: h_count,
            });
        }
        let mut hero_records = Vec::with_capacity(h_count);
        for _ in 0..h_count {
            hero_records.push(VillageHeroRecord {
                player_id: r.u64()?,
                reward: VillageHeroReward {
                    level: r.u8()?,
                    duration_ticks: r.u64()?,
                    discount_bps: r.u16()?,
                    grant_occupation_gift: r.bool("grant_occupation_gift")?,
                },
                remaining_ticks: r.u64()?,
                gift_claimed: r.bool("gift_claimed")?,
            });
        }
        if !r.0.is_empty() {
            return Err(RaidPersistError::TrailingBytes);
        }
        let snapshot = Self {
            state,
            participants,
            hero_records,
        };
        snapshot.validate()?;
        Ok(snapshot)
    }
}
