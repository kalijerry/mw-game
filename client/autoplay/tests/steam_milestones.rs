//! 石器至蒸汽时代（含黄铜锭与耐火生坯）自动试玩里程碑静态契约校验。
//!
//! 覆盖 `GOALS` 与 `FACTORY_GOALS` 的前四个时代：
//! - 时代连续顺序、里程碑名唯一性、时限与件数合法性、单表物品槽位预算；
//! - 两张表在石器/青铜/铁器及蒸汽黄铜锭前缀的一致性；
//! - 关键工艺与工具依赖的严格先后顺序；
//! - 与 `Edition::Full` 任务书中物品/方块键的对照核查；
//! - 远外域远行、库网下单与终局工位判定在石器至蒸汽阶段不误触发。

use mw_autoplay::goals::{Goal, GOALS};
use mw_autoplay::goals_factory::{
    era_rig_stations, needs_factory_vault_order, needs_far_voyage, FACTORY_GOALS,
};
use std::collections::BTreeSet;

/// 早期四个时代（按推进顺序）。
const EARLY_ERAS: [&str; 4] = ["石器", "青铜", "铁器", "蒸汽"];
/// 玩家基础背包格数（与 `crates/mw-items/src/player.rs` 的 `PLAYER_SLOTS` 一致）。
const BASE_BAG_SLOTS: usize = 36;
/// 已知仅作为代玩采集工具、未直接出现在主线任务物品字段中的键。
const TOOL_ONLY_KEYS: [&str; 1] = ["wooden_axe"];

/// 截取某张里程碑表中的石器至蒸汽连续前缀。
fn early_slice(table: &[Goal]) -> Vec<Goal> {
    table
        .iter()
        .copied()
        .take_while(|g| EARLY_ERAS.contains(&g.era))
        .collect()
}

fn is_snake_ascii_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn check_table_invariants(label: &str, goals: &[Goal]) {
    let mut eras = Vec::new();
    let mut names = BTreeSet::new();
    let mut unique_items = BTreeSet::new();

    for goal in goals {
        if eras.last() != Some(&goal.era) {
            eras.push(goal.era);
        }
        assert!(!goal.name.is_empty(), "{label}: 里程碑名不能为空");
        assert!(
            names.insert(goal.name),
            "{label}: 重复里程碑名 {}",
            goal.name
        );
        assert!(
            goal.minutes > 0,
            "{label}: 里程碑 {} 时限必须大于 0",
            goal.name
        );
        assert!(
            !goal.items.is_empty(),
            "{label}: 里程碑 {} 缺少目标物品",
            goal.name
        );

        let mut per_goal = BTreeSet::new();
        for &(item, count) in goal.items {
            assert!(
                is_snake_ascii_key(item),
                "{label}: 里程碑 {} 的物品键格式非法：{item}",
                goal.name
            );
            assert!(
                count > 0,
                "{label}: 里程碑 {} 的物品 {item} 件数必须大于 0",
                goal.name
            );
            assert!(
                per_goal.insert(item),
                "{label}: 里程碑 {} 内物品键重复：{item}",
                goal.name
            );
            unique_items.insert(item);
        }
    }

    assert_eq!(eras, EARLY_ERAS, "{label}: 早期时代顺序与预期不一致");
    assert!(
        unique_items.len() <= BASE_BAG_SLOTS,
        "{label}: 早期去重物品数 {} 超出基础背包 {BASE_BAG_SLOTS} 格",
        unique_items.len()
    );
}

fn goal_index(goals: &[Goal], name: &str) -> usize {
    goals
        .iter()
        .position(|g| g.name == name)
        .unwrap_or_else(|| panic!("缺少里程碑：{name}"))
}

fn check_dependency_edges(label: &str, goals: &[Goal], edges: &[(&str, &str)]) {
    for &(before, after) in edges {
        let i = goal_index(goals, before);
        let j = goal_index(goals, after);
        assert!(
            i < j,
            "{label}: 依赖顺序错误，要求 {before}({i}) 早于 {after}({j})"
        );
    }
}

fn quest_referenced_keys() -> BTreeSet<String> {
    use mw_packs::quests::{default_layers, Layer, Reward, Task};
    let mut keys = BTreeSet::new();
    let mut layers = default_layers(|_| true).expect("默认任务层可读");
    for text in mw_packs::Edition::Full.quest_layers() {
        layers.push(Layer::from_json(text).expect("完整版任务层 JSON 可读"));
    }
    for layer in layers {
        for quest in layer.quests {
            for task in quest.tasks {
                match task {
                    Task::Have { item, .. }
                    | Task::Submit { item, .. }
                    | Task::Craft { item, .. } => {
                        keys.extend(item.all().iter().cloned());
                    }
                    Task::Place { block, .. } | Task::Break { block, .. } => {
                        keys.extend(block.all().iter().cloned());
                    }
                    _ => {}
                }
            }
            for reward in quest.rewards {
                match reward {
                    Reward::Item { item, .. } => {
                        keys.insert(item);
                    }
                    Reward::Choice { options } => {
                        keys.extend(options.into_iter().map(|s| s.item));
                    }
                    _ => {}
                }
            }
        }
    }
    keys
}

