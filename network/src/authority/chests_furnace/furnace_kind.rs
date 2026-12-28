//! 纯底座熔炉类型分流与耗时倍率规则。
//!
//! 通用熔炉（`base:furnace`）默认映射到 [`FurnaceKind::Standard`]，与既有熔炉存档完全兼容。
//! 高速炼矿炉（`Blast`）仅接受矿石、粗矿与金属废料，高速烤食炉（`Smoker`）仅接受生食，
//! 二者均以 2× 速度烧炼（确定性整数除 2，最少 1ms）。
//!
//! 未接线道具核查说明（保留既有物品与配方编号顺序，不改主题 JSON 顺序）：
//! - `crates/mw-sandbox/data/themes/kitchen.json`：`cookware_steamer`、`cookware_icebox`
//!   在纯底座仅保留配方定义，尚无对应交互逻辑；
//! - `crates/mw-sandbox/data/themes/village.json`：`village_invite`
//!   在纯底座仅保留配方定义，尚无对应村民事件触发逻辑。

/// 纯底座熔炉类型。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(in crate::authority) enum FurnaceKind {
    /// 通用熔炉（`base:furnace`），接受全部有效输入，1× 速度。
    #[default]
    Standard,
    /// 高速炼矿炉（`base:blast_furnace`），仅接受矿石、粗矿与金属废料，2× 速度。
    Blast,
    /// 高速烤食炉（`base:smoker`），仅接受生食，2× 速度。
    Smoker,
}

const RAW_ORES: &[&str] = &[
    "raw_ore",
    "raw_copper",
    "raw_iron",
    "raw_tin",
    "raw_zinc",
    "raw_nickel",
    "raw_gold",
    "raw_silver",
    "raw_lead",
    "raw_tungsten",
];

const RAW_FOODS: &[&str] = &[
    "raw_fish",
    "raw_meat",
    "raw_pork",
    "raw_beef",
    "raw_chicken",
    "raw_mutton",
    "raw_rabbit",
    "raw_venison",
    "raw_kelp",
    "raw_potato",
    "egg",
];

impl FurnaceKind {
    /// 返回炉型对应的纯底座方块名。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) const fn block_name(self) -> &'static str {
        match self {
            Self::Standard => "base:furnace",
            Self::Blast => "base:blast_furnace",
            Self::Smoker => "base:smoker",
        }
    }

    /// 由方块名解析炉型，兼容既有 `base:furnace` 及其升级档位。
    ///
    /// 未知方块或非 `base:` 命名空间返回 `None`。
    pub(in crate::authority) fn from_block_name(name: &str) -> Option<Self> {
        match name {
            "base:furnace" | "furnace" | "base:furnace_t2" | "furnace_t2" | "base:furnace_t3"
            | "furnace_t3" => Some(Self::Standard),
            "base:blast_furnace" | "blast_furnace" => Some(Self::Blast),
            "base:smoker" | "smoker" => Some(Self::Smoker),
            _ => None,
        }
    }

    /// 判断给定物品键是否允许放入当前炉型。
    ///
    /// 空字符串或纯空白键一律拒绝；`Standard` 接受其余全部物品；
    /// `Blast` 仅接受矿石/粗矿/金属废料；`Smoker` 仅接受生食。
    pub(in crate::authority) fn accepts_input(self, item_key: &str) -> bool {
        let key = item_key.trim();
        if key.is_empty() {
            return false;
        }
        let bare = key.strip_prefix("base:").unwrap_or(key);
        match self {
            Self::Standard => true,
            Self::Blast => is_blast_input(bare),
            Self::Smoker => is_raw_food(bare),
        }
    }

    /// 计算当前炉型的实际烧炼/烤制耗时（毫秒）。
    ///
    /// `Blast` 与 `Smoker` 为 `Standard` 的一半（2× 速度），采用确定性整数除法且最少 1ms。
    pub(in crate::authority) const fn cook_duration_ms(self, base_ms: u64) -> u64 {
        let raw = match self {
            Self::Standard => base_ms,
            Self::Blast | Self::Smoker => base_ms / 2,
        };
        if raw == 0 {
            1
        } else {
            raw
        }
    }
}

fn is_blast_input(bare: &str) -> bool {
    if bare.ends_with("_ore") || bare.starts_with("ore_") {
        return true;
    }
    if bare.ends_with("_scrap") || bare.starts_with("scrap_") {
        return true;
    }
    RAW_ORES.contains(&bare)
}

fn is_raw_food(bare: &str) -> bool {
    RAW_FOODS.contains(&bare)
}

#[cfg(test)]
mod tests {
    use super::FurnaceKind;

