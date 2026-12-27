//! 进智能时代的门槛：六档机壳要用点着聚变环后涡轮排出的冷却等离子烧结。

use mw_content::survival::{reachable_with_fluids, PLANT_CHIPS, RAW};

fn raw() -> impl Iterator<Item = &'static str> {
    // 成品芯片出自封装厂工序，尾砂是洗矿副产物，都当外部供料。
    [RAW, PLANT_CHIPS, "tailings"]
        .into_iter()
        .flat_map(str::split_whitespace)
}

#[test]
fn casing_t6_needs_a_lit_fusion_ring() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let (have, fluids) = reachable_with_fluids(&items, &recipes, raw(), |_| true).unwrap();
    assert!(fluids.contains("cooled_plasma"), "聚变环点不着");
    assert!(have.contains("casing_t6"));

    let without = |s: &str| s != "fusion_ring_controller_t5";
    let (have, fluids) = reachable_with_fluids(&items, &recipes, raw(), without).unwrap();
    assert!(!fluids.contains("cooled_plasma"));
    for key in ["casing_t6", "casing_t7"] {
        assert!(!have.contains(key), "没有聚变环仍拿得到 {key}");
    }
}
