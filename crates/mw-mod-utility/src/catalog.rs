//! 方块清单、流体归类、用能折算和任务计数名（数值暂定，待平衡）。

use mw_utility_net::{Bore, Class, Pipe, Wrap};

/// 一种方块做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// 一格管廊。
    Pipe(Pipe),
    /// 进口站。
    Inlet,
    /// 出口站。
    Outlet,
    /// 气柜。
    Holder,
}

const fn pipe(bore: Bore, wrap: Wrap) -> Part {
    Part::Pipe(Pipe { bore, wrap })
}

/// 方块名（不带 `base:`）和它做什么。
pub const CATALOG: [(&str, Part); 7] = [
    ("park_pipe", pipe(Bore::Small, Wrap::Bare)),
    ("park_pipe_lagged", pipe(Bore::Small, Wrap::Lagged)),
    ("park_main", pipe(Bore::Large, Wrap::Bare)),
    ("park_main_lagged", pipe(Bore::Large, Wrap::Lagged)),
    ("park_inlet", Part::Inlet),
    ("park_outlet", Part::Outlet),
    ("gas_holder", Part::Holder),
];

/// 气体类流体。
const GASES: [&str; 14] = [
    "coal_gas",
    "clean_coal_gas",
    "top_gas",
    "converter_gas",
    "hydrogen",
    "nitrogen",
    "oxygen",
    "argon",
    "light_gas",
    "biogas",
    "shifted_gas",
    "syngas",
    "cracked_gas",
    "exhaust_gas",
];

/// 管廊送得了的流体归哪类；送不了的是 `None`。
pub fn class_of(fluid: &str) -> Option<Class> {
    match fluid {
        "hp_steam" => Some(Class::HighSteam),
        "steam" => Some(Class::Steam),
        "hot_water" | "soft_water" => Some(Class::HotWater),
        "compressed_air" => Some(Class::Air),
        gas => GASES.contains(&gas).then_some(Class::Gas),
    }
}

/// 每 1000 毫升折多少能量，用能账把各种流体换成煤时用；没列的不折。
pub fn coal_value(fluid: &str) -> u64 {
    match fluid {
        "hp_steam" => 400,
        "steam" => 250,
        "hot_water" => 60,
        "soft_water" => 20,
        "coal_gas" | "clean_coal_gas" | "light_gas" | "hydrogen" => 1_800,
        "biogas" | "converter_gas" | "syngas" => 900,
        "top_gas" => 300,
        "compressed_air" => 50,
        _ => 0,
    }
}

/// 任务书认的计数名，[`crate::UtilitySite::take_milestones`] 报的每一项前面加 `park:`。
pub const SIGNALS: [&str; 10] = [
    "park:high_steam",
    "park:steam",
    "park:hot_water",
    "park:gas",
    "park:air",
    "park:holder_half",
    "park:vented",
    "park:priority",
    "park:coal_64",
    "park:coal_512",
];
