//! 玩家行为统计确定性整数账本：综合、方块与生物三类持久化统计。
//!
//! 全部计数使用 `u64` 饱和累加（`saturating_add`），无浮点累积误差、无墙钟、无线程。

use crate::advancements::bare_key;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 每个明细表（方块 / 生物）的最大不同键数量上限。
pub const MAX_STAT_KEYS: usize = 2048;
/// 单条统计键最大长度（字节）。
pub const MAX_STAT_KEY_LEN: usize = 96;

/// 移动距离统计类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveKind {
    /// 步行。
    Walk,
    /// 疾跑。
    Sprint,
    /// 游泳。
    Swim,
    /// 滑翔。
    Glide,
    /// 骑乘/载具。
    Ride,
}

impl MoveKind {
    /// 对应里程碑触发器的稳定字符串键。
    pub const fn key(self) -> &'static str {
        match self {
            Self::Walk => "walk",
            Self::Sprint => "sprint",
            Self::Swim => "swim",
            Self::Glide => "glide",
            Self::Ride => "ride",
        }
    }
}

/// 综合类统计整数记录。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralStats {
    /// 累计游玩游戏时长（毫秒）。
    pub play_time_ms: u64,
    /// 步行距离（毫米）。
    pub walk_mm: u64,
    /// 疾跑距离（毫米）。
    pub sprint_mm: u64,
    /// 游泳距离（毫米）。
    pub swim_mm: u64,
    /// 滑翔距离（毫米）。
    pub glide_mm: u64,
    /// 骑乘距离（毫米）。
    pub ride_mm: u64,
    /// 跳跃次数。
    pub jumps: u64,
    /// 死亡次数。
    pub deaths: u64,
    /// 普通床睡眠次数。
    pub bed_sleeps: u64,
    /// 草席床睡眠次数。
    pub straw_bed_sleeps: u64,
    /// 交易次数。
    pub trades: u64,
}

impl GeneralStats {
    /// 是否全零。
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// 读取指定移动类别的累计毫米数。
    pub fn move_mm(&self, kind: MoveKind) -> u64 {
        match kind {
            MoveKind::Walk => self.walk_mm,
            MoveKind::Sprint => self.sprint_mm,
            MoveKind::Swim => self.swim_mm,
            MoveKind::Glide => self.glide_mm,
            MoveKind::Ride => self.ride_mm,
        }
    }
}

/// 单个方块或物品键的行为计数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BlockStat {
    /// 挖掘次数。
    pub mined: u64,
    /// 放置次数。
    pub placed: u64,
    /// 合成件数。
    pub crafted: u64,
    /// 使用次数。
    pub used: u64,
}

impl BlockStat {
    /// 合计次数。
    pub fn total(&self) -> u64 {
        self.mined
            .saturating_add(self.placed)
            .saturating_add(self.crafted)
            .saturating_add(self.used)
    }
}

/// 单种生物的击杀与被击杀计数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MobStat {
    /// 击杀次数。
    pub killed: u64,
    /// 被该生物击杀次数。
    pub killed_by: u64,
}

/// 单名玩家的完整行为统计账本。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerStats {
    /// 综合统计。
    pub general: GeneralStats,
    /// 方块/物品行为统计（按归一化键名升序存储）。
    pub blocks: BTreeMap<String, BlockStat>,
    /// 生物击杀与被击杀统计。
    pub mobs: BTreeMap<String, MobStat>,
}

pub(crate) fn valid_stat_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= MAX_STAT_KEY_LEN
        && !key
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '"' || c == '\\')
}

fn sanitize_key(raw: &str) -> Option<String> {
    let k = bare_key(raw);
    valid_stat_key(k).then(|| k.to_owned())
}

impl PlayerStats {
    /// 是否完全为空。
    pub fn is_empty(&self) -> bool {
        self.general.is_empty() && self.blocks.is_empty() && self.mobs.is_empty()
    }

