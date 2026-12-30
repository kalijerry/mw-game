//! 回家传送点、引导预热、冷却计时与存档编解码。

use crate::PlayerId;
use mw_world::{BlockPos, Coord};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
/// 回家引导预热时长（毫秒）。
pub const HOME_WARMUP_MS: u64 = 10_000;
/// 回家传送后的冷却时长（毫秒）。
pub const HOME_COOLDOWN_MS: u64 = 600_000;

/// 开始回家引导失败的原因。
#[derive(Debug, PartialEq, Eq)]
pub enum HomeError {
    /// 尚未设置回家点。
    NoHome,
    /// 处于冷却中。
    Cooling {
        /// 剩余冷却时长（毫秒）。
        remaining_ms: u64,
    },
    /// 已有进行中的回家引导。
    Busy,
    /// 游戏时间戳计算溢出。
    TimeOverflow,
}
/// 推进回家状态机产生的事件。
#[derive(Debug, PartialEq, Eq)]
pub enum HomeEvent {
    /// 无事件。
    None,
    /// 引导完成，传送到目标方块坐标。
    Teleport(BlockPos),
}

#[derive(Default, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Home {
    at: [Coord; 3],
    ready: Option<u64>,
    until: u64,
}

/// 全体玩家的回家传送点与计时状态。
#[derive(Default, Debug)]
pub struct Homes(BTreeMap<PlayerId, Home>);
impl Homes {
    /// 创建空的回家记录表。
    pub fn new() -> Self {
        Self::default()
    }
    /// 设置玩家的回家点，并取消进行中的引导。
    pub fn set_home(&mut self, p: PlayerId, at: BlockPos) {
        let state = self.0.entry(p).or_default();
        state.at = [at.x, at.y, at.z];
        // Never transfer a running warmup to a different destination.
        state.ready = None;
    }
    /// 在游戏时间 `now_ms`（毫秒）开始回家引导。
    pub fn begin(&mut self, p: PlayerId, now_ms: u64) -> Result<(), HomeError> {
        let home = self.0.get_mut(&p).ok_or(HomeError::NoHome)?;
        if home.ready.is_some() {
            return Err(HomeError::Busy);
        }
        if now_ms < home.until {
            return Err(HomeError::Cooling {
                remaining_ms: home.until - now_ms,
            });
        }
        let ready = now_ms
            .checked_add(HOME_WARMUP_MS)
            .ok_or(HomeError::TimeOverflow)?;
        ready
            .checked_add(HOME_COOLDOWN_MS)
            .ok_or(HomeError::TimeOverflow)?;
        home.ready = Some(ready);
        Ok(())
    }
    /// 玩家受伤时取消进行中的回家引导，不触发冷却。
    pub fn on_damage(&mut self, p: PlayerId) {
        if let Some(h) = self.0.get_mut(&p) {
            h.ready = None
        }
    }
    /// 推进到游戏时间 `now_ms`（毫秒），引导到期时返回传送事件。
    pub fn poll(&mut self, p: PlayerId, now_ms: u64) -> HomeEvent {
        let Some(h) = self.0.get_mut(&p) else {
            return HomeEvent::None;
        };
        if let Some(ready) = h.ready.filter(|&t| t <= now_ms) {
            h.ready = None;
            h.until = ready + HOME_COOLDOWN_MS;
            let [x, y, z] = h.at;
            return HomeEvent::Teleport(BlockPos::new(x, y, z));
        }
        HomeEvent::None
    }
    /// 返回玩家在 `now_ms`（毫秒）时的剩余冷却时长（毫秒）。
    pub fn cooldown_left_ms(&self, p: PlayerId, now_ms: u64) -> u64 {
        self.0.get(&p).map_or(0, |h| h.until.saturating_sub(now_ms))
    }
    /// 将回家记录序列化为带版本号的字节数组。
    pub fn to_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(&(1u8, self.0.iter().collect::<Vec<_>>())).expect("finite home data")
    }
    /// 从序列化字节恢复回家记录，校验版本号、时钟约束与玩家唯一性。
    pub fn from_bytes(b: &[u8]) -> Result<Self, String> {
        let (v, entries): (u8, Vec<(PlayerId, Home)>) =
            serde_json::from_slice(b).map_err(|e| e.to_string())?;
        if v != 1 {
            return Err("unknown home version".into());
        }
        let mut out = Self::new();
        for (id, h) in entries {
            if h.ready.is_some_and(|r| {
                r.saturating_sub(HOME_WARMUP_MS) < h.until
                    || r < HOME_WARMUP_MS
                    || r.checked_add(HOME_COOLDOWN_MS).is_none()
            }) {
                return Err("invalid home clock".into());
            }
            if out.0.insert(id, h).is_some() {
                return Err("duplicate player".into());
            }
        }
        Ok(out)
    }
}
