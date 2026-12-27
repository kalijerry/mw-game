//! 外域防护：背包里的防护件决定消耗快慢，额度耗尽时送回。
//!
//! 额度与消耗规则在 `mw_worldgen::world_region_environments`；这里只把物品对应到部件，
//! 并记下该提醒玩家的时刻。不读世界、不动背包，宿主按返回的事件处理。

use mw_worldgen::world_region_environments::{
    drain_per_s, Place, Quota, RegionEnv, Suit, QUOTA_CAP,
};

/// 防护服核心。没带它，其余部件不起作用。
pub const CORE: &str = "suit_core";
/// 隔热件。
pub const INSULATION: &str = "suit_insulation";
/// 密封件。
pub const SEAL: &str = "suit_seal";
/// 屏蔽件，下标加 1 是能挡的级数。
pub const SHIELDS: [&str; 3] = ["suit_shield_t1", "suit_shield_t2", "suit_shield_t3"];
/// 补给包：额度低时自动用掉一个。
pub const RECHARGE: &str = "suit_recharge_pack";
/// 一个补给包补回的额度。
pub const RECHARGE_UNITS: u64 = 300;
/// 环境表：带着它，每掉四分之一报一次数。
pub const GAUGE: &str = "suit_gauge";
/// 回舱信号器：带着它，额度耗尽只退回返航点，不用回本土再起航。
pub const HOMING: &str = "capsule_homing";

/// 背包里的部件拼出的防护服。`have` 回答某物品带了没有。
pub fn suit_from(have: impl Fn(&str) -> bool) -> Suit {
    if !have(CORE) {
        return Suit::default();
    }
    let shield = SHIELDS
        .iter()
        .rposition(|key| have(key))
        .map_or(0, |i| i as u8 + 1);
    Suit {
        insulation: have(INSULATION),
        seal: have(SEAL),
        shield,
    }
}

/// 这套防护在当地户外能待的秒数（按当前剩余额度）。
pub fn stay_secs(env: &RegionEnv, suit: &Suit, units: u64) -> u64 {
    units / drain_per_s(env, suit)
}

/// 推进一步后要让宿主做的事。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// 没有要说的。
    Quiet,
    /// 额度掉过一个四分之一线，值是剩下的百分比上限（75、50、25）。
    Below(u64),
    /// 额度耗尽，送回。
    Recall,
}

/// 一名玩家在外域的防护额度。
#[derive(Clone, Copy, Debug)]
pub struct Gauge {
    quota: Quota,
    quarter: u64,
}

impl Default for Gauge {
    fn default() -> Self {
        Self {
            quota: Quota::full(),
            quarter: 4,
        }
    }
}

impl Gauge {
    /// 剩余额度。
    pub fn units(&self) -> u64 {
        self.quota.units()
    }

    /// 剩余不足四分之一、值得用补给包。
    pub fn wants_recharge(&self) -> bool {
        self.units() < QUOTA_CAP / 4
    }

    /// 用掉一个补给包。
    pub fn recharge(&mut self, env: &RegionEnv, suit: &Suit) {
        let dt = RECHARGE_UNITS * 1000 / mw_worldgen::world_region_environments::RECOVER_PER_S;
        self.quota.step(env, suit, Place::Shelter, dt);
        self.quarter = self.current_quarter();
    }

    fn current_quarter(&self) -> u64 {
        (self.units() * 4).div_ceil(QUOTA_CAP)
    }

    /// 推进 `dt_ms` 毫秒。庇护处恢复，户外按防护消耗。
    pub fn step(&mut self, env: &RegionEnv, suit: &Suit, place: Place, dt_ms: u64) -> Event {
        if self.quota.step(env, suit, place, dt_ms).is_some() {
            return Event::Recall;
        }
        let quarter = self.current_quarter();
        let dropped = quarter < self.quarter;
        self.quarter = quarter;
        match (dropped, quarter) {
            (true, 1..=3) => Event::Below(quarter * 25),
            _ => Event::Quiet,
        }
    }
}
