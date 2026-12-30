//! 远行舱和货运发射台。检查本身不扣燃料。

/// 区域通行等级。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clearance(pub u8);

/// 通行检查失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessError {
    /// 远行舱等级低于目标区域要求。
    InsufficientClearance {
        /// 所需的最低通行等级。
        need: u8,
    },
}

/// 检查远行舱等级是否满足目标区域通行要求；不扣燃料。
pub fn check_clearance(ship_level: u8, region: Clearance) -> Result<(), AccessError> {
    if ship_level < region.0 {
        Err(AccessError::InsufficientClearance { need: region.0 })
    } else {
        Ok(())
    }
}

/// 计算单程燃料消耗：按航段数与每 100 份载货（向上取整）计档。
pub fn flight_fuel(segments: u32, cargo: u32) -> u64 {
    u64::from(segments) * (40 + 10 * u64::from(cargo.div_ceil(100)))
}

/// 往返燃料检查结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FuelCheck {
    /// 燃料足够完成往返。
    Enough,
    /// 足以去程，但返程缺少燃料。
    ShortForReturn {
        /// 返程缺少的燃料量。
        missing: u64,
    },
    /// 燃料不足以完成去程。
    ShortForOutbound,
}

/// 比较现有燃料与去程、返程所需燃料，返回检查结果。
pub fn fuel_check(have: u64, out: u64, back: u64) -> FuelCheck {
    match have.checked_sub(out) {
        None => FuelCheck::ShortForOutbound,
        Some(left) if left < back => FuelCheck::ShortForReturn {
            missing: back - left,
        },
        _ => FuelCheck::Enough,
    }
}

/// 首次前往使用默认点。以后仅接受已建造且由玩家选中的信标。
pub fn landing(default: u64, beacons: &[u64], selected: Option<u64>) -> u64 {
    selected
        .filter(|id| beacons.contains(id))
        .unwrap_or(default)
}

/// 货运发射台参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Launcher {
    /// 发射节拍间隔，单位为游戏毫秒。
    pub period_ms: u64,
    /// 单舱最大载货份数。
    pub capacity: u32,
}
impl Default for Launcher {
    fn default() -> Self {
        Self {
            period_ms: 600000,
            capacity: 400,
        }
    }
}

/// 单次发射生成的货舱记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capsule {
    /// 本舱装载的货物份数。
    pub cargo: u32,
    /// 本舱去程消耗的燃料量。
    pub fuel: u64,
    /// 发射时刻，单位为游戏毫秒。
    pub depart_ms: u64,
    /// 抵达时刻，单位为游戏毫秒。
    pub arrive_ms: u64,
}

/// 在指定节拍序号按库存与舱容尝试发射一舱；无货、节拍为 0 或时间溢出时返回 `None`。
pub fn launch(l: &Launcher, cycle_index: u64, stock: u32, segments: u32) -> Option<Capsule> {
    let cargo = stock.min(l.capacity);
    if cargo == 0 || l.period_ms == 0 {
        return None;
    }
    let depart_ms = cycle_index.checked_add(1)?.checked_mul(l.period_ms)?;
    let arrive_ms = depart_ms.checked_add(u64::from(segments) * 60000)?;
    Some(Capsule {
        cargo,
        fuel: flight_fuel(segments, cargo),
        depart_ms,
        arrive_ms,
    })
}
