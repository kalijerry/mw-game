//! 调节回路和联锁。

use crate::{ReadError, Sensor};

/// 被调节的工艺：各有各的脾气。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Process {
    /// 制冷：反应快。
    Cooling,
    /// 蒸馏：滞后大。
    Distilling,
    /// 电解：要稳。
    Electrolysis,
    /// 窑炉：热得慢、凉得慢。
    Kiln,
}

/// 三个旋钮，各 0–9。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Knobs {
    /// 比例：拧大了反应快，过头就过冲。
    pub gain: u8,
    /// 积分：消掉偏差。
    pub integral: u8,
    /// 阻尼：压住来回摆。
    pub damping: u8,
}

impl Process {
    /// 这个工艺最合适的旋钮位置。
    fn ideal(self) -> Knobs {
        let [gain, integral, damping] = match self {
            Process::Cooling => [7, 4, 2],
            Process::Distilling => [3, 6, 5],
            Process::Electrolysis => [4, 3, 7],
            Process::Kiln => [2, 7, 3],
        };
        Knobs {
            gain,
            integral,
            damping,
        }
    }
}

/// 一个调节回路。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Regulator {
    pub process: Process,
    pub knobs: Knobs,
}

impl Regulator {
    /// 稳下来以后的波动，千分比。比例拧过头（过冲）比拧得不够（跟不上）更糟。
    pub fn ripple(&self) -> u32 {
        let want = self.process.ideal();
        let off = |got: u8, ideal: u8| u32::from(got.min(9).abs_diff(ideal));
        let over = u32::from(self.knobs.gain.min(9).saturating_sub(want.gain));
        20 + 40 * off(self.knobs.gain, want.gain)
            + 30 * over
            + 25 * off(self.knobs.integral, want.integral)
            + 25 * off(self.knobs.damping, want.damping)
    }

    /// 读得到数才调得动；读不到时按没装调节器算。
    pub fn run(
        &self,
        sensor: &Sensor,
        actual: u32,
        distance: u32,
        powered: bool,
        interlock: Interlock,
    ) -> Result<Effect, ReadError> {
        sensor.read(actual, distance, powered)?;
        Ok(interlock.judge(self.ripple()))
    }
}

/// 联锁设定：波动超过 `trip` 就停机。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interlock {
    /// 停机线，千分比。
    pub trip: u32,
}

/// 波动在这以内算稳。
const STEADY: u32 = 80;
/// 超过这个，产品降级。
const ROUGH: u32 = 250;

/// 调节的结果，用在产线上。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// 很稳：产量和能耗变好。
    Steady,
    /// 一般：和不装调节器一样。
    Plain,
    /// 抖得厉害又没被联锁停下：产品降级。
    Degraded,
    /// 联锁停机。
    Tripped,
}

impl Effect {
    /// （速度千分比，耗电千分比）。
    pub fn rates(self) -> (u32, u32) {
        match self {
            Effect::Steady => (1150, 900),
            Effect::Plain => (1000, 1000),
            Effect::Degraded => (850, 1100),
            Effect::Tripped => (0, 0),
        }
    }
}

impl Interlock {
    /// 按波动给结论。
    pub fn judge(self, ripple: u32) -> Effect {
        if ripple > self.trip {
            Effect::Tripped
        } else if ripple <= STEADY {
            Effect::Steady
        } else if ripple <= ROUGH {
            Effect::Plain
        } else {
            Effect::Degraded
        }
    }
}
