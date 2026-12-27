//! 熬釜药剂的药效：喝下后一段时间内的增益，和饮食增益走同一条结算。
//!
//! 只接有对应结算的几种；水息和耐热不加增益，只挡一类伤害（见 [`Ward`]）。明视、巧手药剂要夜视或手工耗时，游戏里还没有，喝不了。
//! 修饰决定瓶型：长效时长加倍，喷洒让身边的队友一起受益（联机结算），强效增益加五成。数值为暂定。

use crate::Buffs;

/// 一瓶药持续多久（游戏毫秒）；长效瓶见 [`potion_ms`]。
pub const POTION_MS: u32 = 180_000;

/// 喷洒药剂波及身边多远的队友（各轴格数）。
pub const SPLASH_RADIUS: u32 = 8;

const fn buffs(move_speed: i32, regen: i32, fall_damage: i32, mine: i32) -> Buffs {
    Buffs {
        move_speed,
        regen,
        melee: 0,
        fall_damage,
        craft: 0,
        mine,
    }
}

const LIGHT: Buffs = buffs(20, 0, 0, 0);
const SWIFT: Buffs = buffs(0, 0, 0, 15);
const HARDY: Buffs = buffs(0, 20, -20, 0);
const WARD: Buffs = buffs(0, 0, 0, 0);
const FORAGE: Buffs = buffs(0, 0, 0, 20);

/// 能喝的药剂物品键与各自的增益。顺序进存档。
pub const POTIONS: [(&str, Buffs); 22] = [
    ("base:potion_light", LIGHT),
    ("base:potion_swift", SWIFT),
    ("base:potion_hardy", HARDY),
    ("base:potion_breath", WARD),
    ("base:potion_heat", WARD),
    ("base:potion_forage", FORAGE),
    ("base:potion_light_long", LIGHT),
    ("base:potion_swift_long", SWIFT),
    ("base:potion_hardy_long", HARDY),
    ("base:potion_breath_long", WARD),
    ("base:potion_heat_long", WARD),
    ("base:potion_forage_long", FORAGE),
    ("base:potion_light_splash", LIGHT),
    ("base:potion_swift_splash", SWIFT),
    ("base:potion_hardy_splash", HARDY),
    ("base:potion_breath_splash", WARD),
    ("base:potion_heat_splash", WARD),
    ("base:potion_forage_splash", FORAGE),
    ("base:potion_light_strong", buffs(30, 0, 0, 0)),
    ("base:potion_swift_strong", buffs(0, 0, 0, 23)),
    ("base:potion_hardy_strong", buffs(0, 30, -30, 0)),
    ("base:potion_forage_strong", buffs(0, 0, 0, 30)),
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
pub const WARDS: [(&str, Ward); 6] = [
    ("base:potion_breath", Ward::Breath),
    ("base:potion_breath_long", Ward::Breath),
    ("base:potion_breath_splash", Ward::Breath),
    ("base:potion_heat", Ward::Heat),
    ("base:potion_heat_long", Ward::Heat),
    ("base:potion_heat_splash", Ward::Heat),
];

fn bare(key: &str) -> &str {
    key.strip_prefix("base:").unwrap_or(key)
}

/// 药剂在 [`POTIONS`] 里的序号；不是能喝的药剂为 `None`。键可以带或不带 `base:`。
pub fn potion_index(key: &str) -> Option<usize> {
    POTIONS.iter().position(|&(id, _)| bare(id) == bare(key))
}

/// 同一基料的各种瓶型算同一种药：返回去掉瓶型后缀的裸键。
pub fn potion_family(key: &str) -> &str {
    let key = bare(key);
    ["_long", "_splash", "_strong"]
        .iter()
        .find_map(|s| key.strip_suffix(s))
        .unwrap_or(key)
}

/// 这瓶药喝下后持续多久。
pub fn potion_ms(key: &str) -> u32 {
    if bare(key).ends_with("_long") {
        POTION_MS * 2
    } else {
        POTION_MS
    }
}

/// 是不是会波及队友的喷洒药剂。
pub fn is_splash(key: &str) -> bool {
    potion_index(key).is_some() && bare(key).ends_with("_splash")
}
