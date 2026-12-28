//! 轻量版开局里程碑：空手到第一次自动下单。目标是三个游戏小时内做完。

use crate::goals::Goal;

/// 最后一步的名字：不按手里拿到什么判定，按任务书记下 `vault:order_done` 判定。
pub const LIGHT_ORDER_GOAL: &str = "第一次自动下单";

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

/// 全部里程碑。件数照第一章主线任务的持有条件给，订单任务的全部前置都要覆盖到。
pub const LIGHT_GOALS: &[Goal] = &[
    goal("石器", "工作台", &[("workbench", 1)], 10),
    goal("石器", "石镐", &[("stone_pick", 1)], 15),
    goal("石器", "熔炉", &[("furnace", 1)], 10),
    goal("青铜", "铜锭", &[("copper_ingot", 8)], 30),
    goal("青铜", "铜镐", &[("copper_pick", 1)], 15),
    goal("铁器", "铁锭", &[("iron_ingot", 32)], 40),
    goal("铁器", "铁镐", &[("iron_pick", 1)], 20),
    goal("铁器", "齿轮和连杆", &[("gear", 4), ("linkage", 2)], 30),
    goal("铁器", "风机", &[("wind_hub", 1)], 20),
    goal("铁器", "粉碎机", &[("crusher", 1)], 30),
    goal("铁器", "铁粉", &[("iron_dust", 32)], 30),
    goal("蒸汽", "压板机", &[("press", 1)], 30),
    goal("蒸汽", "铁板和铜线", &[("iron_plate", 8), ("wire", 16)], 30),
    goal("电气", "发电机", &[("generator", 1)], 40),
    goal("电气", "电路板", &[("circuit", 4)], 30),
    goal("电气", "组装机", &[("assembler", 1)], 30),
    goal(
        "库网",
        "沙子和硅片",
        &[("sand", 32), ("vault_silicon", 8)],
        30,
    ),
    goal(
        "库网",
        "共振晶",
        &[("vault_resonite", 12), ("vault_resonite_charged", 8)],
        40,
    ),
    goal("库网", "压印机", &[("vault_stamper", 1)], 30),
    goal(
        "库网",
        "处理器",
        &[
            ("vault_proc_path", 2),
            ("vault_proc_count", 2),
            ("vault_proc_orch", 1),
        ],
        60,
    ),
    goal(
        "库网",
        "控制核和盘架",
        &[
            ("vault_hub_core", 1),
            ("vault_rack", 1),
            ("vault_disk_1", 1),
        ],
        40,
    ),
    goal("库网", "合成终端", &[("vault_term_craft", 1)], 30),
    goal(
        "库网",
        "制卡终端",
        &[("vault_term_card", 1), ("vault_rcard_blank", 4)],
        60,
    ),
    goal(
        "库网",
        "装配机和供料口",
        &[
            ("vault_assembler", 1),
            ("vault_port_feed", 1),
            ("vault_term_feed", 1),
            ("vault_proc_core_t1", 1),
        ],
        60,
    ),
    goal("库网", "供料终端", &[("vault_term_feed", 1)], 30),
    goal("库网", LIGHT_ORDER_GOAL, &[], 30),
];

#[cfg(test)]
mod tests;
