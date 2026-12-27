//! 光伏逆变：直接上网照旧，加逆变器损耗更低。纯整数。
//!
//! 组串小逆变器贴着一块光伏板，只帮这一块，互不影响。逆变站接在电网上帮网里全部光伏板，
//! 增益更高，但要散热，带的板太多就打折；拆掉它整片一起掉回原来的出力。两种不叠加。

use crate::cooling::Cooler;

/// 逆变器的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inverter {
    /// 组串小逆变器。
    String,
    /// 逆变站。
    Central,
}

/// 小逆变器给一块板多出的千分比。
pub const STRING_BONUS: u32 = 60;
/// 散热足够时逆变站给每块板多出的千分比。
pub const CENTRAL_BONUS: u32 = 120;
/// 每一份散热能力带得动的板数。
const PANELS_PER_HEAT: usize = 8;

/// 散热能力 `heat` 带得动的板数。
pub fn panels_capacity(heat: usize) -> usize {
    heat.saturating_mul(PANELS_PER_HEAT)
}

/// 一座逆变站给 `panels` 块板每块多出多少。`heat` 是 [`crate::cooling::heat_capacity`] 的结果。
pub fn central_bonus(panels: usize, heat: usize) -> u32 {
    let capacity = panels_capacity(heat);
    if panels <= capacity {
        CENTRAL_BONUS
    } else {
        (u64::from(CENTRAL_BONUS) * capacity as u64 / panels as u64) as u32
    }
}

/// 一台逆变站自带的散热加上贴着它的散热器。
pub fn station_heat(coolers: impl IntoIterator<Item = (Cooler, bool)>) -> usize {
    crate::cooling::heat_capacity(coolers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crowded_station_gives_less_until_cooled() {
        assert_eq!(central_bonus(16, station_heat([])), CENTRAL_BONUS);
        assert_eq!(central_bonus(32, station_heat([])), CENTRAL_BONUS / 2);
        assert_eq!(
            central_bonus(32, station_heat([(Cooler::Water, true)])),
            CENTRAL_BONUS
        );
        assert!(central_bonus(16, station_heat([])) > STRING_BONUS);
    }
}
