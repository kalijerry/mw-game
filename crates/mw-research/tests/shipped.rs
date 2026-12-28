//! 随游戏的研究表与研究配方表对得上。

use mw_research::{DoneSet, ResearchGraph};
use std::collections::BTreeSet;

#[test]
fn each_node_opens_its_own_recipe_for_the_sample_it_asks_for() {
    let graph = ResearchGraph::parse(include_str!("../data/research.txt")).unwrap();
    let mut recipes: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../mw-content/data/research_recipes.json")).unwrap();
    // 带流体的研究配方写在主题表里，编号同样以 `shardm_lab_` 开头。
    let topic: serde_json::Value =
        serde_json::from_str(include_str!("../../mw-content/data/topics/refractory.json")).unwrap();
    for r in topic["fluid_recipes"].as_array().unwrap() {
        if r["key"].as_str().unwrap().starts_with("shardm_lab_") {
            recipes.push(serde_json::json!({
                "id": r["key"], "output": {"item": r["item_outputs"][0][0]}
            }));
        }
    }
    let mut samples = BTreeSet::new();
    for recipe in &recipes {
        let id = recipe["id"].as_str().unwrap();
        let node = graph
            .needed_for(&format!("recipe.{id}"))
            .and_then(|n| graph.get(n))
            .unwrap_or_else(|| panic!("{id} 没有研究节点"));
        // 样品就是这条做法的产物，且各节点不同，玩家放什么就研究什么。
        assert_eq!(node.sample.as_deref(), recipe["output"]["item"].as_str());
        assert!(samples.insert(node.sample.clone()), "{id} 样品重复");
        assert!((5..=7).contains(&node.min_tier), "{id}");
    }
    assert_eq!(graph.layers().concat().len(), recipes.len());
    let all = graph.layers().concat();
    let done: DoneSet = all.iter().map(|id| id.to_string()).collect();
    assert_eq!(graph.unlocked_recipes(&done).len(), recipes.len());
    // 跨时代往后排：前置的档位不高于自己。
    for id in all {
        let node = graph.get(id).unwrap();
        for prereq in &node.requires {
            assert!(graph.get(prereq).unwrap().min_tier <= node.min_tier, "{id}");
        }
    }
}
