//! 裂变堆芯材料（数量全部暂定）：锆铪分离、核级石墨和含硼料。流体工序在
//! `data/topics/reactor_material.json`，放进堆芯井后的作用在 `mw-reactor`。
//!
//! 锆包壳出力高但要整条分离线；碳化硼控制棒便宜、会烧完，铪的不会。

use crate::whole_machines::{Entry, Good, Topic, Use};

/// 堆芯井里放的方块：编号、名字和配料。
const MACHINES: [Entry; 5] = [
    (
        "fission_fuel_rod_zr",
        "锆包壳燃料棒",
        &[("fission_fuel_rod", 1), ("zircaloy_tube", 4)],
    ),
    (
        "fission_graphite",
        "核级石墨慢化块",
        &[("nuclear_graphite", 8)],
    ),
    (
        "fission_control_boron",
        "碳化硼控制棒",
        &[("boron_carbide", 4), ("iron_plate", 2)],
    ),
    (
        "fission_control_hafnium",
        "铪控制棒",
        &[("hafnium_ingot", 2), ("zircaloy_tube", 1)],
    ),
    (
        "fission_shield",
        "含硼屏蔽块",
        &[("boron_carbide", 4), ("plate_lead", 8)],
    ),
];

const GOODS: [Good; 7] = [
    ("zircon_sand", "锆砂", 0xc8_b0_88),
    ("sponge_zirconium", "海绵锆", 0xa8_ac_b0),
    ("zircaloy_tube", "锆合金包壳管", 0xc0_c4_cc),
    ("hafnium_ingot", "铪锭", 0x8c_90_9c),
    ("nuclear_graphite", "核级石墨", 0x2c_2c_30),
    ("borax", "硼砂", 0xe8_e8_e0),
    ("boron_carbide", "碳化硼", 0x3a_38_40),
];

const USES: [Use; 1] = [(
    "zircaloy_tube",
    ("zircaloy_tube", 4),
    &[("sponge_zirconium", 2), ("ingot_tin", 1)],
)];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
