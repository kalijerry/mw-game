//! 光学与激光（信息时代，数量暂定）：方块、物品和装配配方。机器工序在 `data/optics_chem.json`，
//! 光路规则在 `mw-optics`。
//!
//! 镜子和分光镜按波段分开做，换一种激光器要换一套镜组。普通抛光够做镜子，
//! 只有光刻镜组要再过一道精抛和干涉检面。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 18] = [
    (
        "annealing_lehr",
        "退火窑",
        &[("firebrick", 24), ("plate_steel", 8)],
    ),
    (
        "lens_grinder",
        "铣磨机",
        &[
            ("plate_steel", 8),
            ("gear_steel", 4),
            ("control_board_t5", 1),
        ],
    ),
    (
        "lens_polisher",
        "抛光机",
        &[
            ("plate_steel", 8),
            ("gear_steel", 4),
            ("control_board_t5", 1),
        ],
    ),
    (
        "coating_chamber",
        "镀膜机",
        &[("plate_titanium", 8), ("pipe", 4), ("control_board_t5", 2)],
    ),
    (
        "interferometer",
        "干涉仪",
        &[("plate_titanium", 4), ("glass", 4), ("control_board_t5", 2)],
    ),
    (
        "laser_cutter",
        "激光切割台",
        &[
            ("plate_steel", 16),
            ("gear_titanium", 4),
            ("control_board_t5", 2),
        ],
    ),
    (
        "laser_welder",
        "激光焊接台",
        &[
            ("plate_steel", 12),
            ("gear_titanium", 4),
            ("control_board_t5", 2),
        ],
    ),
    (
        "laser_marker",
        "激光打标台",
        &[("plate_aluminum", 8), ("control_board_t5", 1)],
    ),
    (
        "gas_laser",
        "气体激光器",
        &[
            ("resonator_gas", 1),
            ("plate_titanium", 16),
            ("control_board_t5", 4),
        ],
    ),
    (
        "crystal_laser",
        "晶体激光器",
        &[
            ("resonator_crystal", 1),
            ("plate_titanium", 8),
            ("control_board_t5", 3),
        ],
    ),
    (
        "diode_laser",
        "半导体激光器",
        &[
            ("resonator_diode", 1),
            ("plate_aluminum", 4),
            ("control_board_t5", 1),
        ],
    ),
    (
        "mirror_gas",
        "气体激光反射镜",
        &[("film_hr_gas", 1), ("plate_steel", 2)],
    ),
    (
        "mirror_crystal",
        "晶体激光反射镜",
        &[("film_hr_crystal", 1), ("plate_steel", 2)],
    ),
    (
        "mirror_diode",
        "半导体激光反射镜",
        &[("film_hr_diode", 1), ("plate_steel", 2)],
    ),
    (
        "splitter_gas",
        "气体激光分光镜",
        &[("film_split_gas", 1), ("plate_steel", 2)],
    ),
    (
        "splitter_crystal",
        "晶体激光分光镜",
        &[("film_split_crystal", 1), ("plate_steel", 2)],
    ),
    (
        "splitter_diode",
        "半导体激光分光镜",
        &[("film_split_diode", 1), ("plate_steel", 2)],
    ),
    (
        "isolation_pad",
        "隔振地基",
        &[("concrete", 4), ("plate_steel", 2)],
    ),
];

/// 工序里流转的中间料。
const GOODS: [Good; 23] = [
    ("optical_batch", "光学玻璃配合料", 0xC8_D2_CC),
    ("optical_blank", "光学玻璃毛坯", 0xBF_E0_DA),
    ("ground_blank", "铣磨镜坯", 0x9F_BC_B8),
    ("polishing_powder", "抛光粉", 0xB0_5A_48),
    ("polish_slurry", "抛光粉浆", 0x7A_52_48),
    ("polished_flat", "抛光镜片", 0xD4_F0_F4),
    ("fine_blank", "精抛镜片", 0xE4_F8_FA),
    ("checked_flat", "检定平面镜", 0xF2_FD_FF),
    ("lens_scrap", "报废镜片", 0x80_8C_8C),
    ("film_hr_gas", "气体波段高反镜片", 0xE0_B0_60),
    ("film_hr_crystal", "晶体波段高反镜片", 0xD8_70_70),
    ("film_hr_diode", "半导体波段高反镜片", 0x90_70_D0),
    ("film_split_gas", "气体波段分光镜片", 0xE8_D0_A0),
    ("film_split_crystal", "晶体波段分光镜片", 0xE4_AC_AC),
    ("film_split_diode", "半导体波段分光镜片", 0xC0_AC_E4),
    ("lens_ar", "增透镜片", 0xC0_D8_F8),
    ("litho_objective", "光刻镜组", 0x50_68_90),
    ("gas_tube", "气体放电管", 0xA8_B8_F0),
    ("ti_sapphire", "钛宝石晶体", 0xB0_40_60),
    ("diode_chip", "激光二极管芯片", 0x48_50_60),
    ("resonator_gas", "气体谐振腔", 0xC0_A0_70),
    ("resonator_crystal", "晶体谐振腔", 0xB8_70_70),
    ("resonator_diode", "半导体谐振腔", 0x80_70_A8),
];

/// 装配机里的几步，和成品在别处的用法。
const USES: [Use; 7] = [
    (
        "optical_batch",
        ("optical_batch", 8),
        &[("glass", 8), ("powder_quartz", 4), ("lye", 1)],
    ),
    (
        "polishing_powder",
        ("polishing_powder", 8),
        &[("iron_dust", 2), ("lye", 1)],
    ),
    (
        "resonator_gas",
        ("resonator_gas", 1),
        &[("gas_tube", 1), ("film_hr_gas", 1), ("film_split_gas", 1)],
    ),
    (
        "resonator_crystal",
        ("resonator_crystal", 1),
        &[
            ("ti_sapphire", 1),
            ("film_hr_crystal", 1),
            ("film_split_crystal", 1),
        ],
    ),
    (
        "resonator_diode",
        ("resonator_diode", 1),
        &[
            ("diode_chip", 4),
            ("film_hr_diode", 1),
            ("film_split_diode", 1),
        ],
    ),
    (
        "litho_objective",
        ("litho_objective", 1),
        &[("checked_flat", 8), ("lens_ar", 4), ("plate_titanium", 2)],
    ),
    // 有了自己磨的镜组，六档光刻机能省下大半的钨。
    (
        "stepper_t6_objective",
        ("wafer_stepper_t6", 1),
        &[
            // 时代入口：和整做的那条一样要图纸，见 `shard_items` 的 `ERA_GATES`。
            ("era_plan_info", 1),
            ("litho_objective", 1),
            ("circuit", 1),
            ("cable_t6", 1),
            ("plate_tungsten", 2),
            ("gear_tungsten", 1),
        ],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
