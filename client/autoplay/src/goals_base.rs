//! 纯底座四幕主线里程碑表（零可选玩法包，供 `mw-autoplay --mode base` 依次推进）。

/// 一个底座四幕主线里程碑。
#[derive(Clone, Copy, Debug)]
pub struct BaseGoal {
    /// 所属幕名（第一幕..第四幕）。
    pub era: &'static str,
    /// 里程碑名（与 `--until` / `--need` 对齐）。
    pub name: &'static str,
    /// 该步允许的游戏时间上限（分钟）。
    pub minutes: u32,
}

const fn step(era: &'static str, name: &'static str, minutes: u32) -> BaseGoal {
    BaseGoal { era, name, minutes }
}

/// 纯底座四幕主线全流程里程碑（直到 `通关`）。
pub const BASE_GOALS: &[BaseGoal] = &[
    step("第一幕", "基础生存工具", 45),
    step("第一幕", "深晶采掘", 60),
    step("第一幕", "裂隙岩采集", 45),
    step("第二幕", "搭建并点燃裂隙门", 20),
    step("第二幕", "进入炽隙维度", 10),
    step("第二幕", "击败炽隙守卫", 45),
    step("第三幕", "定位终境圣所", 20),
    step("第三幕", "点亮圣所门座", 75),
    step("第四幕", "进入终境虚空圣所", 10),
    step("第四幕", "破除护盾晶柱", 25),
    step("第四幕", "击败界核守卫", 25),
    step("第四幕", "通关", 15),
];
