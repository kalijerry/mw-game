//! 从 `balance` 拆出：`station_balance`、`energy_for`、`assembled_cost` 等。

use super::*;

/// 查工位的暂定参数。
pub fn station_balance(station: &str) -> Option<&'static StationBalance> {
    STATION_BALANCE.iter().find(|b| b.station == station)
}

/// 配方能耗：工时按步数计，乘功率档。
pub fn energy_for(b: &StationBalance, time_ms: u64) -> u64 {
    time_ms / STEP_MS * u64::from(b.power)
}

/// 第 `tier` 档（0 档与 1 档同价）的装配机暂定成本：铁板 2 + 2 档、齿轮 1 + 档、电路板 档、工时 4 秒加每档 1 秒。
pub const fn assembled_cost(tier: u8) -> AssembledCost {
    let t = if tier == 0 { 1 } else { tier as u32 };
    AssembledCost {
        plates: 2 + 2 * t,
        gears: 1 + t,
        circuits: t,
        time_ms: 4000 + 1000 * t as u64,
    }
}

/// 装配机配方能耗：一档装配机每 50 毫秒耗一份，与已有装配机配方一致。
pub const fn energy_for_time(time_ms: u64) -> u64 {
    time_ms / STEP_MS
}
