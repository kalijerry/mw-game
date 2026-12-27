//! 测点。

/// 测的是什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quantity {
    /// 温度，摄氏度。
    Temperature,
    /// 压力，千帕。
    Pressure,
    /// 流量，每秒毫升。
    Flow,
}

/// 量程档：材料越好，量得越高。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Range {
    Low,
    Mid,
    High,
}

/// 传信号的方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drive {
    /// 气动：不用电、耐爆，信号跑不远。
    Pneumatic,
    /// 电动：传得远，要稳压电源。
    Electric,
}

impl Drive {
    /// 到表头或调节器最远几格。
    pub fn reach(self) -> u32 {
        match self {
            Drive::Pneumatic => 16,
            Drive::Electric => 256,
        }
    }
}

/// 读不出数的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// 电动仪表没接稳压电源。
    NoPower,
    /// 离得太远。
    TooFar { reach: u32 },
    /// 超了量程，换一档。
    OverRange { top: u32 },
}

/// 一个测点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sensor {
    pub quantity: Quantity,
    pub range: Range,
    pub drive: Drive,
}

impl Sensor {
    /// 量程上限。
    pub fn top(&self) -> u32 {
        let [low, mid, high] = match self.quantity {
            Quantity::Temperature => [200, 800, 2_000],
            Quantity::Pressure => [600, 4_000, 25_000],
            Quantity::Flow => [100, 1_000, 10_000],
        };
        match self.range {
            Range::Low => low,
            Range::Mid => mid,
            Range::High => high,
        }
    }

    /// 读 `actual`。分辨率是量程的百分之一：量程选得太大，小数值读得粗。
    pub fn read(&self, actual: u32, distance: u32, powered: bool) -> Result<u32, ReadError> {
        if self.drive == Drive::Electric && !powered {
            return Err(ReadError::NoPower);
        }
        let reach = self.drive.reach();
        if distance > reach {
            return Err(ReadError::TooFar { reach });
        }
        let top = self.top();
        if actual > top {
            return Err(ReadError::OverRange { top });
        }
        let step = top / 100;
        Ok(actual / step * step)
    }
}
