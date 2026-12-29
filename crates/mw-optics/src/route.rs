//! 光学高阶电路路线的环境与效率特征元数据（由本库光路规则常量直接导出）。

use crate::{Band, MAX_OPTICS, MIN_QUALITY, MISMATCH, RANGE, SHAKE, SHAKE_REACH};

/// 光学高阶电路路线的特征画像。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpticalRouteProfile {
    /// 单束光路总射程上限（格）。
    pub beam_range: u32,
    /// 单条光路最多经过的光学镜件数。
    pub max_optics: usize,
    /// 振源影响水平半径（格）。
    pub vibration_reach: u64,
    /// 单件受振扣除的精度点数。
    pub vibration_penalty: u32,
    /// 波段不匹配扣除的精度点数。
    pub band_mismatch_penalty: u32,
    /// 允许开工的最低精度点数。
    pub min_quality: u32,
    /// 气体激光工位相对耗电百分比。
    pub gas_power_pct: u64,
    /// 晶体激光工位相对耗电百分比。
    pub crystal_power_pct: u64,
    /// 半导体激光工位相对耗电百分比。
    pub diode_power_pct: u64,
}

/// 返回与当前光路规则严格一致的光学路线特征画像。
pub const fn route_profile() -> OpticalRouteProfile {
    OpticalRouteProfile {
        beam_range: RANGE,
        max_optics: MAX_OPTICS,
        vibration_reach: SHAKE_REACH,
        vibration_penalty: SHAKE,
        band_mismatch_penalty: MISMATCH,
        min_quality: MIN_QUALITY,
        gas_power_pct: Band::Gas.power_pct(),
        crystal_power_pct: Band::Crystal.power_pct(),
        diode_power_pct: Band::Diode.power_pct(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optical_route_profile_matches_rules() {
        let profile = route_profile();
        assert_eq!(profile.beam_range, RANGE);
        assert_eq!(profile.max_optics, MAX_OPTICS);
        assert_eq!(profile.vibration_reach, SHAKE_REACH);
        assert_eq!(profile.vibration_penalty, SHAKE);
        assert_eq!(profile.band_mismatch_penalty, MISMATCH);
        assert_eq!(profile.min_quality, MIN_QUALITY);
        assert!(profile.gas_power_pct > profile.crystal_power_pct);
        assert!(profile.crystal_power_pct > profile.diode_power_pct);
    }
}
