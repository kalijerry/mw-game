//! 逐秒结算。

use serde::{Deserialize, Serialize};

use crate::devices::{Device, Fitting, CAPACITY, COMFORT_LIMIT, RESERVE_SECONDS};

/// 缺的是哪一样。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shortage {
    /// 没氧了。
    Oxygen,
    /// 二氧化碳满了。
    CarbonDioxide,
    /// 没净水了。
    Water,
    /// 温度超出范围。
    Heat,
}

/// 站的状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    /// 四样都够。
    Nominal,
    /// 缺一样，正在用应急储备；值是还能撑的秒数。
    Emergency(Shortage, u32),
    /// 储备用完，人必须撤回。账和设备都不损坏。
    Evacuate(Shortage),
}

/// 一段时间里不变的外部条件。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Step {
    /// 站里的人数；无人前哨填 0，不消耗生保。
    pub crew: u32,
    /// 供给生保设备的电力。
    pub power: u64,
    /// 外部环境每秒让温度偏移多少（冷区为负）。
    pub drift: i64,
    /// 装了哪些设备。
    pub fitting: Fitting,
}

/// 一座前哨的账。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outpost {
    /// 氧。
    pub oxygen: u64,
    /// 二氧化碳。
    pub co2: u64,
    /// 净水。
    pub water: u64,
    /// 灰水。
    pub grey: u64,
    /// 浓盐水，要拿去蒸干。
    pub brine: u64,
    /// 除下来的碳，可作还原剂取走。
    pub carbon: u64,
    /// 种出的口粮。
    pub food: u64,
    /// 温度偏离舒适点的量。
    pub heat: i64,
    /// 应急储备已经用掉的秒数。
    pub drawn: u32,
    /// 不足一秒的余量（毫秒）。
    pub carry_ms: u32,
}

/// 氧低于这个量时供氧设备才开，免得把水全拆成氧。
const OXYGEN_SETPOINT: u64 = CAPACITY / 60;

/// 一台设备一秒的消耗够了才干活，产物放得下才干活。
fn fits(have: u64, take: u64, into: u64, put: u64) -> bool {
    have >= take && into.saturating_add(put) <= CAPACITY
}

impl Outpost {
    /// 推进 `ms` 毫秒，返回走完后的状态。
    pub fn advance(&mut self, ms: u64, step: &Step) -> Status {
        let total = u64::from(self.carry_ms).saturating_add(ms);
        self.carry_ms = (total % 1000) as u32;
        for _ in 0..total / 1000 {
            self.second(step);
        }
        self.status(step.crew)
    }

    /// 眼下缺什么；无人时什么都不缺。
    pub fn shortage(&self, crew: u32) -> Option<Shortage> {
        if crew == 0 {
            None
        } else if self.oxygen == 0 {
            Some(Shortage::Oxygen)
        } else if self.co2 >= CAPACITY {
            Some(Shortage::CarbonDioxide)
        } else if self.water == 0 {
            Some(Shortage::Water)
        } else if self.heat.abs() > COMFORT_LIMIT {
            Some(Shortage::Heat)
        } else {
            None
        }
    }

    /// 现在的状态。
    pub fn status(&self, crew: u32) -> Status {
        match self.shortage(crew) {
            None => Status::Nominal,
            Some(s) if self.drawn >= RESERVE_SECONDS => Status::Evacuate(s),
            Some(s) => Status::Emergency(s, RESERVE_SECONDS - self.drawn),
        }
    }

    fn second(&mut self, step: &Step) {
        let on = step.fitting.running(step.power);
        self.heat = self.heat.saturating_add(step.drift);
        for (device, n) in Device::ORDER.into_iter().zip(on) {
            for _ in 0..n {
                self.work(device);
            }
        }
        let crew = u64::from(step.crew);
        self.oxygen = self.oxygen.saturating_sub(crew);
        self.co2 = (self.co2 + crew).min(CAPACITY);
        // 每人每秒喝掉一单位净水，全部变成灰水。
        let drunk = self.water.min(crew);
        self.water -= drunk;
        self.grey = (self.grey + drunk).min(CAPACITY);
        if self.shortage(step.crew).is_some() {
            self.drawn = (self.drawn + 1).min(RESERVE_SECONDS);
        } else {
            // 恢复正常后储备慢慢灌回去。
            self.drawn = self.drawn.saturating_sub(1);
        }
    }

