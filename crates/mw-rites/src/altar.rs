//! 环境祭台储量、植物计分与法阵阶判定。

use crate::{RiteError, RiteState};
use serde::{Deserialize, Serialize};
/// 环境祭台扫描周边植物的半径（格）。
pub const ALTAR_RADIUS: u32 = 8;
/// 环境祭台扫描半径内某一种植物的统计。
#[derive(Debug, Clone, Copy)]
pub struct Plant {
    /// 该种植物的数量（计分时单种至多计 6 株）。
    pub count: u32,
    /// 该种植物每株的权重。
    pub weight: u32,
}
/// Supply one total per species within the altar's scan radius.
pub fn altar_score(plants: &[Plant]) -> u32 {
    plants.iter().fold(0u32, |sum, p| {
        sum.saturating_add(p.count.min(6).saturating_mul(p.weight))
    })
}

/// 环境祭台状态，保存植物得分与内部毫单位储量。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvAltar {
    score: u32,
    milli: u64,
}
impl RiteState for EnvAltar {
    fn valid(&self) -> bool {
        self.milli <= 1000 * u64::from(self.cap())
    }
}
impl EnvAltar {
    /// 根据初始植物列表创建空储量的环境祭台。
    pub fn new(plants: &[Plant]) -> Self {
        Self {
            score: altar_score(plants),
            milli: 0,
        }
    }
    /// 按新的植物列表刷新得分，并将储量截断至新上限。
    pub fn update(&mut self, plants: &[Plant]) {
        self.score = altar_score(plants);
        self.step(0);
    }
    /// 储量上限，等于当前得分的 100 倍。
    pub fn cap(&self) -> u32 {
        self.score.saturating_mul(100)
    }
    /// 每秒自动回复的储量，等于当前得分。
    pub fn regen_per_s(&self) -> u32 {
        self.score
    }
    /// 当前可用整数储量（内部毫单位向下取整）。
    pub fn cur(&self) -> u32 {
        (self.milli / 1000) as u32
    }
    /// 按游戏毫秒推进自动回复，不超过储量上限。
    pub fn step(&mut self, dt_ms: u64) {
        let gain = dt_ms.saturating_mul(u64::from(self.score));
        self.milli = self
            .milli
            .saturating_add(gain)
            .min(1000 * u64::from(self.cap()));
    }
    /// 扣除 `amount` 储量；不足时不扣除并返回缺口。
    pub fn spend(&mut self, amount: u32) -> Result<(), RiteError> {
        if self.cur() < amount {
            return Err(RiteError::Insufficient(amount - self.cur()));
        }
        self.milli -= u64::from(amount) * 1000;
        Ok(())
    }
    /// An unattainable amount takes unbounded time.
    pub fn wait_ms(&self, amount: u32) -> u64 {
        if self.cur() >= amount {
            return 0;
        }
        if amount > self.cap() {
            return u64::MAX;
        }
        (u64::from(amount) * 1000 - self.milli).div_ceil(self.score.into())
    }
}
/// 按法阵半径计算法阵阶（0 至 3）。
pub fn circle_tier(radius: u32) -> u8 {
    match radius {
        0..=2 => 0,
        3..=4 => 1,
        5..=6 => 2,
        _ => 3,
    }
}
/// 校验法阵半径是否达到所需法阵阶 `need_tier`。
pub fn check_circle(radius: u32, need_tier: u8) -> Result<(), RiteError> {
    if circle_tier(radius) < need_tier {
        return Err(RiteError::TierTooLow(format!(
            "需要半径 {} 以上的法阵",
            2 * u32::from(need_tier) + 1
        )));
    }
    Ok(())
}
