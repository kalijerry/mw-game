//! 动力服的供电与插槽规则。部件沿用工装的逐件安装和存档。

/// 可接改装件的动力服胸甲。
pub const SUIT: &str = "suit_shield_chest_t4";
/// 供电槽。
pub const BATTERY: &str = "suit_battery_t3";
/// 采掘槽。
pub const DRILL: &str = "suit_drill_t3";
/// 急救槽。
pub const MEDKIT: &str = "suit_medkit_t4";

/// 必须先接电池，再装执行部件。每类只有一个槽。
pub fn accepts(installed: &[&str], part: &str) -> bool {
    !installed.contains(&part)
        && (part == BATTERY || (matches!(part, DRILL | MEDKIT) && installed.contains(&BATTERY)))
}
