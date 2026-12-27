//! 从野生纤维草的采集产物和基础材料推导手提篮、彩绘玻璃的制作路径。
use mw_content::survival::{reachable_from, RAW};

#[test]
fn wild_fiber_and_sand_lead_to_baskets_and_colored_glass() {
    let (items, recipes) = mw_content::default_items().unwrap();
    assert!(items.id("candle").is_some(), "保留油料特产任务的蜡烛奖励");
    assert!(items.id("tool_grafter").is_some(), "保留果树嫁接工具");
    let raw = RAW.split_whitespace().filter(|k| *k != "glass");
    let have = reachable_from(&items, &recipes, raw.chain(["fiber"]), |_| true).unwrap();
    for key in ["tool_basket", "glass_pigmented"] {
        assert!(have.contains(key), "缺少 {key} 的原料链");
    }
    for key in ["crop_stick_double", "farmland", "wild_fiber_grass"] {
        assert!(items.id(key).is_none(), "{key} 不应有第二套放置物品");
    }
}
