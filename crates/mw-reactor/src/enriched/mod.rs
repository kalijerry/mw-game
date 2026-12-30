//! Demand-driven output with integer microliter reservations.
mod fuel;
mod save;
use crate::{bounded, DecodeError};
pub use fuel::{burn_table, FuelSpec, FUELS};

/// 输出上限（单位/秒，数值上等于毫单位/毫秒）。
pub const OUTPUT_CAP: u64 = 2_430;
/// 每输出 100 单位消耗的冷却液毫升数。
pub const COOLANT_PER_100: u64 = 1;

/// 富集燃料堆的储罐余量（微升）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tanks {
    /// 燃料余量（微升）。
    pub fuel_ul: u64,
    /// 冷却液余量（微升）。
    pub coolant_ul: u64,
    /// 增益液余量（微升）。
    pub booster_ul: u64,
    /// 废液仓剩余可用容量（微升）。
    pub waste_room_ul: u64,
}

/// 本次推进的限制因素。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// 未触发限制，按请求输出。
    None,
    /// 请求输出或推进时长为零。
    Demand,
    /// 受 [`OUTPUT_CAP`] 端口上限限制。
    PortCap,
    /// 受冷却液存量或供给速率限制。
    Coolant,
    /// 受废液仓剩余容量限制。
    WasteFull,
    /// 受燃料或增益液存量限制。
    NoFuel,
}

/// 富集燃料堆运行时状态，按整微升预留并保留余下毫单位信用。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reactor {
    fuel: usize,
    booster: bool,
    tanks: Tanks,
    // Unused energy from the last whole microliter reserved.
    fuel_credit: u64,
    coolant_credit: u64,
    booster_credit: u64,
    // Tenths of a milliunit afforded by the coolant feed rate.
    rate_tenths: u8,
}

/// 单次推进的输出与限幅原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Out {
    /// 本次实际产出能量（毫单位）。
    pub energy_mu: u64,
    /// 本次推进命中的限制因素。
    pub limit: Limit,
}

fn available(ul: u64, unit: u64, credit: u64) -> u128 {
    u128::from(ul) * u128::from(unit) + u128::from(credit)
}

fn debit(energy: u64, unit: u64, credit: &mut u64) -> u64 {
    let need = energy.saturating_sub(*credit);
    let used = need.div_ceil(unit);
    *credit = (available(used, unit, *credit) - u128::from(energy)) as u64;
    used
}

impl Reactor {
    /// Fuel indices are zero based. Invalid presets fall back to the first.
    pub fn new(fuel: usize, booster: bool) -> Self {
        Self {
            fuel: if fuel < FUELS.len() { fuel } else { 0 },
            booster,
            tanks: Tanks::default(),
            fuel_credit: 0,
            coolant_credit: 0,
            booster_credit: 0,
            rate_tenths: 0,
        }
    }
    /// 是否正是这档富集液、这个增益设定的堆。
    pub fn is(&self, fuel: usize, booster: bool) -> bool {
        self.fuel == fuel && self.booster == booster
    }
    /// 返回储罐余量的可变引用，供调用方补料或腾出废液空间。
    pub fn tanks_mut(&mut self) -> &mut Tanks {
        &mut self.tanks
    }
    /// 返回储罐余量的只读引用。
    pub fn tanks(&self) -> &Tanks {
        &self.tanks
    }
    /// 已扣燃料中尚未消耗的余量能量（毫单位）。
    pub fn fuel_credit_mu(&self) -> u64 {
        self.fuel_credit
    }

    /// The coolant argument is the maximum sustainable draw rate from the
    /// local coolant stock. The caller supplies inventory through tanks_mut.
    pub fn advance(&mut self, dt_ms: u64, demand: u64, coolant_supply_per_s_ul: u64) -> Out {
        if demand == 0 || dt_ms == 0 {
            return Out {
                energy_mu: 0,
                limit: Limit::Demand,
            };
        }
        let value = fuel::value(self.fuel, self.booster);
        let mut energy = u128::from(demand.min(OUTPUT_CAP)) * u128::from(dt_ms);
        let mut limit = if demand > OUTPUT_CAP {
            Limit::PortCap
        } else {
            Limit::None
        };
        let rate = coolant_supply_per_s_ul.min(OUTPUT_CAP * 10);
        let tenths = u128::from(rate) * u128::from(dt_ms) + u128::from(self.rate_tenths);
        self.rate_tenths = (tenths % 10) as u8;
        let t = &mut self.tanks;
        let mut bound = |cap: u128, reason| {
            if cap < energy {
                energy = cap;
                limit = reason
            }
        };
        bound(
            available(t.waste_room_ul, value, self.fuel_credit),
            Limit::WasteFull,
        );
        bound(available(t.fuel_ul, value, self.fuel_credit), Limit::NoFuel);
        if self.booster {
            bound(
                available(t.booster_ul, value * 10, self.booster_credit),
                Limit::NoFuel,
            );
        }
        bound(
            available(t.coolant_ul, 100, self.coolant_credit),
            Limit::Coolant,
        );
        bound(tenths / 10, Limit::Coolant);
        let energy_mu = bounded(energy);
        let used = debit(energy_mu, value, &mut self.fuel_credit);
        t.fuel_ul -= used;
        t.waste_room_ul -= used;
        t.coolant_ul -= debit(energy_mu, 100, &mut self.coolant_credit);
        if self.booster {
            t.booster_ul -= debit(energy_mu, value * 10, &mut self.booster_credit);
        }
        Out { energy_mu, limit }
    }
}
