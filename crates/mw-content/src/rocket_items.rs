//! 火箭厂和发射场的设备、中间料、火箭和推进剂（数量全部暂定）。造箭的工序归厂房那一侧，
//! 发射归 `mw-launch`。
//!
//! 每台设备是一个工位，自己放、自己拆；发射场是四件：发射台、塔架、转运坞、控制台。
//! 火箭飞出去带回星际微粒，去处是终局的燃料和催化剂。

use crate::whole_machines::{parts_t6, parts_t7, Entry, Good, Topic};

/// 编号、名字和配料。
const MACHINES: [Entry; 17] = [
    ("plant_terminal_rocket", "火箭厂终端", &parts_t6(16, 4, 4)),
    ("rk_tank_welder_t6", "贮箱焊接机", &parts_t6(64, 16, 6)),
    ("rk_engine_bench_t6", "发动机装配台", &parts_t6(48, 24, 6)),
    ("rk_test_stand_t6", "发动机试车台", &parts_t6(80, 8, 6)),
    ("rk_stage_line_t6", "箭体对接线", &parts_t6(64, 24, 6)),
    (
        "rk_sounding_bench_t6",
        "探空火箭装配架",
        &parts_t6(32, 12, 4),
    ),
    ("rk_sat_bench_t6", "卫星装配台", &parts_t6(32, 8, 8)),
    ("rk_stack_tower_t6", "垂直总装塔", &parts_t6(160, 32, 12)),
    ("rk_propellant_rack_t6", "推进剂灌装架", &parts_t6(48, 8, 4)),
    (
        "rk_tank_printer_t7",
        "整体贮箱打印机",
        &parts_t7(96, 32, 16),
    ),
    ("rk_booster_line_t7", "助推级装配线", &parts_t7(96, 40, 12)),
    ("rk_refurb_t7", "助推级翻修台", &parts_t7(64, 24, 12)),
    ("rk_stack_tower_t7", "快速总装塔", &parts_t7(200, 48, 20)),
    ("launch_pad_t6", "发射台", &parts_t6(120, 16, 8)),
    ("launch_tower_t6", "发射塔架", &parts_t6(120, 24, 6)),
    ("crawler_dock_t6", "火箭转运坞", &parts_t6(80, 32, 6)),
    ("launch_desk_t6", "发射控制台", &parts_t6(16, 4, 12)),
];

/// 厂内流转的料、推进剂、卫星和三种火箭：编号、名字、颜色。
const GOODS: [Good; 12] = [
    ("rocket_tank", "箭体贮箱", 0xb8_c0_c8),
    ("rocket_tank_printed", "整体贮箱", 0x8c_98_a8),
    ("rocket_engine_raw", "待试发动机", 0x9a_70_50),
    ("rocket_engine", "火箭发动机", 0xc8_84_48),
    ("rocket_stage", "箭体段", 0xe4_e6_e8),
    ("rocket_booster", "可回收助推级", 0xf0_f0_ec),
    ("rocket_booster_used", "返回的助推级", 0x8c_80_74),
    ("collector_satellite", "采集卫星", 0xd8_b0_40),
    ("propellant_can", "推进剂罐", 0x60_b0_d0),
    ("rocket_sounding", "探空火箭", 0xd8_60_40),
    ("rocket_carrier", "运载火箭", 0xec_ec_f0),
    ("rocket_reusable", "可回收火箭", 0x50_60_78),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &[],
};
