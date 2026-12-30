//! 纯底座熔炉类型分流规则的权威端重导出（单一规则源位于 `mw_mod_containers::FurnaceKind`）。
//!
//! 未接线道具核查说明（保留既有物品与配方编号顺序，不改主题 JSON 顺序）：
//! - `crates/mw-sandbox/data/themes/kitchen.json`：`cookware_steamer`、`cookware_icebox`
//!   在纯底座仅保留配方定义，尚无对应交互逻辑；
//! - `crates/mw-sandbox/data/themes/village.json`：`village_invite`
//!   在纯底座仅保留配方定义，尚无对应村民事件触发逻辑。

pub(in crate::authority) use mw_mod_containers::FurnaceKind;

#[cfg(test)]
mod tests {
    use super::FurnaceKind;

    #[test]
    fn block_name_round_trip_lit_and_compat() {
        assert_eq!(FurnaceKind::Standard.block_name(), "base:furnace");
        assert_eq!(FurnaceKind::Standard.lit_block_name(), "base:furnace_lit");
        assert_eq!(FurnaceKind::Blast.block_name(), "base:blast_furnace");
        assert_eq!(
            FurnaceKind::Blast.lit_block_name(),
            "base:blast_furnace_lit"
        );
        assert_eq!(FurnaceKind::Smoker.block_name(), "base:smoker");
        assert_eq!(FurnaceKind::Smoker.lit_block_name(), "base:smoker_lit");

        for kind in FurnaceKind::ALL {
            assert_eq!(FurnaceKind::from_block_name(kind.block_name()), Some(kind));
            assert_eq!(
                FurnaceKind::from_block_name(kind.lit_block_name()),
                Some(kind)
            );
            assert!(FurnaceKind::is_lit_block(kind.lit_block_name()));
            assert!(!FurnaceKind::is_lit_block(kind.block_name()));
        }
        assert_eq!(
            FurnaceKind::from_block_name("base:furnace_t2"),
            Some(FurnaceKind::Standard)
        );
        assert_eq!(FurnaceKind::from_block_name("other:furnace"), None);
        assert_eq!(FurnaceKind::from_block_name("base:chest"), None);
    }

    #[test]
    fn blast_and_smoker_filter_and_double_speed_and_fuel() {
        for item in ["iron_ore", "raw_iron", "iron_scrap", "base:copper_ore"] {
            assert!(FurnaceKind::Blast.accepts_input(item), "{item}");
            assert!(!FurnaceKind::Smoker.accepts_input(item), "{item}");
        }
        for item in ["raw_fish", "raw_meat", "raw_beef", "egg", "base:raw_fish"] {
            assert!(FurnaceKind::Smoker.accepts_input(item), "{item}");
            assert!(!FurnaceKind::Blast.accepts_input(item), "{item}");
        }
        assert!(!FurnaceKind::Blast.accepts_input("sand"));
        assert!(!FurnaceKind::Smoker.accepts_input("cooked_fish"));
        assert!(!FurnaceKind::Standard.accepts_input("  "));
        assert_eq!(FurnaceKind::Standard.cook_duration_ms(4_000), 4_000);
        assert_eq!(FurnaceKind::Blast.cook_duration_ms(4_000), 2_000);
        assert_eq!(FurnaceKind::Smoker.cook_duration_ms(3_000), 1_500);
        assert_eq!(FurnaceKind::Blast.cook_duration_ms(1), 1);
        assert_eq!(FurnaceKind::Standard.fuel_rate(), 1);
        assert_eq!(FurnaceKind::Blast.fuel_rate(), 2);
        assert_eq!(FurnaceKind::Smoker.fuel_rate(), 2);
    }
}
