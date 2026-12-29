//! 生物召唤卵的统一清单与物品登记：单机与独立服务端共用同一套规则与编号。
//!
//! 野生动物、牲畜和战斗生物直接从对应包的宿主清单读取，新增生物后自动获得召唤卵，无需手写登记；
//! 载具（船、矿车、工程机、坐骑）与投射物（箭、能量球）不视为生物。

use mw_items::{Catalog, DataError};
use serde_json::{json, Value};

/// 召唤卵物品键名前缀；对应生物种类为 `base:<slug>`。
pub const SPAWN_EGG_PREFIX: &str = "spawn_egg_";

/// 召唤卵的通用搜索别名（支持中文与英文检索，不改变显示名）。
const SEARCH_ALIASES: [&str; 4] = ["刷怪蛋", "召唤卵", "spawn egg", "summon egg"];

/// 不生成召唤卵的非生物实体种类（载具、坐骑与投射物）。
const NON_CREATURE_KINDS: [&str; 7] = [
    "base:boat",
    "base:cart",
    "base:crew_drone",
    "base:crew_truck",
    "base:mount",
    "base:shot_arrow",
    "base:shot_ball",
];

/// 底座自带的生物种类 `(种类名, 卵中文名, 占位色)`，不包含载具。
const BASE_CREATURES: [(&str, &str, u32); 6] = [
    ("base:pack_beast", "饰毯驮兽召唤卵", 0x8c6d4e),
    ("base:rift_sentinel", "裂隙守卫召唤卵", 0x342c35),
    ("base:sanctum_warden", "界核守卫召唤卵", 0xc3bcb6),
    ("base:villager", "村民召唤卵", 0x2b7269),
    ("base:wanderer", "游荡者召唤卵", 0x5a3c25),
    ("base:wandering_trader", "流浪商人召唤卵", 0x355c7d),
];

/// 一枚生物召唤卵的登记规格。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnEggSpec {
    /// 对应生物种类名，如 `"base:fauna_boar"`。
    pub kind: &'static str,
    /// 对应物品键名，如 `"spawn_egg_fauna_boar"`。
    pub item_key: String,
    /// 物品默认中文显示名（资源包 `item.<key>` 可覆盖）。
    pub name_zh: String,
    /// 无贴图时使用的主色 `0xRRGGBB`。
    pub color: u32,
}

/// 生物种类是不是应拥有召唤卵的生物（排除载具、坐骑和投射物）。
pub fn is_spawnable_creature(kind: &str) -> bool {
    kind.starts_with("base:") && !NON_CREATURE_KINDS.contains(&kind)
}

/// 把 `base:<slug>` 生物种类名映射为召唤卵物品键名。
pub fn item_key_for_kind(kind: &str) -> Option<String> {
    if !is_spawnable_creature(kind) {
        return None;
    }
    let slug = kind.strip_prefix("base:")?;
    (!slug.is_empty()).then(|| format!("{SPAWN_EGG_PREFIX}{slug}"))
}

/// 把召唤卵物品键名反解为生物种类名 `base:<slug>`。
pub fn kind_for_item(item_key: &str) -> Option<String> {
    let slug = item_key.strip_prefix(SPAWN_EGG_PREFIX)?;
    if slug.is_empty() {
        return None;
    }
    let kind = format!("base:{slug}");
    is_spawnable_creature(&kind).then_some(kind)
}

/// 右键水面时允许放进水里的水生、两栖与水禽生物。
/// 当前主干尚未登记鱼类实体；后续新增鱼类时在此补充对应种类名即可。
pub fn is_aquatic(kind: &str) -> bool {
    matches!(
        kind,
        "base:fauna_frog"
            | "base:fauna_toad"
            | "base:fauna_salamander"
            | "base:fauna_turtle"
            | "base:fauna_crab"
            | "base:fauna_lobster"
            | "base:fauna_duck"
            | "base:fauna_goose"
            | "base:fauna_swan"
    )
}

#[cfg(feature = "husbandry")]
fn palette_rgb(name: &str) -> u32 {
    match name {
        "elk_grey" => 0x8f7f74,
        "frost_white" => 0xe9e4da,
        "antler_bone" => 0xd8d0bd,
        "umber" => 0x3a302c,
        "frost_blue" => 0xb9c6cc,
        "ink" => 0x1c1a18,
        "sand" => 0xc9a46e,
        "cream" => 0xefe0c0,
        "sand_dark" => 0xa9895c,
        "bark" => 0x54402e,
        "rose" => 0xd99a86,
        "boar_brown" => 0x6d4f3b,
        "boar_tan" => 0xa98566,
        "tusk" => 0xe8dfc6,
        "boar_dark" => 0x2f2621,
        "snout_pink" => 0xc28b7e,
        "rust" => 0xa0703f,
        "straw" => 0xc9a374,
        "russet" => 0x8a5f36,
        "russet_deep" => 0x8a5c32,
        "white" => 0xf4f1ea,
        "black" => 0x2a2826,
        "grey" => 0x8b8b88,
        "slate" => 0x5c636b,
        "tawny" => 0xd29a4c,
        "orange" => 0xcf6f2e,
        "red" => 0xb4453a,
        "olive" => 0x6f7a3c,
        "leaf" => 0x5e8f4a,
        "teal" => 0x3f8a8a,
        "gold" => 0xe0b23e,
        "pink" => 0xe39aa0,
        _ => 0x9aa4b2,
    }
}

