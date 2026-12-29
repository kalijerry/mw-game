//! 工业主线全 8 时代（石器 → 超越）自动试玩里程碑表，直至跃迁门终局通关。

use crate::goals::Goal;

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

/// 工业主线终局通关里程碑名。
pub const FACTORY_ENDGAME_GOAL: &str = "终局通关";
/// 工业主线时代 6 触发信息时代库网自动下单的里程碑名。
pub const FACTORY_VAULT_ORDER_GOAL: &str = "库网下单";
/// 工业主线时代 7 触发远外域远行调度的里程碑名。
pub const FACTORY_FAR_VOYAGE_GOAL: &str = "钨板";
/// 工业主线时代 7-8 涉及的终局配套工位。
pub const FACTORY_ERA7_STATIONS: &[&str] = &[
    "particle_collector",
    "star_forge_core_controller",
    "catalyst_forge_controller",
];
/// 工业主线时代总数。
pub const FACTORY_ERA_COUNT: usize = 8;

/// 判断当前里程碑是否需要执行信息时代库网自动下单流程。
pub fn needs_factory_vault_order(era: &str, goal_name: &str) -> bool {
    era == "信息" && goal_name == FACTORY_VAULT_ORDER_GOAL
}

/// 判断当前里程碑是否需要先执行远外域远行调度。
pub fn needs_far_voyage(era: &str, goal_name: &str) -> bool {
    era == "智能" && goal_name == FACTORY_FAR_VOYAGE_GOAL
}

/// 返回指定时代需要接入配套布局检查的终局工位列表。
pub fn era_rig_stations(era: &str) -> &'static [&'static str] {
    match era {
        "智能" | "超越" => FACTORY_ERA7_STATIONS,
        _ => &[],
    }
}

