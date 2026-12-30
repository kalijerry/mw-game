//! 燃料燃烧类别、静态热值表及毫热换算。

/// 燃料的燃烧形态分类。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Burn {
    /// 固体燃料，按件计。
    Solid,
    /// 液体燃料，按毫升计。
    Liquid,
    /// 气体燃料，按毫升计。
    Gas,
}

/// 单种燃料的静态属性。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fuel {
    /// 不含命名空间前缀的燃料标识。
    pub id: &'static str,
    /// 燃烧形态分类。
    pub burn: Burn,
    /// 基准热值（固体为每件热值，流体为每 100 毫升热值）。
    pub heat: u64,
}

/// 向设备投入燃料或废料被拒绝的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertError {
    /// 燃料燃烧类别与设备不匹配。
    WrongClass,
    /// 标识不在对应燃料或废料表中。
    NotFuel,
}

use Burn::*;
/// 内置燃料静态热值表（`peat` 数值暂定，待内容表敲定）。
pub const FUELS: &[Fuel] = &[
    Fuel {
        id: "firewood",
        burn: Solid,
        heat: 300,
    },
    Fuel {
        id: "charcoal",
        burn: Solid,
        heat: 800,
    },
    Fuel {
        id: "coal",
        burn: Solid,
        heat: 1_000,
    },
    Fuel {
        id: "coke",
        burn: Solid,
        heat: 1_600,
    },
    Fuel {
        id: "plant_oil",
        burn: Liquid,
        heat: 200,
    },
    Fuel {
        id: "light_oil",
        burn: Liquid,
        heat: 600,
    },
    Fuel {
        id: "refined_fuel",
        burn: Liquid,
        heat: 1_800,
    },
    Fuel {
        id: "fuel_gas",
        burn: Gas,
        heat: 300,
    },
    Fuel {
        id: "high_energy_fuel",
        burn: Liquid,
        heat: 4_000,
    },
    // Provisional until the content table fixes peat's value.
    Fuel {
        id: "peat",
        burn: Solid,
        heat: 500,
    },
];

/// 按燃料标识（可带 `base:` 前缀）查询燃料定义。
pub fn heat_of(id: &str) -> Option<&'static Fuel> {
    FUELS
        .iter()
        .find(|f| f.id == id.strip_prefix("base:").unwrap_or(id))
}
/// 计算 `n` 份数量（固体为件，流体为毫升）对应的毫热值，饱和防溢出。
pub fn milli_heat(f: &Fuel, n: u64) -> u64 {
    let scale = if f.burn == Solid { 1000 } else { 10 };
    f.heat.saturating_mul(scale).saturating_mul(n)
}
