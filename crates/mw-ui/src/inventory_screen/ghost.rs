//! 合成格半透明虚影配方（`GhostRecipe`）：当配方缺料或部分填料时，
//! 在对应空合成格绘制半透明原料图标，引导玩家补放；放入真物品、清空或关窗后自动消退。

use mw_items::fill_plan::{recipe_layout, SlotDeficit};
use mw_items::player::GRID_SLOTS;
use mw_items::{Inventory, ItemId, ItemRegistry, PlayerInv, Recipe};

use super::InventoryScreen;
use crate::draw::{Color, DrawList};
use crate::slots::{Region, SlotPanel};
use crate::theme::{ACCENT, WARN};

/// 合成格虚影覆盖层：只保存待补齐的空槽位目标物品。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GhostRecipe {
    pub recipe_id: String,
    pub dim: usize,
    pub slots: [Option<ItemId>; GRID_SLOTS],
}

impl GhostRecipe {
    /// 根据缺料明细为对应合成格构造虚影；无缺口时返回 `None`。
    pub fn from_deficits(recipe: &Recipe, dim: usize, deficits: &[SlotDeficit]) -> Option<Self> {
        if deficits.is_empty() || recipe_layout(recipe, dim).is_none() {
            return None;
        }
        let mut slots = [None; GRID_SLOTS];
        let mut any = false;
        for d in deficits {
            if d.grid_slot < GRID_SLOTS {
                slots[d.grid_slot] = Some(d.item);
                any = true;
            }
        }
        any.then(|| Self {
            recipe_id: recipe.id.clone(),
            dim,
            slots,
        })
    }

    /// 玩家向合成格放入对应真物品后清除该格虚影；全部补齐后返回 `false`。
    pub fn sync_with_grid(&mut self, grid: &Inventory) -> bool {
        let mut any = false;
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let Some(item) = *slot else { continue };
            if grid
                .get(i)
                .is_some_and(|s| s.item == item && s.data.is_none())
            {
                *slot = None;
            } else {
                any = true;
            }
        }
        any
    }

    /// 是否仍有至少一格待补齐的虚影槽。
    pub fn has_slots(&self) -> bool {
        self.slots.iter().any(Option::is_some)
    }

    /// 在空合成格上绘制半透明虚影图标与提示框。
    pub(crate) fn draw(
        &self,
        reg: &ItemRegistry,
        view: &SlotPanel,
        grid: &Inventory,
        out: &mut DrawList,
    ) {
        let tint = out.look.text(WARN).with_alpha(48);
        let border = out.look.text(ACCENT).with_alpha(150);
        for &(rect, target) in &view.slots {
            if target.region != Region::Grid || target.index >= GRID_SLOTS {
                continue;
            }
            if grid.get(target.index).is_some() {
                continue;
            }
            let Some(item) = self.slots[target.index] else {
                continue;
            };
            out.fill(rect.inset(2.0), tint);
            out.frame(rect.inset(1.0), border, 1.0);
            let color = Color::rgb(reg.get(item).color).with_alpha(115);
            out.item(rect.inset(4.0), item, color);
        }
    }
}

impl InventoryScreen {
    /// 当前合成格虚影覆盖层（测试与外部查询用）。
    pub fn ghost_recipe(&self) -> Option<&GhostRecipe> {
        self.ghost.as_ref()
    }

    /// 手动清除合成格虚影。
    pub fn clear_ghost(&mut self) {
        self.ghost = None;
    }

    /// 同步虚影与当前合成格状态，全部放入真物品后自动消退。
    pub(crate) fn sync_ghost(&mut self, player: &PlayerInv) {
        if let Some(g) = self.ghost.as_mut() {
            if !g.sync_with_grid(&player.grid) {
                self.ghost = None;
            }
        }
    }

    /// 在合成格绘制完成后叠画半透明虚影。
    pub(crate) fn draw_ghost(
        &self,
        reg: &ItemRegistry,
        view: &SlotPanel,
        grid: &Inventory,
        out: &mut DrawList,
    ) {
        if let Some(g) = &self.ghost {
            g.draw(reg, view, grid, out);
        }
    }
}
