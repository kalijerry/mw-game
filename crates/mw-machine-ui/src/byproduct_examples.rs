//! 典型矿石与化工副产物闭环示例图谱。

use crate::byproduct_atlas::{ByproductAtlas, ByproductEdge, ResourceRef};

/// 构造包含 6 种典型矿石/化工副产闭环示例的默认图谱。
pub fn typical_byproduct_atlas() -> ByproductAtlas {
    ByproductAtlas::from_recipes([
        ByproductEdge {
            recipe_id: 1,
            label: "矿渣碎选回收".into(),
            inputs: vec![ResourceRef::item("mineral_slag")],
            outputs: vec![
                ResourceRef::item("iron_dust"),
                ResourceRef::item("silica_dust"),
            ],
            byproducts: vec![ResourceRef::item("inert_cinder")],
            fluid_direct: true,
        },
        ByproductEdge {
            recipe_id: 2,
            label: "酸雾冷凝回流".into(),
            inputs: vec![ResourceRef::fluid("acid_mist")],
            outputs: vec![ResourceRef::fluid("dilute_acid")],
            byproducts: vec![],
            fluid_direct: true,
        },
        ByproductEdge {
            recipe_id: 3,
            label: "稀酸浸出矿石".into(),
            inputs: vec![ResourceRef::fluid("dilute_acid")],
            outputs: vec![ResourceRef::item("copper_concentrate")],
            byproducts: vec![ResourceRef::fluid("acid_mist")],
            fluid_direct: true,
        },
        ByproductEdge {
            recipe_id: 4,
            label: "硫粉氧化制酸".into(),
            inputs: vec![ResourceRef::item("sulfur_dust")],
            outputs: vec![ResourceRef::fluid("industrial_acid")],
            byproducts: vec![],
            fluid_direct: true,
        },
        ByproductEdge {
            recipe_id: 5,
            label: "酸洗去硫回流".into(),
            inputs: vec![ResourceRef::fluid("industrial_acid")],
            outputs: vec![ResourceRef::item("clean_ore")],
            byproducts: vec![ResourceRef::item("sulfur_dust")],
            fluid_direct: true,
        },
        ByproductEdge {
            recipe_id: 6,
            label: "浓盐卤蒸发结晶".into(),
            inputs: vec![ResourceRef::fluid("brine_tail")],
            outputs: vec![
                ResourceRef::item("coarse_salt"),
                ResourceRef::fluid("pure_water"),
            ],
            byproducts: vec![],
            fluid_direct: true,
        },
        ByproductEdge {
            recipe_id: 7,
            label: "冶炼灰渣静选".into(),
            inputs: vec![ResourceRef::item("smelt_ash")],
            outputs: vec![ResourceRef::item("fine_copper")],
            byproducts: vec![ResourceRef::item("inert_cinder")],
            fluid_direct: true,
        },
        ByproductEdge {
            recipe_id: 8,
            label: "废催化剂再生".into(),
            inputs: vec![ResourceRef::item("spent_catalyst")],
            outputs: vec![ResourceRef::item("active_catalyst")],
            byproducts: vec![],
            fluid_direct: true,
        },
        ByproductEdge {
            recipe_id: 9,
            label: "催化反应釜合成".into(),
            inputs: vec![ResourceRef::item("active_catalyst")],
            outputs: vec![ResourceRef::fluid("refined_solvent")],
            byproducts: vec![ResourceRef::item("spent_catalyst")],
            fluid_direct: true,
        },
    ])
}
