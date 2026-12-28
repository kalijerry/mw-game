//! 晶圆厂批量投产的设备和料：多层曝光、掩模清洗、量测返工、老化炉、分选机，优选和降级芯片（数量全部暂定）。
//!
//! 现有 `ic_g2`–`ic_g4` 就是各代中档。三、四代要分级得先用载带贴片机做待测件。老化过的料才能分选，切筋测试机直接出的中档不能回头再分。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 设备只用四档控制板：做这一档芯片的机台不能要这一档的件。
const fn frame(plate: u32, wire: u32) -> [(&'static str, u32); 3] {
    [
        ("plate_titanium", plate),
        ("wire", wire),
        ("control_board_t4", 2),
    ]
}

/// 六、七档整机要用钨：和同时代的其它厂房设备一个规矩。
const fn late(plate: u32) -> [(&'static str, u32); 3] {
    [
        ("plate_tungsten", plate),
        ("wire", 24),
        ("control_board_t5", 2),
    ]
}

const MACHINES: [Entry; 9] = [
    ("carrier_bonder_t6", "载带贴片机 T6", &late(8)),
    ("carrier_bonder_t7", "载带贴片机 T7", &late(16)),
    ("layer_etcher_t5", "层间蚀刻机 T5", &frame(12, 16)),
    ("wafer_gauge_t5", "套刻量测台 T5", &frame(12, 24)),
    ("trim_etcher_t5", "定尺刻蚀机 T5", &frame(16, 16)),
    ("resist_stripper_t5", "去胶机 T5", &frame(12, 8)),
    ("mask_cleaner_t5", "掩模清洗机 T5", &frame(12, 8)),
    ("burn_in_oven_t5", "老化炉 T5", &frame(16, 16)),
    ("chip_sorter_t5", "芯片分选机 T5", &frame(12, 24)),
];

const GOODS: [Good; 16] = [
    ("ic_g3_raw", "待测芯片 G3", 0x70_70_80),
    ("ic_g4_raw", "待测芯片 G4", 0x60_60_78),
    ("ic_g3_burned", "老化芯片 G3", 0x8a_68_58),
    ("ic_g4_burned", "老化芯片 G4", 0x80_58_58),
    ("ic_g3_prime", "优选芯片 G3", 0xd8_c0_60),
    ("ic_g4_prime", "优选芯片 G4", 0xe0_c8_70),
    ("ic_g3_down", "降级芯片 G3", 0x68_80_80),
    ("ic_g4_down", "降级芯片 G4", 0x60_78_88),
    ("wafer_l1", "一层曝光片", 0x70_68_a0),
    ("wafer_l1_ready", "一层成形片", 0x80_90_b0),
    ("wafer_g2_checked", "量过的曝光片 G2", 0x60_98_90),
    ("wafer_rework", "返工曝光片", 0x98_68_60),
    ("photomask_dirty", "脏掩模版", 0x80_78_60),
    ("ic_burned", "老化芯片", 0x8a_70_50),
    ("ic_g2_prime", "优选芯片 G2", 0xd8_b8_50),
    ("ic_g2_down", "降级芯片 G2", 0x70_80_70),
];

/// 优选芯片多装一块五档板；降级芯片装四档板和工业灯。
const USES: [Use; 7] = [
    (
        "board5_g3",
        ("control_board_t5", 5),
        &[("ic_g3_prime", 1), ("plate_titanium", 1), ("wire", 2)],
    ),
    (
        "lamp_g3",
        ("industrial_lamp", 8),
        &[("ic_g3_down", 1), ("plate_aluminum", 2), ("wire", 4)],
    ),
    (
        "board5_g4",
        ("control_board_t5", 8),
        &[("ic_g4_prime", 1), ("plate_titanium", 1), ("wire", 2)],
    ),
    (
        "board4_g4",
        ("control_board_t4", 6),
        &[("ic_g4_down", 1), ("plate_aluminum", 2), ("wire", 4)],
    ),
    (
        "board5_prime",
        ("control_board_t5", 3),
        &[("ic_g2_prime", 1), ("plate_titanium", 1), ("wire", 2)],
    ),
    (
        "board4_down",
        ("control_board_t4", 2),
        &[("ic_g2_down", 1), ("plate_aluminum", 1), ("wire", 2)],
    ),
    (
        "lamp_down",
        ("industrial_lamp", 4),
        &[("ic_g2_down", 1), ("plate_aluminum", 2), ("wire", 4)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
