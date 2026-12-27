//! 电路板厂、净水厂和晶圆厂的独立工位。均为单格设备。

use crate::whole_machines::{parts, Entry, Topic};

const MACHINES: [Entry; 14] = [
    ("via_bath", "沉铜槽", &parts(4, 1, 1)),
    ("via_plater", "孔壁电镀槽", &parts(4, 2, 1)),
    ("via_etch_t4", "通孔蚀刻槽", &parts(3, 1, 1)),
    ("smd_feeder", "料带贴片机", &parts(6, 3, 1)),
    ("smd_preheat", "预热段", &parts(3, 1, 1)),
    ("smd_peak", "峰温段", &parts(4, 1, 1)),
    ("smd_cool", "冷却段", &parts(3, 2, 1)),
    ("ion_softener", "软化柱", &parts(4, 1, 1)),
    ("ion_membrane", "反渗透架", &parts(3, 2, 1)),
    ("ion_exchange", "混床柱", &parts(4, 2, 1)),
    ("ion_polish", "抛光水柱", &parts(4, 2, 1)),
    ("rinse_surface", "透过水快洗刻蚀台", &parts(4, 2, 1)),
    ("rinse_ion", "去离子快洗刻蚀台", &parts(6, 2, 1)),
    ("rinse_pure", "超纯水快洗刻蚀台", &parts(8, 2, 1)),
];

pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[
        ("water_soft", "软化水筒", 0x7D_B6_BE),
        ("water_ro", "透过水筒", 0x70_A9_D0),
        ("water_di", "去离子水筒", 0x59_8F_E3),
        ("water_up", "超纯水筒", 0xB1_E9_F6),
        ("ion_spent", "失效树脂", 0x86_6B_4A),
        ("ion_clean", "洗脱树脂", 0xA3_86_50),
    ],
    uses: &[
        (
            "ion_elute",
            ("ion_clean", 4),
            &[("ion_spent", 4), ("salt", 1)],
        ),
        (
            "ion_reuse",
            ("ion_beads", 4),
            &[("ion_clean", 4), ("lye", 1)],
        ),
    ],
};

pub(crate) fn water_icon(key: &str) -> Option<&'static str> {
    match key {
        "water_soft" | "water_ro" | "water_di" | "water_up" => Some("bucket_water"),
        "ion_spent" | "ion_clean" => Some("iron_dust"),
        _ => None,
    }
}
