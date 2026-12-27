//! 飞机厂的设备与中间料：方块、物品和配方（数量全部暂定）。工序归厂房那一侧。
//!
//! 每台设备是一个工位，自己放、自己拆；要多出飞机就多摆几个。机翼、尾舵、螺旋桨、陀螺仪和整架飞机是载具部件，不在这里登记。

use crate::whole_machines::{parts, Entry, Good, Topic};

/// 电气时代的工位用氧化处理过的铝板和电路板。
const fn early(plates: u32, gears: u32, boards: u32) -> [(&'static str, u32); 3] {
    [
        ("anodized_plate", plates / 2),
        ("gear_aluminum", gears),
        ("circuit", boards),
    ]
}

/// 编号、名字和配料。
const MACHINES: [Entry; 16] = [
    ("plant_terminal_air", "飞机厂终端", &early(16, 4, 4)),
    ("air_stretcher_t4", "蒙皮拉伸机", &early(32, 8, 1)),
    ("air_riveter_t4", "自动铆接机", &early(32, 16, 2)),
    ("air_wing_jig_t4", "机翼装配架", &early(32, 24, 1)),
    ("air_tail_jig_t4", "尾翼装配台", &early(16, 12, 1)),
    ("air_prop_mill_t4", "桨叶铣床", &early(24, 4, 2)),
    ("air_gyro_bench_t4", "航电装配台", &early(12, 8, 4)),
    ("air_sprayer_t4", "机身喷漆间", &early(40, 16, 1)),
    ("air_joiner_t4", "机身对接台", &early(48, 32, 2)),
    ("air_final_t4", "飞机总装机位", &early(64, 32, 2)),
    ("air_test_stand_t4", "试车台", &early(48, 16, 4)),
    ("air_gasbag_t4", "气囊缝制台", &early(24, 12, 1)),
    ("air_mooring_t4", "飞艇系留吊架", &early(64, 32, 2)),
    ("air_carbonizer_t5", "碳化炉", &parts(40, 8, 2)),
    ("air_layup_t5", "自动铺丝机", &parts(32, 16, 4)),
    ("air_autoclave_t5", "热压罐", &parts(64, 8, 2)),
];

/// 厂内流转的料：编号、名字、颜色。
const GOODS: [Good; 7] = [
    ("aero_skin", "飞机蒙皮", 0xc4_cc_d4),
    ("fuselage_section", "机身段", 0xa9_b4_be),
    ("fuselage_painted", "漆面机身段", 0xe8_ea_ec),
    ("airframe_joined", "合拢机体", 0xd8_dc_e0),
    ("plane_untested", "待试车飞机", 0xe0_c8_70),
    ("carbon_tow", "碳纤维束", 0x26_28_2c),
    ("composite_green", "未固化筒段", 0x3a_40_38),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &[],
};
