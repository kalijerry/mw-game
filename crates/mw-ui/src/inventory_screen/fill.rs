//! 基于 `mw_items::fill_plan` 的原子配方填料预览、缺料高亮计算与 `UiAction::FillRecipe` 触发。
//! 不再模拟逐格鼠标点击，不依赖光标是否为空，满包无法归还时干净中止。

use mw_items::fill_plan::{
    available_counts, max_batches, plan_fill, FillError, FillMode, FillSnapshot, SlotDeficit,
};
use mw_items::{PlayerInv, Recipe};

use super::ghost::GhostRecipe;
use super::InventoryScreen;
use crate::action::UiAction;
use crate::input::{Button, Modifiers};
use crate::ui_audio::UiSound;
use crate::Data;

/// 一条配方此刻在当前合成格中的可填状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillState {
    Ready,
    /// 部分原料可用，可 `Alt+点击` 填入已有部分并显示虚影。
    Partial,
    /// 材料不足（无可用原料或未达完整批次）。
    Blocked,
    /// 合成格太小，需要 3×3 工作台。
    NeedsBench,
    /// 背包与行囊已满，无法安全归还合成格无关物品。
    InventoryFull,
}

/// 悬停 `+` 按钮时的完整预览结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FillPreview {
    pub state: FillState,
    /// 当前最多可做的完整批次数。
    pub batches: u32,
    /// 缺失的配方槽位（含精确 `have / need`）。
    pub slot_deficits: Vec<SlotDeficit>,
    /// 缺失但可由当前库存直出子配方连锁合成的槽位下标。
    pub chain_craftable_slots: Vec<usize>,
    /// 打开加工机器时，`Some(true)` 表示已选中此配方，`Some(false)` 表示点击直接选中。
    pub machine_selected: Option<bool>,
}

impl FillPreview {
    /// 供蓝图编码终端等无库存约束场景复用的“就绪”预览。
    pub fn ready() -> Self {
        Self {
            state: FillState::Ready,
            batches: 1,
            slot_deficits: Vec::new(),
            chain_craftable_slots: Vec::new(),
            machine_selected: None,
        }
    }

    /// 供加工机器窗口复用的“选为配方”预览。
    pub fn for_machine(selected: bool) -> Self {
        Self {
            machine_selected: Some(selected),
            ..Self::ready()
        }
    }
}

/// 根据点击按键与修饰键解析原子填料模式；右键返回 `None`（由调用方展开快捷菜单）。
pub(crate) fn mode_for_press(button: Button, mods: Modifiers) -> Option<FillMode> {
    if button != Button::Left {
        return None;
    }
    if mods.ctrl && mods.shift {
        Some(FillMode::TopUpMissing)
    } else if mods.shift {
        Some(FillMode::MaxBatch)
    } else if mods.alt {
        Some(FillMode::Partial)
    } else {
        Some(FillMode::Once)
    }
}

/// 检查缺料槽位是否能由当前可用库存直接合出其子配方（只读提示，不执行连锁扣料）。
fn find_chain_craftable(
    data: &Data,
    snap: &FillSnapshot<'_>,
    deficits: &[SlotDeficit],
) -> Vec<usize> {
    if deficits.is_empty() {
        return Vec::new();
    }
    let avail = available_counts(data.items, snap);
    let mut out = Vec::new();
    for d in deficits {
        let can = data.recipes.makers(d.item).into_iter().any(|sub| {
            sub.is_grid()
                && !sub.ingredients().is_empty()
                && sub
                    .ingredients()
                    .iter()
                    .all(|need| avail.get(&need.item).copied().unwrap_or(0) >= need.count)
        });
        if can {
            out.push(d.grid_slot);
        }
    }
    out
}

impl InventoryScreen {
    /// 计算配方在当前合成格与随身库存下的完整预览（非合成格配方返回 `None`）。
    pub fn fill_preview(
        &self,
        data: &Data,
        player: &PlayerInv,
        recipe: &Recipe,
    ) -> Option<FillPreview> {
        if !recipe.is_grid() {
            return None;
        }
        let dim = u8::try_from(self.dim).unwrap_or(2);
        let snap = FillSnapshot::from_player(player, &[]);
        let batches = match max_batches(data.items, &snap, recipe, dim) {
            Ok(n) => n,
            Err(FillError::NeedsWorkbench) => {
                return Some(FillPreview {
                    state: FillState::NeedsBench,
                    batches: 0,
                    slot_deficits: Vec::new(),
                    chain_craftable_slots: Vec::new(),
                    machine_selected: None,
                });
            }
            Err(_) => return None,
        };
        match plan_fill(data.items, &snap, recipe, dim, FillMode::Once) {
            Ok(_) => Some(FillPreview {
                state: FillState::Ready,
                batches,
                slot_deficits: Vec::new(),
                chain_craftable_slots: Vec::new(),
                machine_selected: None,
            }),
            Err(FillError::InventoryFull { .. }) => Some(FillPreview {
                state: FillState::InventoryFull,
                batches,
                slot_deficits: Vec::new(),
                chain_craftable_slots: Vec::new(),
                machine_selected: None,
            }),
            Err(FillError::MissingIngredients { deficits }) => {
                let partial_ok =
                    plan_fill(data.items, &snap, recipe, dim, FillMode::Partial).is_ok();
                let chain = find_chain_craftable(data, &snap, &deficits);
                Some(FillPreview {
                    state: if partial_ok {
                        FillState::Partial
                    } else {
                        FillState::Blocked
                    },
                    batches: 0,
                    slot_deficits: deficits,
                    chain_craftable_slots: chain,
                    machine_selected: None,
                })
            }
            Err(FillError::NeedsWorkbench) => Some(FillPreview {
                state: FillState::NeedsBench,
                batches: 0,
                slot_deficits: Vec::new(),
                chain_craftable_slots: Vec::new(),
                machine_selected: None,
            }),
            Err(FillError::UnsupportedRecipe) => None,
        }
    }

