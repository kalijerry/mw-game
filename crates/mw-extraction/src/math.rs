//! 定点运算：萃取因子和级联留存比例。

use crate::Extractant;

/// 比例的定点单位：百万分之一。
pub const PPM: u64 = 1_000_000;

/// 因子和级数和的上限，超过就当作“全部进有机相”。
const CAP: u128 = 1_000_000_000_000_000;

/// 萃取因子 `E`，百万分数。先乘后除，保证酸度、相比相同则结果相同。
pub(crate) fn factor_ppm(d_milli: u32, x: &Extractant<'_>, acid_mm: u32, ratio_milli: u32) -> u64 {
    let mut value = (u128::from(d_milli) * u128::from(ratio_milli)).min(CAP);
    for _ in 0..x.acid_order {
        value = value
            .saturating_mul(u128::from(x.reference_acid_mm))
            .min(CAP * CAP)
            / u128::from(acid_mm.max(1));
    }
    value.min(CAP) as u64
}

/// `stages` 级逆流后不被转移的比例 `1 / (1 + E + … + E^stages)`，输入输出都是百万分数。
pub fn kept_ppm(factor_ppm: u64, stages: u16) -> u64 {
    let unit = u128::from(PPM);
    let factor = u128::from(factor_ppm).min(CAP);
    let (mut term, mut sum) = (unit, unit);
    for _ in 0..stages {
        term = (term.saturating_mul(factor) / unit).min(CAP * unit);
        sum = sum.saturating_add(term);
        if sum >= CAP * unit {
            return 0;
        }
    }
    (unit * unit / sum) as u64
}
