//! 难熔件的中间料（#5436）：钨坯、钨压模、恒温总装的机壳坯与超差件，和单晶叶片与涂层。
//!
//! 配方在 `data/topics/refractory.json`，用底座已有的设备。
//! 钨条由钨粉线做出（`data/smart.json`：级配、冷压、预烧、垂熔）。

use crate::whole_machines::{Entry, Good, Topic};

// 不加新设备；贴图脚本按这张表认主题。
const MACHINES: [Entry; 0] = [];

const GOODS: [Good; 12] = [
    ("w_forged", "锻态钨坯", 0x8a_70_60),
    ("die_forged", "锻态压模坯", 0x90_78_68),
    ("die_tungsten", "钨压模", 0x50_58_68),
    ("casing_blank_t6", "六档机壳坯", 0x6a_70_7c),
    ("casing_off_t6", "超差机壳", 0x7c_5c_50),
    ("drive_off_t6", "超差驱动件", 0x84_60_50),
    ("actuator_off_t6", "超差执行件", 0x8c_64_50),
    ("bond_coat_powder", "粘结层合金粉", 0x86_8c_80),
    ("sx_cast", "带壳单晶铸件", 0xc8_c0_b0),
    ("sx_stripped", "去壳单晶坯", 0x9a_a8_b8),
    ("sx_blank", "固溶单晶叶坯", 0xac_bc_d0),
    ("turbine_blade_sx", "单晶涂层叶片", 0xec_e8_f4),
];

pub const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &[],
};
