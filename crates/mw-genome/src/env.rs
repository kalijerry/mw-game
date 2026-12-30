//! 温湿度等级、适生窗口与越界缺项判定。

/// 场地温湿度等级（温度 `0..=4`，湿度 `0..=2`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Climate {
    /// 温度等级（寒 0 至炽 4）。
    pub temp: u8,
    /// 湿度等级（干 0 至湿 2）。
    pub humid: u8,
}

impl Climate {
    /// 按给定增量平移温度与湿度等级，并钳制在有效范围（温度 `0..=4`，湿度 `0..=2`）。
    pub fn shifted(self, dt: i8, dh: i8) -> Self {
        Self {
            temp: self.temp.saturating_add_signed(dt).min(4),
            humid: self.humid.saturating_add_signed(dh).min(2),
        }
    }
}

/// 以中心等级与对称容差表示的适生温湿度窗口。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Window {
    /// 中心温度等级。
    pub temp: u8,
    /// 温度容差档数。
    pub temp_tol: u8,
    /// 中心湿度等级。
    pub humid: u8,
    /// 湿度容差档数。
    pub humid_tol: u8,
}

/// 气候相对适生窗口的越界项及差值档数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvMiss {
    /// 温度低于下限，附缺少档数。
    TempLow(u8),
    /// 温度高于上限，附超出档数。
    TempHigh(u8),
    /// 湿度低于下限，附缺少档数。
    HumidLow(u8),
    /// 湿度高于上限，附超出档数。
    HumidHigh(u8),
}

impl Window {
    /// 将温度与湿度容差各放宽 `extra` 档（饱和加法）。
    pub fn widened(self, extra: u8) -> Self {
        Self {
            temp_tol: self.temp_tol.saturating_add(extra),
            humid_tol: self.humid_tol.saturating_add(extra),
            ..self
        }
    }

    /// 校验给定气候是否落入窗口；越界时返回全部缺项（上界钳制在温度 4、湿度 2）。
    pub fn check(&self, c: Climate) -> Result<(), Vec<EnvMiss>> {
        let mut misses = Vec::new();
        let t_min = self.temp.saturating_sub(self.temp_tol);
        let t_max = self.temp.saturating_add(self.temp_tol).min(4);
        let h_min = self.humid.saturating_sub(self.humid_tol);
        let h_max = self.humid.saturating_add(self.humid_tol).min(2);
        if c.temp < t_min {
            misses.push(EnvMiss::TempLow(t_min - c.temp));
        } else if c.temp > t_max {
            misses.push(EnvMiss::TempHigh(c.temp - t_max));
        }
        if c.humid < h_min {
            misses.push(EnvMiss::HumidLow(h_min - c.humid));
        } else if c.humid > h_max {
            misses.push(EnvMiss::HumidHigh(c.humid - h_max));
        }
        if misses.is_empty() {
            Ok(())
        } else {
            Err(misses)
        }
    }
}
