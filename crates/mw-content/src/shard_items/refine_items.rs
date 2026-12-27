//! 钛、硅提纯链、盐氯线和铀富集线的中间物品。配方在壳化工表 `shell_chem.json`，选矿那一步在 `ore_recipes`。

use std::collections::BTreeSet;

use serde_json::{json, Value};

/// 中间物品：键名、显示名与颜色。
const ITEMS: &[(&str, &str, u32)] = &[
    ("titanium_sand", "钛砂", 0x4A_43_3F),
    ("titanium_cake", "海绵钛坨", 0x6E_70_74),
    ("titanium_sponge", "海绵钛", 0x9A_A0_A6),
    ("magnesium", "镁", 0xD8_DC_D2),
    ("magnesium_chloride", "氯化镁", 0xE6_E2_D6),
    ("raw_silicon", "工业硅", 0x6E_72_78),
    ("polysilicon", "多晶硅", 0x8E_98_A8),
    ("quartz_crucible", "石英坩埚", 0xD8_DC_E4),
    ("chloride_residue", "氯化残渣", 0x8A_86_6A),
    ("yellowcake", "铀黄饼", 0xD8_C0_30),
    ("depleted_uranium", "贫铀", 0x55_5E_52),
    ("uranium_pellet", "铀燃料芯块", 0x3E_52_3A),
];

/// 追加物品表里还没有的中间物品。
pub(super) fn push_refine_items(
    items: &mut Vec<Value>,
    shell_keys: &mut BTreeSet<String>,
    is_known: &impl Fn(&str) -> bool,
) {
    for &(key, name, color) in ITEMS {
        if !is_known(key) && shell_keys.insert(key.to_owned()) {
            items.push(json!({"key": key, "name": name, "category": "material",
                "max_stack": super::DEFAULT_STACK, "color": color}));
        }
    }
}
