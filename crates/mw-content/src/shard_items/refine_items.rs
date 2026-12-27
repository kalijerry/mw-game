//! 钛、硅提纯链、盐氯线和铀富集线的中间物品，以及七档机壳、控制板和驱动件的半成品。配方在壳化工表 `shell_chem.json`，选矿那一步在 `ore_recipes`。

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
    // 七档机壳：包铂、压坯、烧结、精锻，再浸渗星际微粒。
    ("tungsten_platinum_powder", "铂包钨粉", 0x9C_9E_A8),
    ("tungsten_platinum_green", "钨铂生坯", 0x7E_80_8C),
    ("tungsten_platinum_billet", "钨铂烧结坯", 0xB0_A8_A0),
    ("tungsten_platinum_shell", "钨铂外壳", 0xC4_CC_D8),
    // 七档控制板的陶瓷基板。
    ("ceramic_green", "陶瓷生片", 0xE4_DC_CC),
    ("ceramic_substrate", "陶瓷基板", 0xF0_F0_EC),
    // 七档驱动件的转子。
    ("rotor_blank", "定向转子坯", 0x8A_8C_9C),
    ("rotor_ground", "精磨转子", 0xBC_C4_D4),
    ("yellowcake", "铀黄饼", 0xD8_C0_30),
    ("depleted_uranium", "贫铀", 0x55_5E_52),
    ("uranium_pellet", "铀燃料芯块", 0x3E_52_3A),
    ("high_level_waste", "高放残渣", 0x6A_3A_2E),
    ("vitrified_waste", "玻璃固化块", 0x2E_5A_50),
    ("lithium_target", "锂靶", 0xC8_B8_D8),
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