    #[test]
    fn block_name_round_trip_and_compat() {
        assert_eq!(FurnaceKind::Standard.block_name(), "base:furnace");
        assert_eq!(FurnaceKind::Blast.block_name(), "base:blast_furnace");
        assert_eq!(FurnaceKind::Smoker.block_name(), "base:smoker");

        for kind in [
            FurnaceKind::Standard,
            FurnaceKind::Blast,
            FurnaceKind::Smoker,
        ] {
            assert_eq!(FurnaceKind::from_block_name(kind.block_name()), Some(kind));
        }
        assert_eq!(
            FurnaceKind::from_block_name("furnace"),
            Some(FurnaceKind::Standard)
        );
        assert_eq!(
            FurnaceKind::from_block_name("base:furnace_t2"),
            Some(FurnaceKind::Standard)
        );
        assert_eq!(
            FurnaceKind::from_block_name("base:furnace_t3"),
            Some(FurnaceKind::Standard)
        );
        assert_eq!(
            FurnaceKind::from_block_name("blast_furnace"),
            Some(FurnaceKind::Blast)
        );
        assert_eq!(
            FurnaceKind::from_block_name("smoker"),
            Some(FurnaceKind::Smoker)
        );
        assert_eq!(FurnaceKind::from_block_name("other:furnace"), None);
        assert_eq!(FurnaceKind::from_block_name("base:chest"), None);
        assert_eq!(FurnaceKind::from_block_name(""), None);
    }

    #[test]
    fn default_kind_is_standard() {
        assert_eq!(FurnaceKind::default(), FurnaceKind::Standard);
    }

    #[test]
    fn blast_accepts_only_ores_raw_ores_and_metal_scrap() {
        for item in [
            "copper_ore",
            "iron_ore",
            "tin_ore",
            "zinc_ore",
            "nickel_ore",
            "ore_sulfur",
            "ore_tungsten",
            "raw_ore",
            "raw_iron",
            "raw_copper",
            "iron_scrap",
            "scrap_metal",
            "base:iron_ore",
        ] {
            assert!(
                FurnaceKind::Blast.accepts_input(item),
                "Blast should accept {item}"
            );
            assert!(
                FurnaceKind::Standard.accepts_input(item),
                "Standard should accept {item}"
            );
            assert!(
                !FurnaceKind::Smoker.accepts_input(item),
                "Smoker must reject {item}"
            );
        }

        for item in [
            "raw_fish",
            "raw_meat",
            "cooked_fish",
            "sand",
            "cobblestone",
            "oak_log",
            "unknown_item",
            "",
            "   ",
        ] {
            assert!(
                !FurnaceKind::Blast.accepts_input(item),
                "Blast must reject {item}"
            );
        }
    }

    #[test]
    fn smoker_accepts_only_raw_food() {
        for item in [
            "raw_fish",
            "raw_meat",
            "raw_beef",
            "raw_pork",
            "raw_chicken",
            "raw_mutton",
            "raw_potato",
            "egg",
            "base:raw_fish",
        ] {
            assert!(
                FurnaceKind::Smoker.accepts_input(item),
                "Smoker should accept {item}"
            );
            assert!(
                FurnaceKind::Standard.accepts_input(item),
                "Standard should accept {item}"
            );
            assert!(
                !FurnaceKind::Blast.accepts_input(item),
                "Blast must reject {item}"
            );
        }

        for item in [
            "cooked_fish",
            "roast_meat",
            "berry",
            "iron_ore",
            "iron_scrap",
            "sand",
            "oak_log",
            "unknown_item",
            "raw_unknown",
            "",
            "   ",
        ] {
            assert!(
                !FurnaceKind::Smoker.accepts_input(item),
                "Smoker must reject {item}"
            );
        }
    }

    #[test]
    fn standard_accepts_non_empty_and_rejects_blank() {
        for item in ["sand", "oak_log", "iron_ore", "raw_fish", "unknown_item"] {
            assert!(FurnaceKind::Standard.accepts_input(item));
        }
        assert!(!FurnaceKind::Standard.accepts_input(""));
        assert!(!FurnaceKind::Standard.accepts_input("  "));
    }

    #[test]
    fn cook_duration_doubles_speed_with_one_ms_floor() {
        assert_eq!(FurnaceKind::Standard.cook_duration_ms(10_000), 10_000);
        assert_eq!(FurnaceKind::Blast.cook_duration_ms(10_000), 5_000);
        assert_eq!(FurnaceKind::Smoker.cook_duration_ms(10_000), 5_000);

        assert_eq!(FurnaceKind::Standard.cook_duration_ms(1), 1);
        assert_eq!(FurnaceKind::Blast.cook_duration_ms(3), 1);
        assert_eq!(FurnaceKind::Smoker.cook_duration_ms(2), 1);
        assert_eq!(FurnaceKind::Blast.cook_duration_ms(1), 1);
        assert_eq!(FurnaceKind::Smoker.cook_duration_ms(1), 1);

        assert_eq!(FurnaceKind::Standard.cook_duration_ms(0), 1);
        assert_eq!(FurnaceKind::Blast.cook_duration_ms(0), 1);
        assert_eq!(FurnaceKind::Smoker.cook_duration_ms(0), 1);
    }
}
