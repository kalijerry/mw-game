//! 钓鱼规则：抛竿后等多久咬钩、浮漂物理、水花轨迹、分层战利品表与抛竿状态编解码。
//! 单机和服务端共用这一份；只用游戏时间，随机数由调用方传入。

pub mod bobber;
pub mod loot;
#[cfg(test)]
mod tests;

pub use bobber::{
    bobber_display_offset_mm, catenary_line_mm, launch_bobber, step_bobber, trail_point_mm,
    BobberCast, BobberHit, BobberState, CAST_SPEED_MM_S, GRAVITY_MM_S2, MAX_BOBBER_RANGE_MM,
    TRAIL_LEAD_MS, TRAIL_START_RADIUS_MM,
};
pub use loot::{
    is_open_water, roll_catch, tier_weights, CatchRoll, LootTier, TierWeights, FISH_TABLE,
    JUNK_TABLE, OPEN_WATER_DEPTH, OPEN_WATER_RADIUS, TREASURE_TABLE,
};

use mw_world::{put_pos, take_pos, BlockPos};

/// 鱼竿的物品标识，写在 `data/themes/fishing.json`。
pub const ROD_ITEM: &str = "fishing_rod";
/// 默认基础渔获的物品标识（普通鱼）。
pub const CATCH_ITEM: &str = "raw_fish";
/// 抛竿状态的存档域键（单机用此名，服务端加 `authority-` 前缀）。
pub const SAVE_DOMAIN: &str = "fishing";

/// 诱钓词条的稳定标识（复用 `mw-enchant` 已有键）。
pub const ENCHANT_LURE: &str = "angler_lure";
/// 海之眷顾词条的稳定标识（复用 `mw-enchant` 已有键）。
pub const ENCHANT_LUCK: &str = "tide_luck";

const SAVE_MAGIC: &[u8; 4] = b"MWFS";
const SAVE_VERSION: u8 = 1;

/// 咬钩前至少与最多再等的毫秒数（无词条、晴天基准）。
pub const WAIT_MIN_MS: u64 = 5_000;
/// 咬钩等待随机区间长度（毫秒）。
pub const WAIT_SPREAD_MS: u64 = 10_000;
/// 缩短等待后的最小下限（毫秒），确保仍有可读的前摇。
pub const WAIT_FLOOR_MS: u64 = 1_000;
/// 随机区间的最小下限（毫秒）。
pub const WAIT_SPREAD_FLOOR_MS: u64 = 2_000;
/// 每级诱钓缩短的基础等待毫秒数。
pub const LURE_STEP_MIN_MS: u64 = 1_500;
/// 每级诱钓缩短的随机区间毫秒数。
pub const LURE_STEP_SPREAD_MS: u64 = 2_500;
/// 露天雨天等待倍率（千分比：800 = 缩短 20%）。
pub const RAIN_WAIT_PERMILLE: u64 = 800;
/// 咬钩后可提竿的时间窗口（毫秒）。
pub const BITE_MS: u64 = 2_000;
/// 空挥提竿可钩拉掉落物或近处生物的半径（毫米）。
pub const HOOK_RADIUS_MM: i64 = 2_500;

/// 计算给定天气（露天降雨）与诱钓等级（0..=3）下的咬钩等待区间 `(min_ms, spread_ms)`。
pub fn wait_window_ms(open_sky_rain: bool, lure_level: u8) -> (u64, u64) {
    let lure = u64::from(lure_level.min(3));
    let mut min_ms = WAIT_MIN_MS
        .saturating_sub(lure * LURE_STEP_MIN_MS)
        .max(WAIT_FLOOR_MS);
    let mut spread_ms = WAIT_SPREAD_MS
        .saturating_sub(lure * LURE_STEP_SPREAD_MS)
        .max(WAIT_SPREAD_FLOOR_MS);
    if open_sky_rain {
        min_ms = (min_ms * RAIN_WAIT_PERMILLE / 1_000).max(WAIT_FLOOR_MS);
        spread_ms = (spread_ms * RAIN_WAIT_PERMILLE / 1_000).max(WAIT_SPREAD_FLOOR_MS);
    }
    (min_ms, spread_ms)
}

/// 水里的一根线。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    /// 鱼咬钩的游戏时刻（毫秒）。
    pub bite_at_ms: u64,
}

impl Line {
    /// 在 `now_ms` 下钩，`roll` 决定这次等多久（基准晴天、无词条）。
    pub fn new(roll: u64, now_ms: u64) -> Self {
        Self::new_with_mods(roll, now_ms, false, 0)
    }

    /// 综合露天雨天与诱钓等级计算咬钩时刻。
    pub fn new_with_mods(roll: u64, now_ms: u64, open_sky_rain: bool, lure_level: u8) -> Self {
        let (min_ms, spread_ms) = wait_window_ms(open_sky_rain, lure_level);
        Line {
            bite_at_ms: now_ms.saturating_add(min_ms + roll % spread_ms),
        }
    }

    /// 水花轨迹开始向浮漂汇聚的时刻。
    pub fn trail_at_ms(&self) -> u64 {
        self.bite_at_ms.saturating_sub(TRAIL_LEAD_MS)
    }

    /// 当前是否处于咬钩前水花轨迹预警阶段。
    pub fn in_trail(&self, now_ms: u64) -> bool {
        (self.trail_at_ms()..self.bite_at_ms).contains(&now_ms)
    }

    /// 现在提竿能不能钓上来。
    pub fn biting(&self, now_ms: u64) -> bool {
        (self.bite_at_ms..self.bite_at_ms.saturating_add(BITE_MS)).contains(&now_ms)
    }

    /// 这一口已经错过。
    pub fn missed(&self, now_ms: u64) -> bool {
        now_ms >= self.bite_at_ms.saturating_add(BITE_MS)
    }
}

/// 编码单机抛竿状态；水面坐标经 `mw_world::put_pos` 兼容 32/64 位 `Coord`。
pub fn encode_cast(water: BlockPos, line: Line, told: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + 1 + 24 + 8 + 1);
    out.extend_from_slice(SAVE_MAGIC);
    out.push(SAVE_VERSION);
    put_pos(&mut out, water);
    out.extend_from_slice(&line.bite_at_ms.to_le_bytes());
    out.push(u8::from(told));
    out
}

/// 解码单机抛竿状态。魔数、版本、标志或长度任一不符都拒绝。
pub fn decode_cast(bytes: &[u8]) -> Result<(BlockPos, Line, bool), String> {
    let rest = bytes
        .strip_prefix(SAVE_MAGIC)
        .ok_or_else(|| "魔数不对".to_owned())?;
    let (&ver, mut rest) = rest.split_first().ok_or_else(|| "内容被截断".to_owned())?;
    if ver != SAVE_VERSION {
        return Err(format!("不支持的钓鱼存档版本 {ver}"));
    }
    let water = take_pos(&mut rest)?;
    let (bite, rest) = rest
        .split_first_chunk::<8>()
        .ok_or_else(|| "内容被截断".to_owned())?;
    let (&told, rest) = rest.split_first().ok_or_else(|| "内容被截断".to_owned())?;
    if told > 1 {
        return Err("提醒标志无效".to_owned());
    }
    if !rest.is_empty() {
        return Err("尾部有多余字节".to_owned());
    }
    Ok((
        water,
        Line {
            bite_at_ms: u64::from_le_bytes(*bite),
        },
        told == 1,
    ))
}
