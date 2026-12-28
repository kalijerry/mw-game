//! 晶圆厂批量投产的设备和料：多层曝光、掩模清洗、量测返工、老化炉、分选机，优选和降级芯片（数量全部暂定）。
//!
//! 现有 `ic_g2` 就是中档。老化过的料才能分选，切筋测试机直接出的中档不能回头再分。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 设备只用四档控制板：做这一档芯片的机台不能要这一档的件。
const fn frame(plate: u32, wire: u32) -> [(&'static str, u32); 3] {
    [
        ("plate_titanium", plate),
        ("wire", wire),
        ("control_board_t4", 2),
    ]
}

const MACHINES: [Entry; 7] = [
    ("layer_etcher_t5", "层间蚀刻机 T5", &frame(12, 16)),
    ("wafer_gauge_t5", "套刻量测台 T5", &frame(12, 24)),
    ("trim_etcher_t5", "定尺刻蚀机 T5", &frame(16, 16)),
    ("resist_stripper_t5", "去胶机 T5", &frame(12, 8)),
    ("mask_cleaner_t5", "掩模清洗机 T5", &frame(12, 8)),
    ("burn_in_oven_t5", "老化炉 T5", &frame(16, 16)),
    ("chip_sorter_t5", "芯片分选机 T5", &frame(12, 24)),
];

const GOODS: [Good; 8] = [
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
const USES: [Use; 3] = [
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