/// 工业/库网/终局主线全 8 时代里程碑（供 `mw-autoplay --mode factory` 使用）。
pub const FACTORY_GOALS: &[Goal] = &[
    // 时代 1：石器
    goal("石器", "工作台", &[("workbench", 1)], 10),
    goal(
        "石器",
        "木镐和木斧",
        &[("wooden_pick", 1), ("wooden_axe", 1)],
        10,
    ),
    goal("石器", "木剑和床", &[("wooden_sword", 1), ("bed", 1)], 15),
    goal("石器", "熔炉", &[("furnace", 1)], 10),
    goal("石器", "火把", &[("torch", 8)], 20),
    // 时代 2：青铜
    goal("青铜", "铜锭", &[("copper_ingot", 3)], 30),
    goal("青铜", "铜镐", &[("copper_pick", 1)], 15),
    goal("青铜", "锡矿", &[("tin_ore", 4)], 40),
    goal("青铜", "青铜工具", &[("bronze_pick", 1)], 30),
    goal("青铜", "青铜锭", &[("ingot_bronze", 8)], 30),
    // 时代 3：铁器
    goal("铁器", "铁锭", &[("iron_ingot", 8)], 40),
    goal("铁器", "铁镐", &[("iron_pick", 1)], 15),
    goal("铁器", "桶和漏斗", &[("bucket", 1), ("hopper", 1)], 20),
    goal("铁器", "风机", &[("wind_hub", 1)], 20),
    goal("铁器", "粉碎机", &[("crusher", 1)], 30),
    goal("铁器", "铁粉", &[("iron_dust", 4)], 30),
    // 时代 4：蒸汽
    goal("蒸汽", "铁板", &[("iron_plate", 4)], 30),
    goal("蒸汽", "组装机", &[("assembler", 1)], 30),
    goal("蒸汽", "合金炉", &[("alloyer_t1", 1)], 60),
    goal("蒸汽", "黄铜锭", &[("ingot_brass", 4)], 60),
    // 时代 5：电气
    goal("电气", "发电机", &[("generator", 1)], 60),
    goal("电气", "一档电缆", &[("cable_t1", 2)], 40),
    goal(
        "电气",
        "熔化机和铸造机",
        &[("melter_t2", 1), ("caster_t2", 1)],
        90,
    ),
    goal("电气", "二级发电机", &[("generator_t2", 1)], 180),
    goal("电气", "二档机壳", &[("casing_t2", 1)], 180),
    goal("电气", "三档机壳", &[("casing_t3", 1)], 180),
    goal("电气", "电解机", &[("electrolyzer_t3", 1)], 180),
    goal("电气", "铝板", &[("plate_aluminum", 4)], 180),
    goal("电气", "电池", &[("battery", 1)], 180),
    goal("电气", "橡胶板", &[("plate_rubber", 4)], 180),
    goal("电气", "真空管", &[("vacuum_tube", 2)], 120),
    // 时代 6：信息（四档库网与控制）
    goal("信息", "四档机壳", &[("casing_t4", 2)], 240),
    goal("信息", "四档控制板", &[("control_board_t4", 2)], 240),
    goal("信息", FACTORY_VAULT_ORDER_GOAL, &[], 120),
    // 时代 7：智能（五档钨材与星际微粒）
    goal("智能", "钨板", &[("plate_tungsten", 4)], 300),
    goal(
        "智能",
        "五档组件",
        &[
            ("casing_t5", 4),
            ("control_board_t5", 2),
            ("drive_t5", 2),
            ("actuator_t5", 2),
        ],
        360,
    ),
    goal("智能", "星际微粒", &[("stellar_particle", 1)], 360),
    // 时代 8：超越（致密核、星核燃料、跃迁门扇区件、核心与点火；首航另需 plate_steel×64、profile_aluminum×32、star_core_fuel×1）
    goal("超越", "致密铁核", &[("dense_core_iron", 1)], 360),
    // 能源段吃 2 份、点火装 10 份。
    goal("超越", "星核燃料", &[("star_core_fuel", 12)], 360),
    goal(
        "超越",
        "七档组件",
        &[
            ("casing_t7", 3),
            ("control_board_t7", 2),
            ("drive_t7", 2),
            ("actuator_t7", 2),
        ],
        360,
    ),
    goal("超越", "星熔合金", &[("stellar_alloy_ingot", 10)], 360),
    // 各大厂的成品。代玩还不会建整座厂，走到这里会停；`--from 跃迁门扇区件` 时直接发下。
    goal(
        "超越",
        "各厂成品",
        &[
            ("plate_steel", 32),
            ("profile_aluminum", 32),
            ("substrate_glass", 16),
            ("copper_busbar", 32),
            ("battery_pack_t2", 4),
            ("ic_g4", 8),
            ("control_board_t5", 8),
            ("display_panel_fine", 4),
            ("server_node", 2),
            ("robot_builder", 1),
            ("robot_carrier", 1),
            ("rocket_carrier", 1),
        ],
        360,
    ),
    goal(
        "超越",
        "跃迁门扇区件",
        &[
            ("warp_sector_bearing_a", 4),
            ("warp_sector_power_a", 4),
            ("warp_sector_control_a", 4),
        ],
        360,
    ),
    goal("超越", "跃迁门核心", &[("warp_gate_core", 1)], 360),
    goal(
        "超越",
        FACTORY_ENDGAME_GOAL,
        &[("warp_gate_core", 1), ("star_core_fuel", 10)],
        180,
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_all_eight_eras_and_ends_with_victory_goal() {
        let mut eras = Vec::new();
        for g in FACTORY_GOALS {
            if eras.last() != Some(&g.era) {
                eras.push(g.era);
            }
        }
        assert_eq!(eras.len(), FACTORY_ERA_COUNT);
        assert_eq!(
            eras,
            vec!["石器", "青铜", "铁器", "蒸汽", "电气", "信息", "智能", "超越"]
        );
        let last = FACTORY_GOALS.last().expect("non-empty goals");
        assert_eq!(last.name, FACTORY_ENDGAME_GOAL);
        assert!(last.items.contains(&("warp_gate_core", 1)));
        assert!(last.items.contains(&("star_core_fuel", 10)));
    }

    #[test]
    fn far_voyage_dispatch_and_endgame_rigs_align() {
        assert!(needs_factory_vault_order("信息", FACTORY_VAULT_ORDER_GOAL));
        assert!(!needs_factory_vault_order("电气", FACTORY_VAULT_ORDER_GOAL));
        assert!(!needs_factory_vault_order("信息", "四档机壳"));
        assert!(FACTORY_GOALS
            .iter()
            .any(|g| g.era == "信息" && g.name == FACTORY_VAULT_ORDER_GOAL));

        assert!(needs_far_voyage("智能", FACTORY_FAR_VOYAGE_GOAL));
        assert!(!needs_far_voyage("石器", "工作台"));
        assert!(!needs_far_voyage("超越", FACTORY_ENDGAME_GOAL));

        assert!(era_rig_stations("石器").is_empty());
        let stations = era_rig_stations("智能");
        assert_eq!(stations, era_rig_stations("超越"));
        for &station in stations {
            assert!(crate::rigs::is_rig_station(station), "{station}");
        }
    }
}
