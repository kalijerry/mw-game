//! 跨存档与内容清单的流体名只在这里归一。

/// 原油流体标准名。
pub const CRUDE: &str = "crude_oil";
/// 轻质气体流体标准名。
pub const GAS: &str = "light_gas";
/// 水流体标准名。
pub const WATER: &str = "water";
/// 卤水流体标准名。
pub const BRINE: &str = "fluid_brine";
/// 地热流体标准名。
pub const GEOTHERMAL: &str = "fluid_geothermal";
/// 近外域稀有气体流体标准名。
pub const NEAR: &str = "fluid_noble_near";
/// 远外域稀有气体流体标准名。
pub const FAR: &str = "fluid_noble_far";
/// 深外域稀有气体流体标准名。
pub const DEEP: &str = "fluid_noble_deep";

/// 去掉可选 `base:` 前缀，并将旧流体键名归一为标准名；其余原样返回。
pub fn canonical(id: &str) -> &str {
    match id.strip_prefix("base:").unwrap_or(id) {
        "fluid_crude" => CRUDE,
        "fluid_gas" => GAS,
        "fluid_water" => WATER,
        other => other,
    }
}

pub(crate) fn rate(id: &str) -> Option<(u32, u32)> {
    Some(match id {
        CRUDE | GEOTHERMAL => (400, 1200),
        GAS => (600, 1600),
        WATER => (800, 2000),
        BRINE => (500, 1400),
        NEAR | FAR | DEEP => (200, 800),
        _ => return None,
    })
}
