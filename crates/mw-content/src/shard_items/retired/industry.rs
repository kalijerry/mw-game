/// 机壳和驱动件用 casing、drive 系列，控制板从一档开始。结构搭建直接读模板，
/// 锉刀和探测器只有设计参数，世界黏土用 clay。保留分片供规则库查询。
pub(super) const INDUSTRY: &[&str] = &[
    "file",
    "prospector_t1",
    "prospector_t2",
    "prospector_t3",
    "control_board_t0",
    "ore_clay",
    "blueprint_blank",
    "blueprint_smelter",
    "blueprint_forming",
    "blueprint_foundry",
    "blueprint_ore_complex",
    "blueprint_chem",
    "blueprint_tower",
    "blueprint_assembly_line",
    "blueprint_server_room",
    "blueprint_culture",
    "blueprint_compartment_tank",
    "blueprint_beam",
    "machine_hull_t0",
    "machine_hull_t1",
    "machine_hull_t2",
    "machine_hull_t3",
    "machine_hull_t4",
    "machine_hull_t5",
    "machine_hull_t6",
    "machine_hull_t7",
    "drive_unit_t0",
    "drive_unit_t1",
    "drive_unit_t2",
    "drive_unit_t3",
    "drive_unit_t4",
    "drive_unit_t5",
    "drive_unit_t6",
    "drive_unit_t7",
];

/// 旧物品键只在有同档替代件时解析，不把零档升为一档。
pub(in crate::shard_items) fn legacy_aliases(
    catalog: &mut mw_items::Catalog,
    known: &impl Fn(&str) -> bool,
) {
    for tier in 1..=7 {
        for (old, new) in [("machine_hull", "casing"), ("drive_unit", "drive")] {
            let target = format!("{new}_t{tier}");
            if known(&target) {
                catalog.alias(&format!("{old}_t{tier}"), &target);
            }
        }
    }
    if known("clay") {
        catalog.alias("ore_clay", "clay");
    }
}
