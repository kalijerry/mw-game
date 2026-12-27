//! 鹤嘴锄与重劈刀的工具胚和刃部配方。扣件与护甲共用。摆法和用量是暂定值。

use serde_json::{json, Map, Value};

use super::super::balance::PROVISIONAL_PREFIX;

/// 工具胚用坏了整件消失，和定义了耐久的物品一样不能堆叠。其他物品原样返回。
pub(super) fn frame_item(key: &str, mut item: Value) -> Value {
    if matches!(key, "tool_mattock" | "tool_cleaver") {
        item["category"] = json!("tool");
        item["max_stack"] = json!(1);
        item["durability"] = json!(1);
    }
    item
}

type Row = (String, Vec<&'static str>, Vec<(&'static str, &'static str)>);

fn rows() -> Vec<Row> {
    let mut rows: Vec<Row> = vec![
        (
            "tool_mattock".to_owned(),
            vec!["WW", " S", " S"],
            vec![("W", "wire_iron"), ("S", "stick")],
        ),
        (
            "tool_cleaver".to_owned(),
            vec!["W", "W", "S"],
            vec![("W", "wire_iron"), ("S", "stick")],
        ),
    ];
    // 第二种料只有合金刃用：镍钢是钢锭掺镍锭。燧石刃用碎石打制。
    let materials: [(&str, &str, &str); 9] = [
        ("wood", "plank", "plank"),
        ("flint", "cobble", "cobble"),
        ("bone", "bone_shard", "bone_shard"),
        ("bronze", "ingot_bronze", "ingot_bronze"),
        ("iron", "iron_ingot", "iron_ingot"),
        ("steel", "ingot_steel", "ingot_steel"),
        ("nickel_steel", "ingot_steel", "ingot_nickel"),
        ("titanium", "ingot_titanium", "ingot_titanium"),
        ("tungsten", "ingot_tungsten", "ingot_tungsten"),
    ];
    for (name, main, alloy) in materials {
        for (shape, lines) in [("mattock", ["MMA", "S  "]), ("cleaver", ["MM", "SA"])] {
            rows.push((
                format!("blade_{shape}_{name}"),
                lines.to_vec(),
                vec![("M", main), ("A", alloy), ("S", "stick")],
            ));
        }
    }
    rows
}

/// 模块工具配方。`exists` 判断物品键是否已登记，缺料的跳过。
pub fn tool_part_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows()
        .into_iter()
        .filter(|(out, _, keys)| exists(out) && keys.iter().all(|(_, i)| exists(i)))
        .map(|(out, shape, keys)| {
            let key: Map<String, Value> = keys
                .iter()
                .map(|(letter, item)| ((*letter).to_owned(), json!(item)))
                .collect();
            json!({"id": format!("{PROVISIONAL_PREFIX}modtool_{out}"), "station": "workbench",
                "shape": shape, "key": key, "output": {"item": out, "count": 1}})
        })
        .collect()
}
