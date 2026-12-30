//! 整件产出的定点数余量累加器，避免浮点误差并保持跨周期确定性。

/// 单个整件对应的内部累加器单位（千分件乘以百分数）。
pub const ACC_UNIT: u64 = 100_000;

/// 跨周期保留小数余量的整件产出累加器。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Accum {
    /// 尚未凑满整件的余量（单位为 `1 / ACC_UNIT` 件）。
    pub rem: u32,
}

/// 带上限累加的一次发放结果。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Payout {
    /// 本次实际发放的整件数。
    pub items: u32,
    /// 超出上限而被丢弃的数量（以累加器单位计）。
    pub discarded: u64,
}

impl Accum {
    /// 按千分件速率、百分数倍率与周期次数累计整件产出。
    ///
    /// 先拆分单次贡献的整数与小数部分再乘以次数，即使 `times` 为 `u32::MAX`
    /// 小数部分仍可放入 `u64`；整件数超出 `u32` 时饱和返回且不破坏后续周期余量。
    pub fn add(&mut self, rate_milli: u32, percent: u32, times: u32) -> u32 {
        let per = u64::from(rate_milli) * u64::from(percent);
        let times = u64::from(times);
        let fractional = (per % ACC_UNIT) * times + u64::from(self.rem);
        self.rem = (fractional % ACC_UNIT) as u32;
        let whole = (per / ACC_UNIT)
            .saturating_mul(times)
            .saturating_add(fractional / ACC_UNIT);
        u32::try_from(whole).unwrap_or(u32::MAX)
    }

    /// 预览累计后的整件产出，不修改当前余量。
    pub fn peek(&self, rate_milli: u32, percent: u32, times: u32) -> u32 {
        let mut copy = *self;
        copy.add(rate_milli, percent, times)
    }

    /// 按整件上限累计单次贡献；仅当贡献严格超过上限时才清空并丢弃既有余量。
    pub fn add_capped(&mut self, rate_milli: u32, percent: u32, cap_items: u32) -> Payout {
        let contribution = u64::from(rate_milli) * u64::from(percent);
        let cap = u64::from(cap_items) * ACC_UNIT;
        if contribution > cap {
            let discarded = contribution - cap + u64::from(self.rem);
            self.rem = 0;
            Payout {
                items: cap_items,
                discarded,
            }
        } else {
            Payout {
                items: self.add(rate_milli, percent, 1),
                discarded: 0,
            }
        }
    }
}
