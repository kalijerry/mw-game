//! 工程陶瓷车间的设备、中间料和用法（数量全部暂定）。工序归厂房那一侧。
//!
//! 粉体合成、球磨造粒、干压、等静压或流延、排胶、烧结、金刚石磨削。氮化硅做轴承球，
//! 碳化硅做密封环，氧化锆做刀片；金属件的原有做法都保留。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 四档设备的通用配料。
const fn parts_t4(plates: u32, gears: u32, boards: u32) -> [(&'static str, u32); 3] {
    [
        ("plate_steel", plates),
        ("gear_steel", gears),
        ("control_board_t4", boards),
    ]
}

/// 编号、名字和配料。
const MACHINES: [Entry; 28] = [
    (
        "plant_terminal_ceramic",
        "陶瓷车间终端",
        &parts_t4(16, 4, 4),
    ),
    ("cer_nitrider", "硅粉氮化炉", &parts_t4(32, 4, 4)),
    ("cer_carbide_furnace", "碳化硅电炉", &parts_t4(48, 4, 4)),
    ("cer_zirconia_reactor", "氧化锆提纯釜", &parts_t4(24, 8, 2)),
    ("cer_mill_sin", "氮化硅球磨造粒机", &parts_t4(24, 12, 2)),
    ("cer_mill_sic", "碳化硅球磨造粒机", &parts_t4(24, 12, 2)),
    ("cer_mill_zr", "氧化锆球磨制浆机", &parts_t4(24, 12, 2)),
    ("cer_press_iso", "冷等静压机", &parts_t4(48, 8, 4)),
    ("cer_press_dry", "干压机", &parts_t4(32, 12, 2)),
    ("cer_caster", "流延机", &parts_t4(24, 12, 4)),
    ("cer_debind_ball", "轴承球排胶炉", &parts_t4(24, 4, 2)),
    ("cer_debind_ball_fast", "快速排胶炉", &parts_t4(24, 4, 4)),
    ("cer_debind_ring", "密封环排胶炉", &parts_t4(24, 4, 2)),
    ("cer_debind_sheet", "刀片排胶炉", &parts_t4(24, 4, 2)),
    ("cer_sinter_gas", "气氛烧结炉", &parts_t4(48, 8, 4)),
    ("cer_sinter_hot", "热压烧结炉", &parts_t4(48, 8, 6)),
    ("cer_sinter_ring", "常压烧结炉", &parts_t4(40, 4, 2)),
    ("cer_sinter_sheet", "刀片烧结炉", &parts_t4(40, 4, 2)),
    ("cer_diamond_press", "金刚石合成压机", &parts_t4(64, 16, 6)),
    ("cer_grind_ball", "轴承球研磨机", &parts_t4(32, 16, 4)),
    ("cer_grind_ball_lean", "小余量研磨机", &parts_t4(32, 16, 6)),
    ("cer_grind_ring", "密封环端面磨床", &parts_t4(32, 16, 4)),
    ("cer_grind_insert", "刀片磨床", &parts_t4(32, 16, 4)),
    ("cer_crusher", "废件破碎机", &parts_t4(16, 12, 2)),
    ("cer_remill_sic", "崩边料回磨机", &parts_t4(24, 12, 2)),
    ("cer_remill_zr", "边角料回浆机", &parts_t4(24, 12, 2)),
    ("cer_sinter_ring_gas", "废气烧环炉", &parts_t4(48, 8, 2)),
    ("cer_dust_hood", "粉体除尘罩", &parts_t4(16, 2, 2)),
];

/// 厂内流转的料和成品。
const GOODS: [Good; 22] = [
    ("cer_sin_powder", "氮化硅粉", 0xb0_b0_b8),
    ("cer_sic_powder", "陶瓷用碳化硅粉", 0x50_5a_60),
    ("cer_zr_powder", "稳定氧化锆粉", 0xe8_e4_d8),
    ("cer_sin_granule", "氮化硅造粒料", 0x9c_9c_a6),
    ("cer_sic_granule", "碳化硅造粒料", 0x46_4e_54),
    ("cer_zr_slurry", "氧化锆流延浆", 0xd8_d4_c8),
    ("cer_ball_green", "轴承球生坯", 0x94_94_9c),
    ("cer_ring_green", "密封环生坯", 0x5c_64_68),
    ("cer_sheet_green", "刀片流延生坯", 0xd0_cc_bc),
    ("cer_ball_brown", "排胶球坯", 0x88_88_90),
    ("cer_ring_brown", "排胶环坯", 0x54_58_5c),
    ("cer_sheet_brown", "排胶片坯", 0xc4_c0_b0),
    ("cer_ball_blank", "烧结球毛坯", 0x70_70_7a),
    ("cer_ring_blank", "烧结环毛坯", 0x3c_42_48),
    ("cer_sheet_blank", "烧结片毛坯", 0xb8_b4_a4),
    ("cer_bearing", "陶瓷轴承", 0x60_68_74),
    ("cer_seal_ring", "碳化硅密封环", 0x2c_34_3a),
    ("cer_insert", "陶瓷切削刀片", 0xc8_c0_a8),
    ("diamond_grit", "金刚石磨料", 0xd0_e8_f0),
    ("cer_ring_chip", "环坯崩边料", 0x60_66_6a),
    ("cer_sheet_offcut", "流延边角料", 0xbc_b8_a8),
    ("cer_scrap", "陶瓷废件", 0x78_74_70),
];

/// 装配机里的做法：陶瓷件让金属件省料。原来的做法都不变。
const USES: [Use; 3] = [
    // 陶瓷轴承转得快、磨得慢，同样的线多绕两台电机。
    (
        "ceramic_bearing_motor",
        ("servo_motor", 6),
        &[("cer_bearing", 2), ("wire", 16)],
    ),
    // 密封环顶替大半钢件做循环泵组。
    (
        "ceramic_seal_pump",
        ("coolant_pump", 1),
        &[
            ("cer_seal_ring", 4),
            ("plate_steel", 8),
            ("control_board_t4", 1),
        ],
    ),
    // 陶瓷刀片切钛，同样的板多出一半齿轮。
    (
        "ceramic_insert_gear",
        ("gear_titanium", 12),
        &[("cer_insert", 1), ("plate_titanium", 16)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
