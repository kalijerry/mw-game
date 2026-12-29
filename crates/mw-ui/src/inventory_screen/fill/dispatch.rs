//! 从 `inventory_screen/fill.rs` 拆出：跨界面填料预览与 `+` 动作分发。

use super::*;

/// 为当前界面计算配方页每张卡片的填料预览（兼容编码终端、库网终端、背包与加工机器）。
pub(crate) fn fill_previews_for(
    screen: &crate::ui::Screen,
    machine: Option<&dyn crate::machine::MachineModel>,
    full_recipes: &mw_items::RecipeRegistry,
    data: &Data,
    player: &PlayerInv,
    page: &crate::recipe_window::Page,
    extra: &[mw_items::fill_plan::ContainerSnap],
) -> Vec<Option<FillPreview>> {
    match screen {
        crate::ui::Screen::Pattern(_) => page
            .cards
            .iter()
            .map(|c| {
                data.recipes
                    .get(c.recipe.as_ref()?)
                    .map(|_| FillPreview::ready())
            })
            .collect(),
        crate::ui::Screen::Vault(s) => page
            .cards
            .iter()
            .map(|c| s.fill_preview(data, player, data.recipes.get(c.recipe.as_ref()?)?))
            .collect(),
        crate::ui::Screen::Inventory(s) => page
            .cards
            .iter()
            .map(|c| {
                s.fill_preview_with(data, player, data.recipes.get(c.recipe.as_ref()?)?, extra)
            })
            .collect(),
        crate::ui::Screen::Machine(_) => {
            let Some(pick) = machine.and_then(|m| m.recipes()) else {
                return Vec::new();
            };
            page.cards
                .iter()
                .map(|c| {
                    let id = crate::machine_recipe::match_card(full_recipes, c, &pick)?;
                    Some(FillPreview::for_machine(pick.current == Some(id)))
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

/// 处理配方卡片 `+` 按钮点击：返回 `(是否关闭配方窗口, 产生的界面动作)`。
pub(crate) fn fill_card_action(
    screen: &mut crate::ui::Screen,
    page: &crate::recipe_window::Page,
    i: usize,
    mode: FillMode,
    data: &Data,
    player: &PlayerInv,
    extra: &[mw_items::fill_plan::ContainerSnap],
) -> (bool, Vec<UiAction>) {
    let Some(recipe) = page
        .cards
        .get(i)
        .and_then(|c| c.recipe.as_ref())
        .and_then(|id| data.recipes.get(id))
    else {
        return (false, Vec::new());
    };
    match screen {
        crate::ui::Screen::Pattern(s) => (true, s.fill_recipe(recipe)),
        crate::ui::Screen::Vault(s) => {
            let actions = s.fill_recipe(data, player, recipe, mode);
            (!actions.is_empty(), actions)
        }
        crate::ui::Screen::Inventory(s) => {
            let actions = s.fill_with(data, player, recipe, mode, extra);
            (!actions.is_empty() || s.ghost_recipe().is_some(), actions)
        }
        _ => (false, Vec::new()),
    }
}
