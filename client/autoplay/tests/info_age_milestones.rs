//! 信息时代（时代 6）里程碑规划与完整版任务书的一致性校验。
//!
//! 独立新增测试文件，避免与其他 `autoplay` 改动在 `goals_factory.rs` 上冲突；
//! 验证 `FACTORY_GOALS` 信息时代切片、库网自动下单任务前置 DAG，以及
//! 晶圆与板卡、服务器、洁净室、核电等信息时代关键里程碑映射的确定性。

use mw_autoplay::goals::Goal;
use mw_autoplay::goals_factory::{
    era_rig_stations, needs_factory_vault_order, needs_far_voyage, FACTORY_GOALS,
    FACTORY_VAULT_ORDER_GOAL,
};
use mw_autoplay::vault_order::{FACTORY_ORDER_QUEST, FACTORY_ORDER_SIGNAL};
use mw_packs::Edition;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const fn goal(name: &'static str, items: &'static [(&'static str, u32)], minutes: u32) -> Goal {
    Goal {
        era: "信息",
        name,
        items,
        minutes,
    }
}

/// 信息时代完整里程碑表（对应 Issue #6064：库网下单、钛与单晶硅、洁净室、晶圆板卡、服务器、核电）。
const INFO_AGE_MILESTONES: &[(Goal, &[&str])] = &[
    (
        goal(
            "库网下单前置",
            &[
                ("vault_assembler", 1),
                ("vault_term_card", 1),
                ("vault_rcard_blank", 8),
                ("vault_rcard_asm", 4),
                ("vault_port_feed", 1),
                ("vault_rcard_proc", 4),
            ],
            180,
        ),
        &[
            "vault:o_assembler",
            "vault:o_card_term",
            "vault:o_asm_cards",
            "vault:o_feed",
            "vault:o_proc_cards",
        ],
    ),
    (
        goal(
            "钛锭与钛板",
            &[("ingot_titanium", 8), ("plate_titanium", 64)],
            240,
        ),
        &["machine:ti_ingot", "machine:ti_plate"],
    ),
    (
        goal(
            "单晶硅与晶锭",
            &[("raw_silicon", 8), ("polysilicon", 2), ("boule_silicon", 4)],
            240,
        ),
        &["machine:si_raw", "machine:si_tcs", "machine:boule"],
    ),
    (
        goal(
            "洁净室与超纯水",
            &[("filter_t1", 4), ("filter_t2", 1), ("water_up", 12)],
            240,
        ),
        &[
            "machine:info_filter_t1",
            "machine:info_filter_t2",
            "machine:info_water_up",
        ],
    ),
    (
        goal(
            "晶圆与成品芯片",
            &[
                ("photomask", 4),
                ("wafer_g2", 8),
                ("chip_g2", 32),
                ("ic_g2", 64),
            ],
            300,
        ),
        &[
            "machine:photomask",
            "machine:exposed",
            "machine:die",
            "machine:chips",
        ],
    ),
    (
        goal(
            "服务器装配",
            &[
                ("mlb_4", 8),
                ("mlb_8", 4),
                ("server_mainboard", 4),
                ("server_node", 8),
            ],
            300,
        ),
        &[
            "machine:srv_mlb4",
            "machine:srv_mlb8",
            "machine:srv_mainboard",
            "machine:srv_ship",
        ],
    ),
    (
        goal(
            "裂变核燃料",
            &[
                ("powder_uranium", 16),
                ("ingot_uranium", 8),
                ("yellowcake", 16),
                ("uranium_pellet", 16),
                ("fission_fuel_rod", 8),
            ],
            300,
        ),
        &[
            "machine:u_ore",
            "machine:u_ingot",
            "machine:u_cake",
            "machine:u_pellet",
            "machine:fuel_core",
        ],
    ),
];

fn load_full_quests() -> (BTreeMap<String, Value>, BTreeSet<String>) {
    let mut quests = BTreeMap::new();
    let mut info_chapters = BTreeSet::new();
    for text in Edition::Full.quest_layers() {
        let layer: Value = serde_json::from_str(text).expect("完整版任务层应能解析");
        for chapter in layer["chapters"].as_array().into_iter().flatten() {
            if chapter["group"]["zh"] == "信息时代" {
                if let Some(id) = chapter["id"].as_str() {
                    info_chapters.insert(id.to_owned());
                }
            }
        }
        for quest in layer["quests"].as_array().into_iter().flatten() {
            let id = quest["id"].as_str().expect("任务应有 id").to_owned();
            quests.insert(id, quest.clone());
        }
    }
    (quests, info_chapters)
}

fn task_item_count(quest: &Value, item: &str) -> Option<u64> {
    quest["tasks"]
        .as_array()?
        .iter()
        .filter_map(|task| {
            let kind = task["type"].as_str()?;
            let key = match kind {
                "have" | "submit" => task["item"].as_str()?,
                "place" => task["block"].as_str()?,
                _ => return None,
            };
            (key == item).then(|| task["count"].as_u64().unwrap_or(1))
        })
        .max()
}

fn collect_required_closure(quests: &BTreeMap<String, Value>, root: &str) -> BTreeSet<String> {
    let mut stack = vec![root.to_owned()];
    let mut visited = BTreeSet::new();
    while let Some(id) = stack.pop() {
        if !visited.insert(id.clone()) {
            continue;
        }
        let quest = quests.get(&id).unwrap_or_else(|| panic!("缺少任务 {id}"));
        for req in quest["requires"].as_array().into_iter().flatten() {
            let req_id = req.as_str().expect("requires 应为字符串");
            assert!(
                quests.contains_key(req_id),
                "{id} 引用了不存在的前置 {req_id}"
            );
            stack.push(req_id.to_owned());
        }
    }
    visited
}

#[test]
fn factory_goals_info_slice_and_dispatch_flags_are_consistent() {
    let info_goals: Vec<&Goal> = FACTORY_GOALS.iter().filter(|g| g.era == "信息").collect();
    assert_eq!(info_goals.len(), 3);
    assert_eq!(info_goals[0].name, "四档机壳");
    assert_eq!(info_goals[0].items, &[("casing_t4", 2)]);
    assert_eq!(info_goals[1].name, "四档控制板");
    assert_eq!(info_goals[1].items, &[("control_board_t4", 2)]);
    assert_eq!(info_goals[2].name, FACTORY_VAULT_ORDER_GOAL);
    assert!(info_goals[2].items.is_empty());

    assert!(needs_factory_vault_order("信息", FACTORY_VAULT_ORDER_GOAL));
    assert!(!needs_factory_vault_order("信息", "四档机壳"));
    assert!(!needs_far_voyage("信息", FACTORY_VAULT_ORDER_GOAL));
    assert!(era_rig_stations("信息").is_empty());
}

#[test]
fn info_age_milestones_match_full_edition_info_chapters() {
    let (quests, info_chapters) = load_full_quests();
    let mut seen_names = BTreeSet::new();

    for (milestone, quest_ids) in INFO_AGE_MILESTONES {
        assert_eq!(milestone.era, "信息");
        assert!(milestone.minutes > 0, "{} 耗时应大于 0", milestone.name);
        assert!(
            !milestone.items.is_empty(),
            "{} 物品列表不应为空",
            milestone.name
        );
        assert!(
            seen_names.insert(milestone.name),
            "重复的里程碑名称：{}",
            milestone.name
        );

        for &qid in *quest_ids {
            let quest = quests.get(qid).unwrap_or_else(|| panic!("缺少任务 {qid}"));
            let chapter = quest["chapter"].as_str().expect("任务应有 chapter");
            assert!(
                info_chapters.contains(chapter),
                "{qid} 所在章节 {chapter} 不属于信息时代"
            );
        }

        for &(item, count) in milestone.items {
            assert!(count > 0, "{} 的 {item} 数量应大于 0", milestone.name);
            let covered = quest_ids.iter().any(|qid| {
                task_item_count(&quests[*qid], item).is_some_and(|need| u64::from(count) >= need)
            });
            assert!(
                covered,
                "里程碑「{}」的 {item}×{count} 未覆盖对应任务要求",
                milestone.name
            );
        }
    }
}

#[test]
fn vault_first_order_prereq_closure_is_deterministic_and_covered() {
    let (quests, _) = load_full_quests();
    let first = collect_required_closure(&quests, FACTORY_ORDER_QUEST);
    let second = collect_required_closure(&quests, FACTORY_ORDER_QUEST);
    assert_eq!(first, second, "前置闭包计算应保持确定性");

    let order_quest = &quests[FACTORY_ORDER_QUEST];
    let has_signal = order_quest["tasks"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|t| t["type"] == "signal" && t["key"] == FACTORY_ORDER_SIGNAL);
    assert!(
        has_signal,
        "{FACTORY_ORDER_QUEST} 应等待信号 {FACTORY_ORDER_SIGNAL}"
    );

    let prereq_items: BTreeMap<&str, u32> =
        INFO_AGE_MILESTONES[0].0.items.iter().copied().collect();
    for qid in &first {
        if qid == FACTORY_ORDER_QUEST {
            continue;
        }
        for task in quests[qid]["tasks"].as_array().into_iter().flatten() {
            let key = match task["type"].as_str() {
                Some("have" | "submit") => task["item"].as_str(),
                Some("place") => task["block"].as_str(),
                _ => None,
            };
            let Some(key) = key else {
                continue;
            };
            let want = task["count"].as_u64().unwrap_or(1);
            let got = prereq_items.get(key).copied().unwrap_or(0);
            assert!(
                u64::from(got) >= want,
                "库网下单前置 {qid} 需要 {key}×{want}，但前置里程碑仅有 {got}"
            );
        }
    }
}
