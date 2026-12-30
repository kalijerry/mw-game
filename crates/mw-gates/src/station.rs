//! 轨道站行程。质量等于站内方块数，时长单位为秒，货舱时刻单位为毫秒。

/// 按推进单元数量计算总推力（每单元 10）。
pub fn thrust(units: u32) -> u64 {
    u64::from(units) * 10
}
/// 计算给定站点质量起航所需的最小推力（每 50 质量向上取整）。
pub fn min_thrust(mass: u64) -> u64 {
    mass.div_ceil(50)
}
/// 检查推力是否足够起航；不足时返回缺少的推力差值。
pub fn can_depart(mass: u64, thrust: u64) -> Result<(), u64> {
    let need = min_thrust(mass);
    if thrust < need {
        Err(need - thrust)
    } else {
        Ok(())
    }
}

/// 无推力的非空站不能起航，返回最大时长。起航前调用 `can_depart` 检查。
pub fn leg_seconds(mass: u64, thrust: u64) -> u64 {
    if mass == 0 {
        0
    } else if thrust == 0 {
        u64::MAX
    } else {
        mass.div_ceil(thrust).saturating_mul(30)
    }
}
/// 计算单程行程消耗的燃料（按质量每 20 向上取整）。
pub fn leg_fuel(mass: u64) -> u64 {
    mass.div_ceil(20)
}
/// 地表往返单次行程的固定燃料消耗。
pub const SURFACE_TRIP_FUEL: u64 = 20;
/// 计算货舱在轨道站抵达约束下的实际可用抵达时刻（取两者较晚值）。
pub fn capsule_arrival(original_ms: u64, station_arrival_ms: u64) -> u64 {
    original_ms.max(station_arrival_ms)
}
