//! 旧厂换代的工位：比旧工位快或省，但占地不同，各方向另要一种配套组件。数值都是暂定。
//!
//! - 提速：一批时间缩到六成，功率高一半，要集中空压机；
//! - 节电：功率降到六成五，要变频控制柜；
//! - 省料：要计量回收给料器。旧工位有损耗的（铜、水泥）少损耗；主料一比一的只省辅料，不能越做越多。
//!
//! 三个方向的另两项都比旧工位小好一点。

use mw_mod_plant::Module;

use super::Step;

mod list;

pub(super) use list::STATIONS;

const BASE: Step = Step {
    tier: 5,
    trial: true,
    ..Step::EMPTY
};

const HEATED: Step = Step {
    modules: &[Module::Control, Module::Power],
    ..BASE
};

const FAST: Step = Step {
    modules: &[
        Module::Control,
        Module::Power,
        Module::Stage("retrofit_air_station"),
    ],
    ..BASE
};

const SAVER: Step = Step {
    modules: &[
        Module::Control,
        Module::Power,
        Module::Stage("retrofit_vfd_cabinet"),
    ],
    ..BASE
};

const LEAN: Step = Step {
    modules: &[
        Module::Control,
        Module::Power,
        Module::Stage("retrofit_feeder"),
    ],
    ..BASE
};

/// 余热回收的铸机和冷却机：产量和功率比旧的略费电，冷却水烧成蒸汽从出液口送出，
/// 用普通流体管就能接进管廊进口站。蒸汽送不走，这台就停。
const HEAT: [(&str, Step); 4] = [
    (
        "steel",
        Step {
            block: "retrofit_heat_steel",
            fluids_in: &[("molten_steel", 300), ("water", 300)],
            outputs: &[("ingot_steel", 3)],
            fluids_out: &[("steam", 300)],
            ms: 4_000,
            power: 45,
            ..HEATED
        },
    ),
    (
        "copper",
        Step {
            block: "retrofit_heat_copper",
            modules: &[Module::Control, Module::Power, Module::Loader],
            inputs: &[("copper_cathode", 12)],
            fluids_in: &[("water", 300)],
            outputs: &[("copper_ingot", 12)],
            fluids_out: &[("steam", 300)],
            ms: 8_000,
            power: 90,
            ..BASE
        },
    ),
    (
        "alum",
        Step {
            block: "retrofit_heat_alum",
            fluids_in: &[("molten_aluminum", 400), ("water", 200)],
            outputs: &[("ingot_aluminum", 4)],
            fluids_out: &[("steam", 200)],
            ms: 4_000,
            power: 45,
            ..HEATED
        },
    ),
    (
        "cement",
        Step {
            block: "retrofit_heat_cement",
            inputs: &[("clinker_hot", 6)],
            fluids_in: &[("water", 200)],
            outputs: &[("clinker", 6)],
            fluids_out: &[("steam", 200)],
            ms: 8_000,
            power: 25,
            ..HEATED
        },
    ),
];

/// 厂 `name` 的换代工序。
pub(super) fn steps(name: &'static str) -> impl Iterator<Item = &'static Step> {
    let all = STATIONS.iter().filter(move |(plant, _)| *plant == name);
    let heat = HEAT.iter().filter(move |(plant, _)| *plant == name);
    all.chain(heat).map(|(_, step)| step)
}