    /// 累加游玩游戏毫秒。
    pub fn add_play_time_ms(&mut self, ms: u64) {
        self.general.play_time_ms = self.general.play_time_ms.saturating_add(ms);
    }

    /// 累加某类移动距离（毫米）并返回新总量。
    pub fn add_move_mm(&mut self, kind: MoveKind, mm: u64) -> u64 {
        let slot = match kind {
            MoveKind::Walk => &mut self.general.walk_mm,
            MoveKind::Sprint => &mut self.general.sprint_mm,
            MoveKind::Swim => &mut self.general.swim_mm,
            MoveKind::Glide => &mut self.general.glide_mm,
            MoveKind::Ride => &mut self.general.ride_mm,
        };
        *slot = slot.saturating_add(mm);
        *slot
    }

    /// 累加跳跃次数。
    pub fn add_jump(&mut self, n: u64) {
        self.general.jumps = self.general.jumps.saturating_add(n);
    }

    /// 累加死亡次数。
    pub fn add_death(&mut self, n: u64) {
        self.general.deaths = self.general.deaths.saturating_add(n);
    }

    /// 累加普通床睡眠次数。
    pub fn add_bed_sleep(&mut self, n: u64) {
        self.general.bed_sleeps = self.general.bed_sleeps.saturating_add(n);
    }

    /// 累加草席床睡眠次数。
    pub fn add_straw_bed_sleep(&mut self, n: u64) {
        self.general.straw_bed_sleeps = self.general.straw_bed_sleeps.saturating_add(n);
    }

    /// 累加交易次数。
    pub fn add_trade(&mut self, n: u64) {
        self.general.trades = self.general.trades.saturating_add(n);
    }

    fn block_entry(&mut self, raw: &str) -> Option<&mut BlockStat> {
        let key = sanitize_key(raw)?;
        if !self.blocks.contains_key(&key) && self.blocks.len() >= MAX_STAT_KEYS {
            return None;
        }
        Some(self.blocks.entry(key).or_default())
    }

    /// 累加方块挖掘次数。
    pub fn add_block_mined(&mut self, key: &str, n: u64) {
        if n > 0 {
            if let Some(e) = self.block_entry(key) {
                e.mined = e.mined.saturating_add(n);
            }
        }
    }

    /// 累加方块放置次数。
    pub fn add_block_placed(&mut self, key: &str, n: u64) {
        if n > 0 {
            if let Some(e) = self.block_entry(key) {
                e.placed = e.placed.saturating_add(n);
            }
        }
    }

    /// 累加物品合成件数。
    pub fn add_block_crafted(&mut self, key: &str, n: u64) {
        if n > 0 {
            if let Some(e) = self.block_entry(key) {
                e.crafted = e.crafted.saturating_add(n);
            }
        }
    }

    /// 累加物品或方块使用次数。
    pub fn add_block_used(&mut self, key: &str, n: u64) {
        if n > 0 {
            if let Some(e) = self.block_entry(key) {
                e.used = e.used.saturating_add(n);
            }
        }
    }

    fn mob_entry(&mut self, raw: &str) -> Option<&mut MobStat> {
        let key = sanitize_key(raw)?;
        if !self.mobs.contains_key(&key) && self.mobs.len() >= MAX_STAT_KEYS {
            return None;
        }
        Some(self.mobs.entry(key).or_default())
    }

    /// 累加击杀生物次数。
    pub fn add_mob_killed(&mut self, key: &str, n: u64) {
        if n > 0 {
            if let Some(e) = self.mob_entry(key) {
                e.killed = e.killed.saturating_add(n);
            }
        }
    }

    /// 累加被某生物击杀次数。
    pub fn add_mob_killed_by(&mut self, key: &str, n: u64) {
        if n > 0 {
            if let Some(e) = self.mob_entry(key) {
                e.killed_by = e.killed_by.saturating_add(n);
            }
        }
    }
}
