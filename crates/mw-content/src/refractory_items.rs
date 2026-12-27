//! 难熔件的中间料（#5436 第一段）：锻态钨坯、锻态压模坯和钨压模。
//!
//! 配方在 `data/topics/refractory.json`，用底座已有的压力机、退火炉和粉碎机。
//! 钨条由钨粉线做出（`data/smart.json`：级配、冷压、预烧、垂熔）。

use crate::whole_machines::{Entry, Good, Topic};

// 不加新设备；贴图脚本按这张表认主题。
const MACHINES: [Entry; 0] = [];

const GOODS: [Good; 3] = [
    ("w_forged", "锻态钨坯", 0x8a_70_60),
    ("die_forged", "锻态压模坯", 0x90_78_68),
    ("die_tungsten", "钨压模", 0x50_58_68),
];

pub const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &[],
};
