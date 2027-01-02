//! 铁甲蒸汽海战玩法包的静态内容清单与数据常量。

/// 玩法包启用时放在出生点旁船厂补给箱里的初始物资（12 格，27 格木箱可全部装下）。
pub const STARTER_SUPPLIES: &[(&str, u32)] = &[
    ("iron_hull_riveted", 48),
    ("plank", 32),
    ("vehicle_core", 1),
    ("vehicle_engine", 2),
    ("vehicle_propeller", 2),
    ("gun_ring_light", 1),
    ("gun_loader", 1),
    ("gun_barrel", 2),
    ("shell_light_ap", 16),
    ("shell_light_he", 16),
    ("hull_hammer", 1),
    ("welding_torch", 1),
];

/// 第 0 档敌舰（巡逻小艇）沉没后释放的打捞物料。
const TIER_0_CARGO: &[(&str, u32)] = &[
    ("salvage_steel", 8),
    ("salvage_breech", 1),
    ("steel_hull_riveted", 12),
    ("gun_barrel", 2),
    ("gun_loader", 1),
];

/// 第 1 档敌舰（铁甲炮艇）沉没后释放的打捞物料。
const TIER_1_CARGO: &[(&str, u32)] = &[
    ("salvage_steel", 16),
    ("salvage_breech", 2),
    ("steel_hull_welded", 20),
    ("gun_barrel", 4),
    ("gun_ring_heavy", 1),
];

/// 第 2 档敌舰（舷炮快舰）沉没后释放的打捞物料。
const TIER_2_CARGO: &[(&str, u32)] = &[
    ("salvage_steel", 28),
    ("salvage_breech", 4),
    ("steel_hull_welded", 32),
    ("gun_barrel", 6),
    ("gun_ring_heavy", 2),
];

/// 按遭遇档位（0..=2，越界钳位到最高档）返回海战包启用的打捞物料清单。
pub fn salvage_cargo(tier: u8) -> &'static [(&'static str, u32)] {
    match tier {
        0 => TIER_0_CARGO,
        1 => TIER_1_CARGO,
        _ => TIER_2_CARGO,
    }
}

/// 海战包追加的打捞专用物品声明（`items` + `sources`）。
pub const NAVAL_ITEMS_JSON: &str = include_str!("../data/items.json");

/// 海战包启用时施加的高阶钢板、重炮座圈与重炮弹配方门槛（`replace` 覆盖格式）。
pub const NAVAL_RECIPE_GATES_JSON: &str = include_str!("../data/recipe_gates.json");
