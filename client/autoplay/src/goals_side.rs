//! 支线量时用的里程碑表（`mw-autoplay --mode side`，#4881）：每条支线两样代表产物。
//!
//! 第一项是统一备料，配 `--from 里程碑 --until 里程碑` 发下备料后单独量这一样；
//! 量到的是“有了铁器时代库存以后做出第一件”的用时，不含前面的时代。

use crate::goals::Goal;

const fn goal(
    era: &'static str,
    name: &'static str,
    items: &'static [(&'static str, u32)],
) -> Goal {
    Goal {
        era,
        name,
        items,
        minutes: 90,
    }
}

/// 支线量时表。
pub const SIDE_GOALS: &[Goal] = &[
    goal(
        "备料",
        "铁器库存",
        &[
            ("workbench", 1),
            ("furnace", 1),
            ("iron_pick", 1),
            ("bucket", 1),
            ("assembler", 1),
            ("wind_hub", 1),
            ("crusher", 1),
            ("cable_t1", 8),
            ("iron_ingot", 32),
            ("iron_plate", 16),
            ("gear", 16),
            ("copper_ingot", 16),
            ("coal", 32),
            ("log", 32),
        ],
    ),
    goal("矿物处理与副产", "锌粉", &[("powder_zinc", 1)]),
    goal("矿物处理与副产", "三档浮选槽", &[("flotation_t3", 1)]),
    goal("化工材料", "烧碱", &[("lye", 1)]),
    goal("化工材料", "二档电解机", &[("electrolyzer_t2", 1)]),
    goal("电力", "水轮", &[("waterwheel_t1", 1)]),
    goal("电力", "二级发电机", &[("generator_t2", 1)]),
    goal("物流与库网", "路由终端件", &[("route_mod_terminus", 1)]),
    goal("物流与库网", "展示箱", &[("chest_display", 1)]),
    goal("工具与装备", "背架", &[("frame_pack", 1)]),
    goal("工具与装备", "头盔", &[("armor_head", 1)]),
    goal("魔法", "仪式祭坛", &[("ritual_altar", 1)]),
    goal("魔法", "照明杖芯", &[("wand_focus_light", 1)]),
    goal("农牧与厨房", "织布机", &[("loom", 1)]),
    goal("农牧与厨房", "平底锅", &[("cookware_pan", 1)]),
    goal("蜜蜂与基因", "蜂箱循环模块", &[("apiary_module_loop", 1)]),
    goal("蜜蜂与基因", "一档离心机", &[("centrifuge_t1", 1)]),
    goal("探险与维度", "水晶靴", &[("crystal_boots", 1)]),
    goal("探险与维度", "炸药", &[("tnt", 1)]),
    goal("建筑与载具", "混凝土", &[("concrete", 1)]),
    goal("建筑与载具", "装货口", &[("dock_in", 1)]),
];
