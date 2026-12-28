//! 空岛版里程碑：从一棵树起步，经刷石机、磨坊和筛子到第一次自动下单。

use crate::goals::Goal;
use crate::goals_light::LIGHT_GOALS;
use std::sync::LazyLock;

/// 从这一步起和轻量版一样。
const SHARED_FROM: &str = "齿轮和连杆";

const fn goal(
    era: &'static str,
    name: &'static str,
    items: &'static [(&'static str, u32)],
    minutes: u32,
) -> Goal {
    Goal {
        era,
        name,
        items,
        minutes,
    }
}

/// 起步一段。后面接轻量版从“齿轮和连杆”起的里程碑。
pub const SKY_START: &[Goal] = &[
    goal("起步", "工作台", &[("workbench", 1)], 10),
    goal("起步", "刷石机", &[("cobble_maker", 1)], 15),
    goal("起步", "圆石", &[("cobble", 32)], 15),
    goal(
        "起步",
        "熔炉和石镐",
        &[("furnace", 1), ("stone_pick", 1)],
        15,
    ),
    goal(
        "筛矿",
        "磨坊和砾石",
        &[("grain_mill", 1), ("gravel", 16)],
        20,
    ),
    goal("筛矿", "筛子和铜矿", &[("sieve", 1), ("copper_ore", 8)], 30),
    goal("青铜", "铜锭", &[("copper_ingot", 8)], 30),
    goal("铁器", "铁锭", &[("iron_ingot", 32)], 40),
];

/// 全部里程碑。
pub fn sky_goals() -> &'static [Goal] {
    static ALL: LazyLock<Vec<Goal>> = LazyLock::new(|| {
        let rest = LIGHT_GOALS.iter().skip_while(|g| g.name != SHARED_FROM);
        SKY_START.iter().chain(rest).copied().collect()
    });
    &ALL
}
