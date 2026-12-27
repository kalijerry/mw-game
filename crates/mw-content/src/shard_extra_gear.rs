//! 魔法线的装备：谐织护甲和灌质钢、蚀钢工具在物品表里要带的护甲与工具属性。
//!
//! 数值是暂定值，待平衡。谐织护甲从铁甲略上起步，灌质钢工具接在铁器之后。
//! 蚀钢工具的连锁采掘还没接，目前只是更快更耐用。

use serde_json::{json, Value};

/// 谐织护甲每一级：头、胸、腿、靴的护甲值，韧性，胸甲耐久。
const HARMONY: [([u32; 4], u32, u32); 5] = [
    ([2, 6, 5, 2], 1, 300),
    ([3, 6, 5, 2], 1, 380),
    ([3, 7, 6, 3], 2, 460),
    ([3, 8, 6, 3], 2, 580),
    ([3, 8, 6, 3], 3, 720),
];

/// 部位：物品键里的名字、护甲槽、耐久占胸甲的百分数。
const PARTS: [(&str, &str, u32); 4] = [
    ("helmet", "head", 70),
    ("chest", "chest", 100),
    ("legs", "legs", 90),
    ("boots", "boots", 80),
];

/// 工具：键前缀、档位、工具等级、挖掘速度、耐久。
const TOOLS: [(&str, u8, u8, u16, u32); 4] = [
    ("infused", 2, 3, 650, 1000),
    ("infused", 3, 4, 800, 1200),
    ("decay_steel", 4, 4, 900, 1600),
    ("decay_steel", 5, 4, 1100, 2200),
];

fn armor(key: &str) -> Option<Value> {
    let (part, tier) = key.strip_prefix("harmony_")?.rsplit_once("_t")?;
    let at = PARTS.iter().position(|p| p.0 == part)?;
    let tier: usize = tier.parse().ok()?;
    let (defense, toughness, chest) = *HARMONY.get(tier.checked_sub(1)?)?;
    let (_, slot, share) = PARTS[at];
    Some(
        json!({"slot": slot, "defense": defense[at], "toughness": toughness,
        "knockback_resistance_permille": 50, "max_durability": chest * share / 100}),
    )
}

fn tool(key: &str) -> Option<Value> {
    if key == "multi_tool_t3" {
        return Some(json!({"kind": "multi", "tier": 4, "speed_pct": 800, "max_durability": 1500}));
    }
    let (head, tier) = key.rsplit_once("_t")?;
    let tier: u8 = tier.parse().ok()?;
    let (&(_, _, level, speed, durability), kind) = TOOLS.iter().find_map(|t| {
        let kind = head.strip_prefix(t.0)?.strip_prefix('_')?;
        (t.1 == tier).then_some((t, kind))
    })?;
    let kind = match kind {
        "pickaxe" => "pickaxe",
        "axe" => "axe",
        "shovel" => "shovel",
        _ => return None,
    };
    Some(json!({"kind": kind, "tier": level, "speed_pct": speed, "max_durability": durability}))
}

/// 灌质钢锄的耐久；能开垦由农耕包按物品键认。
fn hoe(key: &str) -> Option<u32> {
    match key {
        "infused_hoe_t2" => Some(1000),
        "infused_hoe_t3" => Some(1200),
        _ => None,
    }
}

/// 给装备行补上属性，改成工具类、一格一件。
pub(crate) fn dress(key: &str, row: &mut Value) {
    let found = armor(key)
        .map(|a| ("armor", a))
        .or_else(|| tool(key).map(|t| ("tool", t)));
    if let Some((field, spec)) = found {
        row["max_stack"] = json!(1);
        row["category"] = json!("tool");
        row[field] = spec;
    }
    if let Some(durability) = hoe(key) {
        row["max_stack"] = json!(1);
        row["category"] = json!("tool");
        row["durability"] = json!(durability);
    }
}
