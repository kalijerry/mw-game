//! 复合材料厂的设备、中间料和用法（数量全部暂定）。工序归厂房那一侧。
//!
//! 单向铺层省料省时，只能做受长向力的梁；多向铺层费料，做各向受力的板。
//! 梁不能掉头：它的工位要排在一条直线上，由厂房规则管。

use crate::whole_machines::{parts_t6, Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 18] = [
    (
        "plant_terminal_composite",
        "复合材料厂终端",
        &parts_t6(16, 4, 4),
    ),
    ("comp_prepreg_t6", "预浸机", &parts_t6(32, 16, 2)),
    ("comp_layup_uni_t6", "单向铺层机", &parts_t6(32, 16, 4)),
    ("comp_layup_quasi_t6", "多向铺层机", &parts_t6(48, 24, 6)),
    ("comp_vacuum_table", "真空袋台", &parts_t6(24, 8, 2)),
    ("comp_autoclave_beam_t6", "长件热压罐", &parts_t6(96, 8, 4)),
    ("comp_autoclave_panel_t6", "板件热压罐", &parts_t6(96, 8, 4)),
    ("comp_autoclave_mixed_t6", "混装热压罐", &parts_t6(80, 8, 4)),
    (
        "comp_pressure_station",
        "热压罐气源站",
        &parts_t6(32, 16, 2),
    ),
    ("comp_trim_beam_t6", "长梁脱模台", &parts_t6(32, 16, 2)),
    ("comp_trim_panel_t6", "板件脱模台", &parts_t6(32, 16, 2)),
    ("comp_ndt_beam_t6", "长梁超声检测架", &parts_t6(24, 8, 6)),
    ("comp_ndt_panel_t6", "板件超声水槽", &parts_t6(24, 8, 6)),
    ("comp_repair_t6", "复合材料修补台", &parts_t6(16, 8, 4)),
    ("comp_chopper_t6", "短纤粉碎机", &parts_t6(16, 24, 1)),
    ("comp_wing_bond_t6", "机翼胶接架", &parts_t6(48, 16, 2)),
    ("comp_blade_bond_t6", "桨叶胶接模", &parts_t6(32, 8, 2)),
    ("comp_tank_bond_t6", "贮箱胶接工装", &parts_t6(64, 16, 4)),
];

/// 厂内流转的料和成品。
const GOODS: [Good; 12] = [
    ("prepreg", "碳纤维预浸料", 0x30_34_30),
    ("bagged_beam", "装袋梁坯", 0xb8_a0_50),
    ("bagged_panel", "装袋板坯", 0xc0_a8_60),
    ("cured_beam", "固化梁坯", 0x2a_2c_30),
    ("cured_panel", "固化板坯", 0x34_36_3a),
    ("trimmed_beam", "待检梁", 0x3c_40_48),
    ("trimmed_panel", "待检板", 0x46_4a_52),
    ("composite_beam", "复合材料承力梁", 0x20_28_38),
    ("composite_panel", "复合材料蒙皮板", 0x28_30_40),
    ("flawed_laminate", "带缺陷层压件", 0x70_50_40),
    ("composite_offcut", "复合材料边角料", 0x58_58_50),
    ("chopped_fiber", "磨碎短纤", 0x48_4c_48),
];

/// 装配机里的做法：长丝顶替碳纤维束，短纤做电路板基材的填料。
const USES: [Use; 2] = [
    (
        "prepreg_filament",
        ("prepreg", 8),
        &[("nanotube_filament", 1), ("epoxy_resin", 2)],
    ),
    (
        "board_short_fiber",
        ("glass_fiber_sheet", 2),
        &[("chopped_fiber", 4), ("epoxy_resin", 1)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
