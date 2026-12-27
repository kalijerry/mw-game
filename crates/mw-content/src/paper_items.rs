//! 造纸厂的设备、厂内中间料和纸的用法（数量全部暂定）。工序归厂房那一侧，化工配方在 `data/topics/paper.json`。
//!
//! 机械浆得率高但只够做纸板；化学浆强度高却出黑液，黑液烧掉再苛化，碱大半回到蒸煮锅。
//! 纸机开得快出薄纸，开得慢出厚实的图纸纸。

use crate::whole_machines::{parts, Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 22] = [
    ("plant_terminal_paper", "造纸厂终端", &parts(16, 4, 4)),
    ("paper_chipper_t5", "削片机", &parts(16, 16, 1)),
    ("paper_grinder_t5", "磨木机", &parts(24, 16, 1)),
    ("paper_digester_t5", "蒸煮锅", &parts(48, 8, 2)),
    ("paper_washer_t5", "洗浆机", &parts(24, 8, 2)),
    ("paper_bleach_chlorine_t5", "氯漂塔", &parts(32, 8, 2)),
    ("paper_bleach_oxygen_t5", "氧漂塔", &parts(48, 8, 4)),
    ("paper_beater_free_t5", "滤纸打浆成型机", &parts(16, 16, 2)),
    ("paper_beater_fine_t5", "细打浆机", &parts(16, 24, 2)),
    ("paper_blender_t5", "配浆池", &parts(24, 8, 1)),
    ("paper_evaporator_t5", "黑液蒸发器", &parts(32, 8, 2)),
    ("paper_recovery_boiler_t5", "碱回收炉", &parts(64, 8, 4)),
    ("paper_causticizer_t5", "苛化槽", &parts(24, 8, 2)),
    ("paper_lime_kiln_t5", "白泥回转窑", &parts(32, 16, 2)),
    ("paper_former_t5", "纸机网部", &parts(32, 16, 4)),
    ("paper_press_t5", "纸机压榨部", &parts(32, 24, 2)),
    ("paper_dryer_fast_t5", "高速烘缸", &parts(32, 16, 4)),
    ("paper_dryer_slow_t5", "慢速烘缸", &parts(32, 16, 2)),
    ("paper_sheet_mould_t5", "特种纸抄纸机", &parts(24, 16, 4)),
    ("paper_board_machine_t5", "纸板机", &parts(32, 24, 2)),
    ("paper_saveall_t5", "白水回收机", &parts(16, 8, 2)),
    ("paper_printer_t5", "印刷机", &parts(24, 24, 4)),
];

/// 厂内流转的料和成品。
const GOODS: [Good; 16] = [
    ("wood_chip", "木片", 0xb8_94_5a),
    ("mech_pulp", "机械浆", 0xc8_b0_80),
    ("brown_stock", "粗浆", 0x8a_60_38),
    ("kraft_pulp", "本色化学浆", 0xa8_7c_4c),
    ("bleached_pulp", "漂白浆", 0xe8_e4_d8),
    ("insulation_stock", "细打浆料", 0xb8_90_60),
    ("board_stock", "纸板浆料", 0xa8_90_68),
    ("wet_web", "湿纸页", 0xd0_d4_d0),
    ("pressed_web", "压榨纸页", 0xd8_d8_cc),
    ("lime_mud", "白泥", 0xd0_cc_c0),
    ("green_smelt", "绿液熔渣", 0x50_60_48),
    ("filter_paper", "滤纸", 0xf0_ec_dc),
    ("insulation_paper", "绝缘纸", 0xc8_a0_68),
    ("kraft_board", "牛皮纸板", 0x9a_70_44),
    ("drawing_paper", "图纸纸", 0xf4_f4_ec),
    ("printed_label", "印刷标签", 0xe0_e8_f0),
];

/// 装配机里的做法：纸的几处去处。原来的做法都还在。
const USES: [Use; 5] = [
    (
        "filter_from_paper",
        ("plant_filter_t1", 12),
        &[("plate_aluminum", 2), ("filter_paper", 4)],
    ),
    (
        "cable_paper_t3",
        ("cable_t3", 2),
        &[("circuit", 3), ("cable_t2", 3), ("insulation_paper", 2)],
    ),
    (
        "cable_paper_t5",
        ("cable_t5", 2),
        &[("circuit", 5), ("cable_t4", 3), ("insulation_paper", 3)],
    ),
    (
        "carton_chest",
        ("chest", 2),
        &[("kraft_board", 4), ("printed_label", 2)],
    ),
    (
        "punched_filter_card",
        ("filter_card", 4),
        &[("drawing_paper", 2), ("circuit", 1)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
