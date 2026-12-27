//! 熬釜药剂的药效：喝下后一段时间内的增益，和饮食增益走同一条结算。
//!
//! 只接有对应结算的几种；水息和耐热不加增益，只挡一类伤害（见 [`Ward`]）。明视、巧手药剂要夜视或手工耗时，游戏里还没有，喝不了。
//! 数值为暂定。瓶上不带时长和强度修饰，一律按原方计。

use crate::Buffs;

/// 一瓶药持续多久（游戏毫秒）。
pub const POTION_MS: u32 = 180_000;

/// 能喝的药剂物品键与各自的增益。顺序进存档，只能在末尾加。
pub const POTIONS: [(&str, Buffs); 6] = [
    (
        "base:potion_light",
        Buffs {
            move_speed: 20,
            regen: 0,
            melee: 0,
            fall_damage: 0,
            craft: 0,
            mine: 0,
        },
    ),
    (
        "base:potion_swift",
        Buffs {
            move_speed: 0,
            regen: 0,
            melee: 0,
            fall_damage: 0,
            craft: 0,
            mine: 15,
        },
    ),
    (
        "base:potion_hardy",
        Buffs {
            move_speed: 0,
            regen: 20,
            melee: 0,
            fall_damage: -20,
            craft: 0,
            mine: 0,
        },
    ),
    (
        "base:potion_breath",
        Buffs {
            move_speed: 0,
            regen: 0,
            melee: 0,
            fall_damage: 0,
            craft: 0,
            mine: 0,
        },
    ),
    (
        "base:potion_heat",
        Buffs {
            move_speed: 0,
            regen: 0,
            melee: 0,
            fall_damage: 0,
            craft: 0,
            mine: 0,
        },
    ),
    (
        "base:potion_forage",
        Buffs {
            move_speed: 0,
            regen: 0,
            melee: 0,
            fall_damage: 0,
            craft: 0,
            mine: 20,
        },
    ),
];

/// 药剂挡掉的一类伤害。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ward {
    /// 头在水里不掉气。
    Breath,
    /// 不受火和熔岩伤害。
    Heat,
}

/// 能挡伤害的药剂物品键。
pub const WARDS: [(&str, Ward); 2] = [
    ("base:potion_breath", Ward::Breath),
    ("base:potion_heat", Ward::Heat),
];

/// 药剂在 [`POTIONS`] 里的序号；不是能喝的药剂为 `None`。键可以带或不带 `base:`。
pub fn potion_index(key: &str) -> Option<usize> {
    let bare = |k: &'static str| k.strip_prefix("base:").unwrap_or(k);
    let key = key.strip_prefix("base:").unwrap_or(key);
    POTIONS.iter().position(|&(id, _)| bare(id) == key)
}
