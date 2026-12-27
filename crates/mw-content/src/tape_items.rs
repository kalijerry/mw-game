//! 氦回收、超导带材和超导电缆（数量全部暂定）。
//!
//! 带材的镀膜、充氧和分切是 `data/topics/cryo.json` 里的流体配方；保冷规则归 `mw-mod-cold`。

use crate::whole_machines::{parts_t6, Entry, Good, Topic, Use};

const MACHINES: [Entry; 7] = [
    ("nitrogen_liquefier_t6", "液氮机组", &parts_t6(20, 8, 2)),
    ("helium_separator_t6", "提氦塔", &parts_t6(24, 8, 2)),
    ("helium_purifier_t6", "氦纯化器", &parts_t6(16, 4, 2)),
    ("tape_coater_t6", "带材镀膜机", &parts_t6(24, 12, 4)),
    ("oxygen_anneal_t6", "充氧退火炉", &parts_t6(20, 4, 2)),
    (
        "sc_cable_ln2_t6",
        "液氮超导电缆",
        &[("hts_tape", 4), ("plate_titanium", 1)],
    ),
    (
        "sc_cable_lhe_t6",
        "液氦超导电缆",
        &[("hts_tape_high", 4), ("plate_titanium", 2)],
    ),
];

const GOODS: [Good; 8] = [
    ("hts_substrate", "带材金属基带", 0x9a_a4_ae),
    ("hts_buffered", "带缓冲层的基带", 0xb8_b0_a0),
    ("hts_film", "沉积好的超导膜带", 0x50_50_58),
    ("hts_annealed", "空气退火膜带", 0x60_58_68),
    ("hts_annealed_high", "充氧膜带", 0x38_30_48),
    ("hts_tape", "超导带材", 0xc0_c8_d8),
    ("hts_tape_high", "高载流超导带材", 0xd8_d0_f0),
    ("tape_scrap", "报废带材边角", 0x78_68_60),
];

/// 基带要自己轧；超导磁体给束流磁铁多一条省料的做法。
const USES: [Use; 3] = [
    (
        "hts_substrate",
        ("hts_substrate", 4),
        &[("plate_nickel", 2), ("plate_stainless", 1)],
    ),
    (
        "beam_bend_from_magnet",
        ("beam_bend_t2", 2),
        &[("sc_magnet", 1), ("plate_titanium", 4)],
    ),
    (
        "beam_quad_from_magnet",
        ("beam_quad", 4),
        &[("sc_magnet", 1), ("plate_steel", 4)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
