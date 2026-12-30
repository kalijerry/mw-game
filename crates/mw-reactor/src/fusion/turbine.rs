//! 等离子涡轮推进与存档编解码（标签 `4`）。
use crate::{
    bounded,
    codec::{Dec, DecodeError, Enc},
};

/// 等离子涡轮运行时状态，按整毫升预留并保留余下毫单位信用。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turbine {
    /// 每毫升等离子在 100% 效率下的能量（单位）。
    pub per_ml: u64,
    /// 发电效率百分比（`0..=100`）。
    pub efficiency_pct: u64,
    /// 输出口功率上限（单位/秒，数值上等于毫单位/毫秒）。
    pub port_cap: u64,
    // Energy available from the last milliliter, already removed from stock.
    credit_mu: u64,
}

/// 标准等离子涡轮预设（800 单位/毫升，90% 效率，上限 4,860 单位/秒）。
pub const PLASMA_TURBINE: Turbine = Turbine::new(800, 90, 4_860);

impl Turbine {
    /// 创建初始能量信用为零的等离子涡轮。
    pub const fn new(per_ml: u64, efficiency_pct: u64, port_cap: u64) -> Self {
        Self {
            per_ml,
            efficiency_pct,
            port_cap,
            credit_mu: 0,
        }
    }
    /// 已扣等离子中尚未消耗的余量能量（毫单位）。
    pub fn credit_mu(&self) -> u64 {
        self.credit_mu
    }
    fn value(&self) -> Option<u64> {
        if self.efficiency_pct > 100 || self.port_cap == 0 {
            return None;
        }
        self.per_ml
            .checked_mul(self.efficiency_pct)?
            .checked_mul(10)
            .filter(|&v| v > 0)
    }
    /// 推进 `dt_ms` 毫秒并至多取用 `plasma_ml` 毫升等离子，返回 `(产出毫单位, 实耗毫升)`；参数无效时返回 `(0, 0)`。
    pub fn advance(&mut self, dt_ms: u64, plasma_ml: u64) -> (u64, u64) {
        let Some(unit) = self.value() else {
            return (0, 0);
        };
        let cap = u128::from(self.port_cap) * u128::from(dt_ms);
        let available = u128::from(plasma_ml) * u128::from(unit) + u128::from(self.credit_mu);
        let output = bounded(available.min(cap));
        let used = output.saturating_sub(self.credit_mu).div_ceil(unit);
        self.credit_mu = (u128::from(used) * u128::from(unit) + u128::from(self.credit_mu)
            - u128::from(output)) as u64;
        (output, used)
    }
    /// 将当前涡轮参数与余量信用编码为存档字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(4);
        for v in [
            self.per_ml,
            self.efficiency_pct,
            self.port_cap,
            self.credit_mu,
        ] {
            e.word(v)
        }
        e.finish()
    }
    /// 从 [`Turbine::encode`] 生成的字节恢复状态，校验参数有效性及余量上界。
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(bytes, 4)?;
        let mut t = Self::new(d.word()?, d.word()?, d.word()?);
        t.credit_mu = d.word()?;
        if t.value().is_none_or(|v| t.credit_mu >= v) {
            return Err(DecodeError::Invalid);
        }
        d.finish()?;
        Ok(t)
    }
}