    /// 触发原子配方填料：产出 `UiAction::FillRecipe` 并在缺料/部分填料时设置 `GhostRecipe`。
    /// 全程不依赖光标是否为空，满包时干净中止不丢物。
    pub(crate) fn fill(
        &mut self,
        data: &Data,
        player: &PlayerInv,
        recipe: &Recipe,
        mode: FillMode,
    ) -> Vec<UiAction> {
        if !recipe.is_grid() {
            return Vec::new();
        }
        let dim = u8::try_from(self.dim).unwrap_or(2);
        let snap = FillSnapshot::from_player(player, &[]);
        match plan_fill(data.items, &snap, recipe, dim, mode) {
            Ok(plan) => {
                self.ghost = GhostRecipe::from_deficits(recipe, self.dim, &plan.deficits);
                self.sounds.push(UiSound::Click);
                vec![UiAction::FillRecipe {
                    recipe_id: recipe.id.clone(),
                    dim,
                    mode,
                }]
            }
            Err(FillError::MissingIngredients { deficits }) => {
                // 点击缺料配方时在合成格显示半透明虚影，同时通知宿主尝试从可达邻近容器补料。
                self.ghost = GhostRecipe::from_deficits(recipe, self.dim, &deficits);
                self.sounds.push(UiSound::Click);
                vec![UiAction::FillRecipe {
                    recipe_id: recipe.id.clone(),
                    dim,
                    mode,
                }]
            }
            Err(FillError::InventoryFull { .. }) => {
                self.ghost = None;
                self.sounds.push(UiSound::Denied);
                Vec::new()
            }
            Err(FillError::NeedsWorkbench | FillError::UnsupportedRecipe) => {
                self.sounds.push(UiSound::Denied);
                Vec::new()
            }
        }
    }
}

/// 为当前界面计算配方页每张卡片的填料预览（兼容编码终端、库网终端、背包与加工机器）。
pub(crate) fn fill_previews_for(
    screen: &crate::ui::Screen,
    machine: Option<&dyn crate::machine::MachineModel>,
    full_recipes: &mw_items::RecipeRegistry,
    data: &Data,
    player: &PlayerInv,
    page: &crate::recipe_window::Page,
) -> Vec<Option<FillPreview>> {
    match screen {
        crate::ui::Screen::Pattern(_) => page
            .cards
            .iter()
            .map(|c| {
                let has_item_recipe = c
                    .recipe
                    .as_ref()
                    .is_some_and(|id| data.recipes.get(id).is_some());
                (has_item_recipe || (!c.inputs.is_empty() && !c.outputs.is_empty()))
                    .then(FillPreview::ready)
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
            .map(|c| s.fill_preview(data, player, data.recipes.get(c.recipe.as_ref()?)?))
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
) -> (bool, Vec<UiAction>) {
    let Some(card) = page.cards.get(i) else {
        return (false, Vec::new());
    };
    if let crate::ui::Screen::Pattern(s) = screen {
        if let Some(recipe) = card.recipe.as_ref().and_then(|id| data.recipes.get(id)) {
            return (true, s.fill_recipe(recipe));
        }
        if !card.inputs.is_empty() && !card.outputs.is_empty() {
            return (true, s.fill_card(card));
        }
        return (false, Vec::new());
    }
    let Some(recipe) = card.recipe.as_ref().and_then(|id| data.recipes.get(id)) else {
        return (false, Vec::new());
    };
    match screen {
        crate::ui::Screen::Vault(s) => {
            let actions = s.fill_recipe(data, player, recipe, mode);
            (!actions.is_empty(), actions)
        }
        crate::ui::Screen::Inventory(s) => {
            let actions = s.fill(data, player, recipe, mode);
            (!actions.is_empty() || s.ghost_recipe().is_some(), actions)
        }
        _ => (false, Vec::new()),
    }
}
