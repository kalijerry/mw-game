//! 布局预设卡：拿卡点二、三级注谐机械臂，空卡记下臂上选的配方，记过的卡把配方套给臂，
//! 臂上已经是卡上的配方时再点一次，把卡擦成空卡。
//! 这里只看背包和臂上现在的配方；臂在哪、是几级由宿主查好再来问。单机与服务端共用。

use crate::wand::Edit;
use mw_items::{Inventory, ItemRegistry};

/// 预设卡的物品键（不带 `base:`）。
pub const CARD_ITEM: &str = "infusion_layout_card";
/// 卡上记录配方的物品数据键。
const CARD_KEY: &str = "arm.recipe";

/// 一次用卡的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardUse {
    /// 空卡记下了臂上的配方。
    Save(Edit, String),
    /// 把卡上的配方套给臂。
    Load(String),
    /// 臂上已是卡上的配方：擦掉卡。
    Clear(Edit),
    /// 空卡点了停着的臂，没东西可记。
    Nothing,
}

/// 这件物品是不是预设卡。
pub fn is_card(item: &str) -> bool {
    item.strip_prefix("base:").unwrap_or(item) == CARD_ITEM
}

/// 手持第 `slot` 格的卡点一台臂，臂上现在选的是 `recipe`。手里不是卡返回 `None`。
pub fn use_card(
    reg: &ItemRegistry,
    main: &Inventory,
    slot: usize,
    recipe: Option<&str>,
) -> Option<CardUse> {
    let card = main.get(slot).filter(|s| is_card(&reg.get(s.item).key))?;
    let saved = reg
        .entry(card, CARD_KEY)
        .and_then(|b| String::from_utf8(b).ok());
    Some(match (saved, recipe) {
        (Some(saved), Some(recipe)) if saved == recipe => {
            let stack = Some(reg.with_entry(card, CARD_KEY, None));
            CardUse::Clear(Edit { slot, stack })
        }
        (Some(saved), _) => CardUse::Load(saved),
        (None, Some(recipe)) => {
            let data = Some(recipe.as_bytes().to_vec());
            let stack = Some(reg.with_entry(card, CARD_KEY, data));
            CardUse::Save(Edit { slot, stack }, recipe.to_owned())
        }
        (None, None) => CardUse::Nothing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::ItemStack;

    #[test]
    fn card_saves_loads_and_clears() {
        let reg = ItemRegistry::from_json(
            r#"{"version":1,"items":[
                {"key":"base:infusion_layout_card","name":"预设卡","max_stack":16,"category":"other"}]}"#,
        )
        .unwrap();
        let id = reg.id("base:infusion_layout_card").unwrap();
        let mut inv = Inventory::new(1);
        inv.set(0, Some(ItemStack::new(id, 1)));
        assert_eq!(use_card(&reg, &inv, 0, None), Some(CardUse::Nothing));
        let Some(CardUse::Save(edit, saved)) = use_card(&reg, &inv, 0, Some("a")) else {
            panic!("空卡应当记下配方");
        };
        assert_eq!(saved, "a");
        inv.set(0, edit.stack);
        assert_eq!(
            use_card(&reg, &inv, 0, Some("b")),
            Some(CardUse::Load("a".into()))
        );
        assert_eq!(
            use_card(&reg, &inv, 0, None),
            Some(CardUse::Load("a".into()))
        );
        let Some(CardUse::Clear(edit)) = use_card(&reg, &inv, 0, Some("a")) else {
            panic!("同一配方再点一次应当擦卡");
        };
        inv.set(0, edit.stack);
        assert_eq!(use_card(&reg, &inv, 0, None), Some(CardUse::Nothing));
    }
}
