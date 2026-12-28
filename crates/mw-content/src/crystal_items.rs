//! 水热长红晶（#5436 第四段）的设备和中间料（数量全部暂定）。
//!
//! 氧化铝、石英和铬槽盐压成营养料、烧结，另做红晶籽晶；水热釜里慢慢长成晶簇，
//! 切开得到红晶（与野外采的是同一样物品），籽晶切回来再用。配方在 `data/topics/crystal.json`，
//! 水热釜之外的工序用底座已有的机器。

use crate::whole_machines::{parts_t6, Entry, Good, Topic};

const MACHINES: [Entry; 1] = [("hydro_autoclave_t6", "水热釜", &parts_t6(64, 8, 2))];

const GOODS: [Good; 5] = [
    ("ruby_feed", "红晶营养料", 0xc8_90_90),
    ("ruby_nutrient", "营养烧结块", 0xa8_68_68),
    ("ruby_boule", "籽晶坯", 0xc0_40_58),
    ("ruby_seed", "红晶籽晶片", 0xe0_50_68),
    ("ruby_cluster", "长成晶簇", 0xb0_28_40),
];

pub const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &[],
};
