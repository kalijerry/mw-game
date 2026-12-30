//! 蜂种金属产物的能耗预算校验与工业蜂箱模块配置。

use crate::BeeRules;
use mw_genome::ACC_UNIT;
use std::collections::BTreeMap;

/// Four metal fragments make a share. Dividing the 100,000 contribution
/// units by 1,000 milliseconds first keeps the numerator bounded.
pub fn min_energy_per_share(
    rate_milli: u32,
    cap_items: u32,
    work_percents: &[u32],
    cycle_ms: u32,
) -> u64 {
    let mut minimum = u64::MAX;
    for &work in work_percents {
        for modules in 0..=3 {
            let contribution = u64::from(rate_milli)
                .saturating_mul(u64::from(work) + 40 * modules)
                .min(u64::from(cap_items) * ACC_UNIT);
            if contribution != 0 {
                let energy = (8 + 8 * modules) * u64::from(cycle_ms) * 400;
                minimum = minimum.min(energy.div_ceil(contribution));
            }
        }
    }
    minimum
}
impl BeeRules {
    /// 校验各蜂种金属产物的最低每份能耗均不低于矿石参考值，返回缺失或低于下限的错误。
    pub fn check_budget(
        &self,
        ore_energy_per_share: &BTreeMap<String, u64>,
    ) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        for s in &self.species {
            for p in &s.products {
                let Some(metal) = &p.metal else { continue };
                let actual = min_energy_per_share(
                    p.rate_milli,
                    p.cap_items.unwrap_or(1),
                    &self.values["work"],
                    self.cycle_ms,
                );
                match ore_energy_per_share.get(metal) {
                    None => errors.push(format!("{}/{} missing comparison", s.allele, metal)),
                    Some(&min) if actual < min => {
                        errors.push(format!("{}/{} {actual} < {min}", s.allele, metal))
                    }
                    _ => (),
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

/// 工业蜂箱安装的模块配置（至多 4 个槽位）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    /// 产量模块数量（0..=3）。
    pub yield_n: u8,
    /// 是否安装寿命模块（对后续放入的蜂王翻倍寿命）。
    pub life: bool,
    /// 温度平移档位（与 `humid` 绝对值之和不超过 2）。
    pub temp: i8,
    /// 湿度平移档位（与 `temp` 绝对值之和不超过 2）。
    pub humid: i8,
    /// 是否安装循环模块（蜂王换代时自动保留公主与首只雄蜂回装）。
    pub looped: bool,
}
impl Mods {
    fn shifts(&self) -> u32 {
        u32::from(self.temp.unsigned_abs()) + u32::from(self.humid.unsigned_abs())
    }
    /// 校验模块槽位总数（不超过 4）、产量模块数（不超过 3）与温湿度平移总档位（不超过 2）。
    pub fn validate(&self) -> Result<(), String> {
        let slots =
            u32::from(self.yield_n) + u32::from(self.life) + self.shifts() + u32::from(self.looped);
        if slots > 4 || self.yield_n > 3 || self.shifts() > 2 {
            return Err("invalid hive modules".into());
        }
        Ok(())
    }
    /// 计算该模块组合下的工业蜂箱功耗（瓦）。
    pub fn power_w(&self) -> u32 {
        8 + 8 * u32::from(self.yield_n)
            + 4 * u32::from(self.life)
            + 6 * self.shifts()
            + 2 * u32::from(self.looped)
    }
    /// 计算产量模块提供的工效百分比加成。
    pub fn bonus_percent(&self) -> u32 {
        40 * u32::from(self.yield_n)
    }
}
