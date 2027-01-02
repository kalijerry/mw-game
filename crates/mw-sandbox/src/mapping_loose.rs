//! 平缓地表松散层方块的无掉落判定（对应 `base:loose_{grass,dirt,gravel,snow}_{1..=7}`）。

/// 判断方块是否明确配置为破坏无掉落。
pub fn is_no_drop(block: &str) -> bool {
    crate::mapping::NO_DROP_BLOCKS.contains(&block)
        || crate::camping::is_cake(block)
        || is_loose_layer(block)
}

/// 判断方块是否为平缓地表的 1/8..7/8 松散表层（与 `base:snow_layer` 一样破坏无掉落）。
pub fn is_loose_layer(block: &str) -> bool {
    let Some(rest) = block.strip_prefix("base:loose_") else {
        return false;
    };
    let Some((material, layer)) = rest.rsplit_once('_') else {
        return false;
    };
    matches!(material, "grass" | "dirt" | "gravel" | "snow")
        && matches!(layer, "1" | "2" | "3" | "4" | "5" | "6" | "7")
}

#[cfg(test)]
mod tests {
    use crate::mapping::{drop_rule_for_block, is_no_drop, DropRule};

    #[test]
    fn loose_layers_are_no_drop_and_preserve_neighbors() {
        let (items, _) = crate::builtin().unwrap();
        for material in ["grass", "dirt", "gravel", "snow"] {
            for layer in 1..=7 {
                let name = format!("base:loose_{material}_{layer}");
                assert!(is_no_drop(&name), "{name}");
                assert_eq!(drop_rule_for_block(&items, &name), DropRule::None, "{name}");
            }
        }
        assert!(!is_no_drop("base:loose_grass_8"));
        assert!(!is_no_drop("base:grass"));
    }
}
