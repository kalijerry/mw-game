//! 电镀和阳极氧化的中间物品。配方在 `replaced/plating.rs` 和 `data/plating_chem.json`。

/// 中间物品：键名、显示名与颜色。
pub(super) const ITEMS: &[(&str, &str, u32)] = &[
    ("zinc_salt", "锌槽盐", 0xD8_DE_E4),
    ("nickel_salt", "镍槽盐", 0x6C_C8_8C),
    ("chrome_salt", "铬槽盐", 0xE0_7A_30),
    ("anodize_electrolyte", "氧化电解液", 0xD8_E8_F0),
    ("pickle_bath", "酸洗液", 0xC8_D8_60),
    ("spent_pickle", "酸洗废液", 0x8A_7A_34),
    ("iron_salt", "铁盐", 0x7C_B8_8A),
    ("galvanized_plate", "镀锌钢板", 0xB8_C4_CC),
    ("nickel_plated_plate", "镀镍钢板", 0xD0_C8_A8),
    ("chrome_roll", "镀铬辊", 0xE4_EC_F4),
    ("anodized_plate", "氧化铝板", 0x8C_A0_C8),
    ("chrome_sludge", "含铬污泥", 0x5A_7A_50),
    ("nickel_sludge", "含镍污泥", 0x5C_8A_6C),
];