    fn work(&mut self, device: Device) {
        match device {
            Device::Thermal => self.heat -= self.heat.clamp(-3, 3),
            Device::Scrubber if fits(self.co2, 4, self.water, 1) => {
                self.co2 -= 4;
                self.water += 1;
                self.carbon = (self.carbon + 2).min(CAPACITY);
            }
            Device::Electrolyzer
                if self.oxygen < OXYGEN_SETPOINT && fits(self.water, 2, self.oxygen, 4) =>
            {
                self.water -= 2;
                self.oxygen += 4;
            }
            Device::Recycler if fits(self.grey, 4, self.water, 3) => {
                self.grey -= 4;
                self.water += 3;
                self.brine = (self.brine + 1).min(CAPACITY);
            }
            Device::GrowBay if fits(self.co2, 1, self.oxygen, 1) && self.water > 0 => {
                self.co2 -= 1;
                self.water -= 1;
                self.oxygen += 1;
                self.grey = (self.grey + 1).min(CAPACITY);
                self.food = (self.food + 1).min(CAPACITY);
            }
            Device::BrineDryer if fits(self.brine, 1, self.water, 1) => {
                self.brine -= 1;
                self.water += 1;
            }
            Device::IceMelter if self.water + 2 <= CAPACITY => self.water += 2,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stocked() -> Outpost {
        Outpost {
            oxygen: 100,
            water: 100,
            ..Outpost::default()
        }
    }

    fn full_kit() -> Fitting {
        Device::ORDER
            .into_iter()
            .fold(Fitting::default(), |f, d| f.with(d, 1))
    }

    /// 一人不装设备：氧 100 秒耗尽，之后吃 300 秒储备。
    #[test]
    fn open_loop_runs_out_then_calls_for_evacuation() {
        let mut site = stocked();
        let step = Step {
            crew: 1,
            ..Step::default()
        };
        assert_eq!(site.advance(99_000, &step), Status::Nominal);
        assert_eq!(
            site.advance(1_000, &step),
            Status::Emergency(Shortage::Oxygen, RESERVE_SECONDS - 1)
        );
        assert_eq!(
            site.advance(299_000, &step),
            Status::Evacuate(Shortage::Oxygen)
        );
        assert_eq!((site.co2, site.water, site.grey), (399, 0, 100));
    }

    /// 种植舱加水回收和蒸干，水和气闭环：一人能一直住下去。
    #[test]
    fn closed_loop_sustains_one_person() {
        let mut site = stocked();
        let kit = Device::ORDER
            .into_iter()
            .filter(|&d| d != Device::IceMelter)
            .fold(Fitting::default(), |f, d| f.with(d, 1));
        let step = Step {
            crew: 1,
            power: 128,
            drift: -2,
            fitting: kit,
        };
        for _ in 0..600 {
            assert_eq!(site.advance(60_000, &step), Status::Nominal);
        }
    }

    /// 电不够时先保温控和除碳，供氧停了就缺氧。
    #[test]
    fn short_power_drops_the_later_devices() {
        assert_eq!(full_kit().running(40), [1, 1, 0, 0, 0, 0, 0]);
        assert_eq!(full_kit().running(72), [1, 1, 1, 0, 0, 0, 0]);
    }

    #[test]
    fn step_size_does_not_change_the_result() {
        let step = Step {
            crew: 2,
            power: 128,
            drift: 5,
            fitting: full_kit(),
        };
        let (mut one, mut many) = (stocked(), stocked());
        one.advance(500_000, &step);
        for _ in 0..2000 {
            many.advance(250, &step);
        }
        assert_eq!(one, many);
    }

    /// 不种植只电解：每四秒净亏一单位水，靠就地化冰补上。
    #[test]
    fn without_plants_the_site_needs_local_ice() {
        let dry = [
            Device::Scrubber,
            Device::Electrolyzer,
            Device::Recycler,
            Device::BrineDryer,
        ]
        .into_iter()
        .fold(Fitting::default(), |f, d| f.with(d, 1));
        let run = |fitting| {
            let mut site = stocked();
            let step = Step {
                crew: 1,
                power: 128,
                drift: 0,
                fitting,
            };
            site.advance(3_600_000, &step)
        };
        assert!(matches!(run(dry), Status::Evacuate(_)));
        assert_eq!(run(dry.with(Device::IceMelter, 1)), Status::Nominal);
    }

    #[test]
    fn an_unmanned_site_needs_no_life_support() {
        let mut site = Outpost::default();
        assert_eq!(site.advance(1_000_000, &Step::default()), Status::Nominal);
        assert_eq!(site.drawn, 0);
    }
}
