//! 冷却器的暂定参数（待平衡，暂定值）。每块热锭的耗时与冷却液量取自分片
//! `industry-structures-1` 的冷却器条目（5000 毫秒、30 毫升），这里不重复。

/// 冷却一块热锭期间的功率，单位每秒（待平衡）。
pub const POWER_PER_S: u64 = 8;
/// 冷却液输入罐与暖水输出罐的容量，毫升（待平衡）；与 `shell_machines.json` 的罐容一致。
pub const TANK_ML: u32 = 2000;
/// 冷却器配方编号起点，避开物品配方与流体配方的编号段。
pub const RECIPE_BASE: u32 = 200_000;

/// 第 `tier` 档（2 至 4）冷却器同时冷却的热锭块数，即机器的工位数（待平衡）：二档 1、三档 2、四档 4。
/// 与 `shell_machines.json` 里三档冷却器的 `slots` 一致。
pub const fn parallel(tier: u8) -> u32 {
    match tier {
        3 => 2,
        4 => 4,
        _ => 1,
    }
}
