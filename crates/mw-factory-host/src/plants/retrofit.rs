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

/// 厂 `name` 的换代工序。
pub(super) fn steps(name: &'static str) -> impl Iterator<Item = &'static Step> {
    let all = STATIONS.iter().filter(move |(plant, _)| *plant == name);
    all.map(|(_, step)| step)
}
