//! 熏、晒、腌的食物：照常管饱，另给一段比药剂更久的增益。食物不会变质，加工只为增益。
//!
//! 计时和药剂走同一条：序号接在 [`POTIONS`] 后面，见 [`timed_effect`]。数值为暂定。

use crate::{Buffs, POTIONS};

/// 增益持续多久（游戏毫秒）。
pub const PRESERVED_MS: u32 = 600_000;

const NONE: Buffs = Buffs {
    move_speed: 0,
    regen: 0,
    melee: 0,
    fall_damage: 0,
    craft: 0,
    mine: 0,
};

/// 加工食品与各自的增益。顺序进存档，只能在末尾加。
pub const PRESERVED: [(&str, Buffs); 6] = [
    ("base:smoked_meat", Buffs { melee: 10, ..NONE }),
    ("base:smoked_fish", Buffs { regen: 10, ..NONE }),
    (
        "base:salted_meat",
        Buffs {
            fall_damage: -20,
            ..NONE
        },
    ),
    ("base:salted_fish", Buffs { mine: 5, ..NONE }),
    (
        "base:dried_berry",
        Buffs {
            move_speed: 10,
            ..NONE
        },
    ),
    ("base:dried_mushroom", Buffs { mine: 10, ..NONE }),
];

/// 计时序号对应的物品键与增益：先药剂，后加工食品。
pub fn timed_effect(index: usize) -> Option<(&'static str, Buffs)> {
    POTIONS.iter().chain(PRESERVED.iter()).nth(index).copied()
}

/// 加工食品的计时序号；键可以带或不带 `base:`。
pub fn preserved_index(key: &str) -> Option<usize> {
    let key = key.strip_prefix("base:").unwrap_or(key);
    PRESERVED
        .iter()
        .position(|&(id, _)| id.strip_prefix("base:") == Some(key))
        .map(|i| POTIONS.len() + i)
}
