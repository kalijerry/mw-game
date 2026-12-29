//! 生物培育高阶电路路线的环境与效率特征元数据（由本库供养回路常量直接导出）。

use crate::{
    DATA_REACH, LOOPS_PER_SWITCH, LOOP_BONUS_SIZE, LOOP_BONUS_UNITS, SLOTS_PER_RACK, UNITS_PER_RACK,
};

/// 生物培育高阶电路路线的特征画像。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BioRouteProfile {
    /// 单台机架基础算力份数。
    pub base_units_per_rack: u32,
    /// 大回路加成后单台机架算力份数。
    pub boosted_units_per_rack: u32,
    /// 单台机架提供的订单调度路数。
    pub slots_per_rack: u32,
    /// 触发循环液加成的最小回路机架数。
    pub loop_bonus_size: usize,
    /// 数据线最大连接距离（三轴曼哈顿距离）。
    pub data_reach: u64,
    /// 单台汇聚交换机柜可带动的回路数。
    pub loops_per_switch: usize,
}

/// 返回与当前供养回路规则严格一致的生物培育路线特征画像。
pub const fn route_profile() -> BioRouteProfile {
    BioRouteProfile {
        base_units_per_rack: UNITS_PER_RACK,
        boosted_units_per_rack: UNITS_PER_RACK + LOOP_BONUS_UNITS,
        slots_per_rack: SLOTS_PER_RACK,
        loop_bonus_size: LOOP_BONUS_SIZE,
        data_reach: DATA_REACH,
        loops_per_switch: LOOPS_PER_SWITCH,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bio_route_profile_matches_rules() {
        let profile = route_profile();
        assert_eq!(profile.base_units_per_rack, UNITS_PER_RACK);
        assert_eq!(
            profile.boosted_units_per_rack,
            UNITS_PER_RACK + LOOP_BONUS_UNITS
        );
        assert_eq!(profile.slots_per_rack, SLOTS_PER_RACK);
        assert_eq!(profile.loop_bonus_size, LOOP_BONUS_SIZE);
        assert_eq!(profile.data_reach, DATA_REACH);
        assert_eq!(profile.loops_per_switch, LOOPS_PER_SWITCH);
    }
}
