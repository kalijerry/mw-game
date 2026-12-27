//! 焊接厂的设备、焊材、焊缝和用法（数量全部暂定）。工序归厂房那一侧。
//!
//! 焊缝按探伤放行分级：普通焊接构件、合格薄板焊件、一级承压焊缝件和合格环焊管段。
//! 高级别的件在装配机里另给一条省料的做法，原来的做法保留。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 按钢板、铜线、管子的件数拼一台设备的配料。
const fn frame(plate: u32, wire: u32, pipe: u32) -> [(&'static str, u32); 3] {
    [
        ("plate_steel", plate),
        ("wire_copper", wire),
        ("pipe", pipe),
    ]
}

/// 编号、名字和配料。
const MACHINES: [Entry; 27] = [
    ("plant_terminal_welding", "焊接厂终端", &frame(16, 16, 0)),
    ("weld_bevel_mill_t4", "坡口铣边机", &frame(32, 16, 4)),
    ("weld_shear_t4", "下料剪板机", &frame(24, 8, 0)),
    ("weld_pipe_beveler_t4", "管口坡口机", &frame(24, 16, 4)),
    ("weld_coater_t4", "焊条压涂机", &frame(16, 8, 4)),
    ("weld_oven_t4", "焊条烘干箱", &frame(16, 16, 0)),
    ("weld_wire_drawer_t4", "焊丝拉拔机", &frame(24, 16, 0)),
    ("weld_flux_mixer_t4", "焊剂配料机", &frame(16, 8, 4)),
    ("weld_co2_t4", "二氧化碳发生器", &frame(16, 4, 16)),
    ("weld_stub_t4", "焊条头回收炉", &frame(24, 8, 4)),
    ("weld_preheat_t4", "预热炉", &frame(32, 24, 4)),
    ("weld_arc_t4", "手工电弧焊台", &frame(8, 16, 0)),
    ("weld_arc_cold_t4", "冷焊工位", &frame(8, 8, 0)),
    ("weld_saw_t4", "埋弧焊机", &frame(48, 32, 8)),
    ("weld_mig_t4", "气保焊台", &frame(16, 24, 8)),
    ("weld_tig_t4", "氩弧管焊机", &frame(16, 24, 8)),
    ("weld_anneal_t4", "焊后热处理炉", &frame(40, 24, 4)),
    ("weld_sample_t4", "焊缝抽检台", &frame(8, 8, 0)),
    ("weld_dye_t4", "着色探伤台", &frame(16, 4, 4)),
    ("weld_ut_t4", "超声扫查轨", &frame(24, 32, 0)),
    ("weld_rt_t4", "射线探伤室", &frame(48, 32, 8)),
    ("weld_film_t4", "胶片探伤室", &frame(48, 24, 12)),
    ("weld_rt_source_t4", "放射源探伤室", &frame(32, 16, 4)),
    (
        "weld_lead_screen",
        "铅屏蔽墙段",
        &[("plate_lead", 8), ("plate_steel", 4)],
    ),
    ("weld_repair_thick_t4", "厚焊缝刨补台", &frame(16, 16, 0)),
    ("weld_repair_thin_t4", "薄板补焊台", &frame(8, 8, 0)),
    ("weld_repair_pipe_t4", "管口返修机", &frame(16, 16, 8)),
];

/// 焊材、坡口件、焊缝和放行件。
const GOODS: [Good; 21] = [
    ("electrode_wet", "湿药皮焊条", 0x8a_7a_60),
    ("stick_electrode", "药皮焊条", 0xb0_98_70),
    ("electrode_stub", "焊条头", 0x70_68_60),
    ("welding_wire", "焊丝", 0xc0_90_68),
    ("saw_flux", "埋弧焊剂", 0x8c_8c_74),
    ("prep_plate", "薄板坡口件", 0x98_a0_a8),
    ("prep_thick", "厚板坡口件", 0x70_78_84),
    ("prep_pipe", "管口坡口件", 0xc8_cc_d0),
    ("prep_hot", "预热坡口件", 0xc0_70_48),
    ("weld_plate", "待检薄板焊缝", 0x90_98_a0),
    ("weld_rough", "冷焊焊缝", 0x60_64_6c),
    ("weld_thick_hot", "待热处理厚焊缝", 0xa8_60_40),
    ("weld_thick", "待检厚焊缝", 0x68_70_80),
    ("weld_pipe", "待检环焊缝", 0xb0_b8_c0),
    ("flawed_plate_weld", "带缺陷薄焊缝", 0xa0_60_60),
    ("flawed_thick_weld", "带缺陷厚焊缝", 0x84_48_48),
    ("flawed_pipe_weld", "带缺陷环焊缝", 0xb8_80_80),
    ("welded_member", "普通焊接构件", 0x78_80_88),
    ("sound_plate", "合格薄板焊件", 0xa8_b4_c0),
    ("pressure_weld", "一级承压焊缝件", 0x50_78_a0),
    ("sound_pipe", "合格环焊管段", 0x88_a8_c0),
];

/// 装配机里的省料做法：原来的做法都保留。
const USES: [Use; 4] = [
    (
        "hp_boiler_welded",
        ("hp_boiler", 1),
        &[("firebrick", 24), ("pressure_weld", 2), ("sound_pipe", 4)],
    ),
    (
        "reducing_station_welded",
        ("reducing_station", 1),
        &[("welded_member", 2), ("gear_brass", 4), ("sound_pipe", 2)],
    ),
    (
        "steam_dryer_welded",
        ("steam_dryer", 1),
        &[("brick", 24), ("sound_plate", 3), ("pipe", 4)],
    ),
    (
        "rocket_tank_welded",
        ("rocket_tank", 1),
        &[
            ("plate_aluminum", 8),
            ("pressure_weld", 1),
            ("sound_pipe", 1),
        ],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
