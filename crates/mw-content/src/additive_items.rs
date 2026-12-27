//! 增材制造厂的设备、中间料和用法（数量全部暂定）。工序归厂房那一侧。
//!
//! 金属先在惰性气体里雾化成粉，筛成细粉和粗粉；打印坯经热等静压闭合孔洞，再做断层扫描。
//! 整体叶轮和装配叶轮性能一样，区别在磨坏以后：装配的换叶片，整体的只能回炉。

use crate::whole_machines::{parts_t6, Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 30] = [
    (
        "plant_terminal_additive",
        "增材车间终端",
        &parts_t6(16, 4, 4),
    ),
    ("am_atomizer_ti", "钛气雾化塔", &parts_t6(64, 8, 6)),
    ("am_atomizer_ni", "镍合金气雾化塔", &parts_t6(64, 8, 6)),
    ("am_atomizer_al", "铝气雾化塔", &parts_t6(48, 8, 4)),
    ("am_sieve_ti", "钛粉筛分机", &parts_t6(24, 8, 2)),
    ("am_sieve_ni", "镍粉筛分机", &parts_t6(24, 8, 2)),
    ("am_sieve_al", "铝粉筛分机", &parts_t6(24, 8, 2)),
    ("am_recover_ni", "镍旧粉回收筛", &parts_t6(24, 8, 2)),
    ("am_recover_ti", "钛旧粉回收筛", &parts_t6(24, 8, 2)),
    ("am_blender_ni", "新旧粉掺混机", &parts_t6(16, 12, 2)),
    ("am_print_blade", "叶片打印机", &parts_t6(48, 16, 6)),
    (
        "am_print_blade_aged",
        "掺旧粉叶片打印机",
        &parts_t6(48, 16, 6),
    ),
    ("am_print_injector", "喷注器打印机", &parts_t6(48, 16, 6)),
    (
        "am_print_exchanger",
        "换热器细粉打印机",
        &parts_t6(48, 16, 6),
    ),
    (
        "am_print_exchanger_fast",
        "换热器粗粉打印机",
        &parts_t6(56, 16, 4),
    ),
    ("am_print_shell", "关节壳细粉打印机", &parts_t6(48, 16, 6)),
    (
        "am_print_shell_fast",
        "关节壳粗粉打印机",
        &parts_t6(56, 16, 4),
    ),
    ("am_print_gear", "补件打印机", &parts_t6(32, 12, 4)),
    ("am_hip_blade", "叶片热等静压炉", &parts_t6(64, 8, 4)),
    ("am_hip_injector", "喷注器热等静压炉", &parts_t6(64, 8, 4)),
    ("am_hip_exchanger", "换热器热等静压炉", &parts_t6(64, 8, 4)),
    ("am_hip_shell", "关节壳热等静压炉", &parts_t6(64, 8, 4)),
    ("am_scan_blade", "叶片断层扫描台", &parts_t6(32, 8, 8)),
    ("am_scan_injector", "喷注器断层扫描台", &parts_t6(32, 8, 8)),
    ("am_scan_exchanger", "换热器断层扫描台", &parts_t6(32, 8, 8)),
    ("am_scan_shell", "关节壳断层扫描台", &parts_t6(32, 8, 8)),
    ("am_inert_station", "惰性气体手套箱", &parts_t6(16, 2, 2)),
    ("am_print_blisk", "整体叶轮打印机", &parts_t6(64, 16, 6)),
    ("am_hip_blisk", "叶轮热等静压炉", &parts_t6(64, 8, 4)),
    ("am_scan_blisk", "叶轮断层扫描台", &parts_t6(32, 8, 8)),
];

/// 厂内流转的料和成品。
const GOODS: [Good; 28] = [
    ("am_raw_ti", "钛雾化粉", 0x9a_a0_a6),
    ("am_raw_ni", "镍合金雾化粉", 0x8e_93_86),
    ("am_raw_al", "铝雾化粉", 0xc8_ce_d4),
    ("am_fine_ti", "钛细粉", 0xb0_b6_bc),
    ("am_fine_ni", "镍合金细粉", 0xa2_a8_98),
    ("am_fine_al", "铝细粉", 0xdc_e0_e6),
    ("am_coarse_ti", "钛粗粉", 0x80_86_8c),
    ("am_coarse_ni", "镍合金粗粉", 0x74_78_6c),
    ("am_coarse_al", "铝粗粉", 0xac_b2_b8),
    ("am_used_ti", "用过的钛粉", 0x6c_70_78),
    ("am_used_ni", "用过的镍合金粉", 0x60_62_58),
    ("am_aged_ni", "掺旧镍合金粉", 0x70_70_60),
    ("am_green_blade", "叶片打印坯", 0x8a_86_74),
    ("am_green_injector", "喷注器打印坯", 0x8a_80_6c),
    ("am_green_exchanger", "换热器打印坯", 0xb4_b8_bc),
    ("am_green_shell", "关节壳打印坯", 0x94_98_a0),
    ("am_dense_blade", "致密叶片坯", 0xa4_a0_90),
    ("am_dense_injector", "致密喷注器坯", 0xa4_98_84),
    ("am_dense_exchanger", "致密换热器坯", 0xcc_d0_d6),
    ("am_dense_shell", "致密关节壳坯", 0xac_b0_b8),
    ("am_injector", "打印喷注器", 0xc8_b4_8c),
    ("am_exchanger", "微通道换热芯", 0xd4_dc_e4),
    ("am_joint_shell", "一体化关节壳", 0xb8_bc_c4),
    ("am_green_blisk", "叶轮打印坯", 0x84_80_70),
    ("am_dense_blisk", "致密叶轮坯", 0x9c_98_8a),
    ("turbine_rotor_blisk", "整体高温合金叶轮", 0xd8_d0_bc),
    (
        "turbine_rotor_superalloy_worn",
        "磨损的高温合金叶轮",
        0x8a_84_74,
    ),
    ("turbine_rotor_blisk_worn", "磨损的整体叶轮", 0x7a_74_68),
];

/// 装配机里的做法：打印件把几个零件合成一件。原来的做法都不变。
const USES: [Use; 5] = [
    // 喷注器的几十条流道一次打出来，发动机少用一半钛板和铜板。
    (
        "engine_printed",
        ("rocket_engine_raw", 1),
        &[
            ("am_injector", 1),
            ("plate_titanium", 4),
            ("copper_plate", 4),
            ("ic_g3", 1),
        ],
    ),
    (
        "heat_exchanger_printed",
        ("fission_heat_exchanger", 4),
        &[("am_exchanger", 2), ("plate_steel", 2)],
    ),
    // 壳体自带减速齿圈，关节不再单装减速器。
    (
        "joint_printed",
        ("joint_module", 4),
        &[
            ("am_joint_shell", 4),
            ("servo_motor", 4),
            ("control_board_t5", 1),
        ],
    ),
    // 装配叶轮磨坏的只是叶片，换两片就能接着用。
    (
        "rotor_rebladed",
        ("turbine_rotor_superalloy", 1),
        &[("turbine_rotor_superalloy_worn", 1), ("turbine_blade", 2)],
    ),
    // 整体叶轮换不了叶片，只能拆了回炉。
    (
        "blisk_remelted",
        ("superalloy_ingot", 4),
        &[("turbine_rotor_blisk_worn", 1)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
