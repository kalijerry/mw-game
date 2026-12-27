//! 模块护甲的部件配方，以及护甲胚在物品表里的护甲定义。
//!
//! 甲片、衬里、扣件与护甲胚都在工作台做；穿上护甲胚后拿部件点它装进去。
//! 数量与摆法是暂定值，编号带 `shardm_` 前缀。

use serde_json::{json, Map, Value};

use super::super::balance::PROVISIONAL_PREFIX;

/// 护甲胚要带护甲定义才穿得上：装部件之前没有防护。其他物品原样返回。
pub(super) fn frame_item(key: &str, mut item: Value) -> Value {
    if key == "suit_shield_chest_t4" {
        item["category"] = json!("tool");
        item["max_stack"] = json!(1);
        item["armor"] = json!({"slot": "chest", "defense": 6, "max_durability": 360});
        return item;
    }
    let slot = match key {
        "armor_head" => "head",
        "armor_chest" => "chest",
        "armor_legs" => "legs",
        "armor_feet" => "boots",
        _ => return item,
    };
    item["category"] = json!("tool");
    item["max_stack"] = json!(1);
    item["armor"] = json!({"slot": slot, "defense": 0, "max_durability": 1});
    item
}

type Row = (
    String,
    u64,
    Vec<&'static str>,
    Vec<(&'static str, &'static str)>,
);

fn row(
    out: &str,
    count: u64,
    shape: &[&'static str],
    keys: &[(&'static str, &'static str)],
) -> Row {
    (out.to_owned(), count, shape.to_vec(), keys.to_vec())
}

fn rows() -> Vec<Row> {
    let mut rows = vec![
        row(
            "wire_mesh",
            2,
            &["W W", " W ", "W W"],
            &[("W", "wire_iron")],
        ),
        row(
            "lining_leather",
            1,
            &["H H", " B ", "H H"],
            &[("H", "tanned_leather"), ("B", "bone_shard")],
        ),
        row("lining_cloth", 1, &["C C", "C C"], &[("C", "cloth")]),
        row(
            "lining_wire_mesh",
            1,
            &["W W", " C "],
            &[("W", "wire_mesh"), ("C", "cloth")],
        ),
        row(
            "armor_head",
            1,
            &["CCC", "S S"],
            &[("C", "cloth"), ("S", "stick")],
        ),
        row(
            "armor_chest",
            1,
            &["S S", "CCC", "CCC"],
            &[("C", "cloth"), ("S", "stick")],
        ),
        row(
            "armor_legs",
            1,
            &["CSC", "C C", "C C"],
            &[("C", "cloth"), ("S", "stick")],
        ),
        row(
            "armor_feet",
            1,
            &["S S", "C C"],
            &[("C", "cloth"), ("S", "stick")],
        ),
        row(
            "armor_mod_step",
            1,
            &["WPW", " P "],
            &[("W", "wire_iron"), ("P", "plate_bronze")],
        ),
    ];
    // 扣件：两块料夹一根铁线。
    for (name, metal) in [
        ("plain", "iron_ingot"),
        ("bronze", "ingot_bronze"),
        ("steel", "ingot_steel"),
        ("titanium", "ingot_titanium"),
    ] {
        let out = format!("fastener_{name}");
        rows.push(row(&out, 2, &["MWM"], &[("M", metal), ("W", "wire_iron")]));
    }
    // 甲片：部位靠摆法区分，材料一铆一钉。
    let slots: [(&str, &[&str]); 4] = [
        ("head", &["MMM", " R "]),
        ("chest", &["MRM", "MMM"]),
        ("legs", &["MRM", "M M"]),
        ("feet", &["R R", "M M"]),
    ];
    for (material, item) in [
        ("leather", "tanned_leather"),
        ("bronze", "plate_bronze"),
        ("steel", "plate_steel"),
        ("titanium", "plate_titanium"),
    ] {
        for (slot, shape) in slots {
            let out = format!("plate_{slot}_{material}");
            // 头 2、胸 4、腿 3、脚 2 片，一次正好做够一件。
            let count = match slot {
                "chest" => 4,
                "legs" => 3,
                _ => 2,
            };
            rows.push(row(&out, count, shape, &[("M", item), ("R", "wire_iron")]));
        }
    }
    rows
}

/// 模块护甲部件配方。`exists` 判断物品键是否已登记，缺料的跳过。
pub fn armor_part_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows()
        .into_iter()
        .filter(|(out, _, _, keys)| exists(out) && keys.iter().all(|(_, i)| exists(i)))
        .map(|(out, count, shape, keys)| {
            let key: Map<String, Value> = keys
                .iter()
                .map(|(letter, item)| ((*letter).to_owned(), json!(item)))
                .collect();
            json!({"id": format!("{PROVISIONAL_PREFIX}armor_{out}"), "station": "workbench",
                "shape": shape, "key": key, "output": {"item": out, "count": count}})
        })
        .collect()
}