#[test]
fn early_era_order_and_uniqueness_in_both_tables() {
    let base = early_slice(GOALS);
    let factory = early_slice(FACTORY_GOALS);

    // 确认早期四个时代之后没有散落在后面的重复时代条目。
    for (label, table, prefix_len) in [
        ("GOALS", GOALS, base.len()),
        ("FACTORY_GOALS", FACTORY_GOALS, factory.len()),
    ] {
        for g in &table[prefix_len..] {
            assert!(
                !EARLY_ERAS.contains(&g.era),
                "{label}: 早期时代 {} 在前缀结束后再次出现：{}",
                g.era,
                g.name
            );
        }
    }

    check_table_invariants("GOALS", &base);
    check_table_invariants("FACTORY_GOALS", &factory);
}

#[test]
fn goals_and_factory_goals_align_through_brass_ingot() {
    let base = early_slice(GOALS);
    let factory = early_slice(FACTORY_GOALS);

    assert_eq!(
        base.len(),
        factory.len() + 1,
        "GOALS 应仅比 FACTORY_GOALS 早期前缀多一条耐火生坯"
    );

    for (b, f) in base.iter().zip(factory.iter()) {
        assert_eq!(b.era, f.era);
        assert_eq!(b.name, f.name);
        assert_eq!(b.items, f.items);
        assert_eq!(b.minutes, f.minutes);
    }

    let last_factory = factory.last().expect("FACTORY_GOALS 早期前缀非空");
    assert_eq!(last_factory.era, "蒸汽");
    assert_eq!(last_factory.name, "黄铜锭");
    assert_eq!(last_factory.items, &[("ingot_brass", 4)]);

    let last_base = base.last().expect("GOALS 早期前缀非空");
    assert_eq!(last_base.era, "蒸汽");
    assert_eq!(last_base.name, "耐火生坯");
    assert_eq!(last_base.items, &[("green_fireclay_brick", 4)]);
    assert_eq!(last_base.minutes, 60);
}

#[test]
fn stone_to_steam_dependency_chain_is_strictly_ordered() {
    let common_edges = [
        ("工作台", "木镐和木斧"),
        ("工作台", "木剑和床"),
        ("工作台", "熔炉"),
        ("熔炉", "铜锭"),
        ("铜锭", "铜镐"),
        ("铜镐", "锡矿"),
        ("锡矿", "青铜工具"),
        ("青铜工具", "青铜锭"),
        ("青铜工具", "铁锭"),
        ("铁锭", "铁镐"),
        ("铁锭", "桶和漏斗"),
        ("铁锭", "风机"),
        ("风机", "粉碎机"),
        ("粉碎机", "铁粉"),
        ("铁粉", "铁板"),
        ("铁板", "组装机"),
        ("组装机", "合金炉"),
        ("合金炉", "黄铜锭"),
    ];

    let base = early_slice(GOALS);
    let factory = early_slice(FACTORY_GOALS);

    check_dependency_edges("GOALS", &base, &common_edges);
    check_dependency_edges("FACTORY_GOALS", &factory, &common_edges);
    check_dependency_edges("GOALS", &base, &[("组装机", "耐火生坯")]);
}

#[test]
fn stone_to_steam_item_keys_match_full_edition_quests() {
    let quest_keys = quest_referenced_keys();
    assert!(!quest_keys.is_empty(), "完整版任务书键集合不应为空");

    let base = early_slice(GOALS);
    for goal in &base {
        for &(item, _) in goal.items {
            if TOOL_ONLY_KEYS.contains(&item) {
                continue;
            }
            assert!(
                quest_keys.contains(item),
                "里程碑 {} ({}) 的键 {item} 未在完整版任务书的任务或奖励中出现",
                goal.era,
                goal.name
            );
        }
    }
}

#[test]
fn early_eras_do_not_trigger_late_game_hooks() {
    for era in EARLY_ERAS {
        assert!(
            era_rig_stations(era).is_empty(),
            "早期时代 {era} 不应挂载终局工位"
        );
    }

    for goal in early_slice(FACTORY_GOALS) {
        assert!(
            !needs_factory_vault_order(goal.era, goal.name),
            "早期里程碑 {} 不应触发库网下单",
            goal.name
        );
        assert!(
            !needs_far_voyage(goal.era, goal.name),
            "早期里程碑 {} 不应触发远外域远行",
            goal.name
        );
    }
}