#[cfg(feature = "husbandry")]
fn push_husbandry_eggs(out: &mut Vec<SpawnEggSpec>) {
    use mw_mod_husbandry::host;
    for (kind, _) in host::actor_specs() {
        let Some(item_key) = item_key_for_kind(kind) else {
            continue;
        };
        let (name_zh, color) = match kind {
            host::ANIMAL_DAIRY_KIND => ("乳牛召唤卵".to_owned(), 0xe8e0cf),
            host::ANIMAL_FOWL_KIND => ("家禽召唤卵".to_owned(), 0xece6da),
            host::ANIMAL_FLEECE_KIND => ("绒羊召唤卵".to_owned(), 0xf0ede5),
            _ => match host::wild_egg_info(kind) {
                Some((zh, _, colors)) => {
                    let coat = colors.first().map(String::as_str).unwrap_or("");
                    let zh = if zh.is_empty() { kind } else { zh };
                    (format!("{zh}召唤卵"), palette_rgb(coat))
                }
                None => (format!("{kind}召唤卵"), 0x9aa4b2),
            },
        };
        out.push(SpawnEggSpec {
            kind,
            item_key,
            name_zh,
            color,
        });
    }
}

#[cfg(feature = "combat")]
fn push_combat_eggs(out: &mut Vec<SpawnEggSpec>) {
    use mw_mod_combat::host;
    for &kind in &host::ACTOR_KINDS {
        let Some(item_key) = item_key_for_kind(kind) else {
            continue;
        };
        let (name_zh, color) = match kind {
            host::MOB_WANDERER_KIND => ("僵尸召唤卵", 0x5a3c25),
            host::MOB_ARCHER_KIND => ("骷髅召唤卵", 0x294e3f),
            host::MOB_SHOCKER_KIND => ("震荡者召唤卵", 0x576080),
            host::MOB_BLINKER_KIND => ("瞬移幼体召唤卵", 0x3a3170),
            host::MOB_CRAWLER_KIND => ("爬行者召唤卵", 0x3b6c71),
            host::MOB_GLIDER_KIND => ("翼行者召唤卵", 0x46397c),
            host::HOUND_KIND => ("工作犬召唤卵", 0xc08a4e),
            _ => (kind, 0x7c6f64),
        };
        out.push(SpawnEggSpec {
            kind,
            item_key,
            name_zh: if name_zh.ends_with("召唤卵") {
                name_zh.to_owned()
            } else {
                format!("{name_zh}召唤卵")
            },
            color,
        });
    }
}

/// 按当前启用的玩法包集合，列出全部应登记的召唤卵（按键名升序排列，保证单机与服务端一致）。
pub fn entries_for_ids(enabled: &[&str]) -> Vec<SpawnEggSpec> {
    let mut out = Vec::new();
    for (kind, name_zh, color) in BASE_CREATURES {
        if let Some(item_key) = item_key_for_kind(kind) {
            out.push(SpawnEggSpec {
                kind,
                item_key,
                name_zh: name_zh.to_owned(),
                color,
            });
        }
    }
    #[cfg(feature = "husbandry")]
    if enabled.contains(&"husbandry") {
        push_husbandry_eggs(&mut out);
    }
    #[cfg(feature = "combat")]
    if enabled.contains(&"combat") {
        push_combat_eggs(&mut out);
    }
    #[cfg(not(any(feature = "husbandry", feature = "combat")))]
    let _ = enabled;
    out.sort_by(|a, b| a.item_key.cmp(&b.item_key));
    out.dedup_by(|a, b| a.item_key == b.item_key);
    out
}

/// 把当前启用玩法包对应的召唤卵物品追加进目录尾端，不添加任何合成配方。
pub fn append_for_ids(catalog: &mut Catalog, enabled: &[&str]) -> Result<(), DataError> {
    let items: Vec<Value> = entries_for_ids(enabled)
        .into_iter()
        .map(|spec| {
            json!({
                "key": spec.item_key,
                "name": spec.name_zh,
                "category": "spawn_egg",
                "max_stack": 64,
                "color": spec.color,
                "aliases": SEARCH_ALIASES,
            })
        })
        .collect();
    if items.is_empty() {
        return Ok(());
    }
    let body = json!({ "items": items }).to_string();
    catalog.append(&body, r#"{"recipes":[]}"#)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_non_creature_exclusions() {
        for kind in NON_CREATURE_KINDS {
            assert!(!is_spawnable_creature(kind), "{kind}");
            assert_eq!(item_key_for_kind(kind), None);
        }
        for spec in entries_for_ids(&["husbandry", "combat"]) {
            assert_eq!(kind_for_item(&spec.item_key).as_deref(), Some(spec.kind));
        }
    }

    #[test]
    fn aquatic_rule_separates_water_and_land_creatures() {
        assert!(is_aquatic("base:fauna_frog"));
        assert!(is_aquatic("base:fauna_turtle"));
        assert!(is_aquatic("base:fauna_duck"));
        assert!(!is_aquatic("base:fauna_boar"));
        assert!(!is_aquatic("base:fauna_tortoise"));
        assert!(!is_aquatic("base:mob_wanderer"));
        assert!(!is_aquatic("base:villager"));
    }

    #[test]
    fn eggs_register_without_recipes_and_match_alias_search() {
        let mut catalog = Catalog::default();
        append_for_ids(&mut catalog, &["husbandry", "combat"]).unwrap();
        let (items, recipes) = catalog.build().unwrap();
        assert!(recipes.all().is_empty(), "召唤卵不得有合成配方");
        let hits = mw_items::lookup::search(&items, "刷怪蛋");
        assert_eq!(hits.len(), items.len(), "搜索“刷怪蛋”应命中全部召唤卵");
        assert!(items.ids().all(|id| {
            items.get(id).category == mw_items::Category::SpawnEgg && recipes.makers(id).is_empty()
        }));
    }
}
