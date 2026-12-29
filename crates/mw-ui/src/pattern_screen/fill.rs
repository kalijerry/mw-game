//! 工艺卡编码终端的配方填入：兼容物品配方与带流体/超九格原料的配方卡片。

use super::*;

impl PatternScreen {
    /// 按一条查到的配方填好：手工与工作台配方进合成模式，设备配方进加工模式。
    pub fn fill_recipe(&mut self, recipe: &Recipe) -> Vec<UiAction> {
        let mut cells = PatternCells {
            processing: recipe.station != "hand" && recipe.station != "workbench",
            ..PatternCells::default()
        };
        match &recipe.kind {
            mw_items::Kind::Shaped { w, cells: c, .. } => {
                for (i, item) in c.iter().enumerate() {
                    let at = i / w * 3 + i % w;
                    if let (Some(item), true) = (item, at < 9) {
                        cells.inputs[at] = Some((item.0, 1));
                    }
                }
            }
            mw_items::Kind::Shapeless(list) => {
                for (slot, item) in cells.inputs.iter_mut().zip(list) {
                    *slot = Some((item.0, 1));
                }
            }
            mw_items::Kind::Process { .. } => {
                for s in recipe.ingredients() {
                    push_item_input(&mut cells, s.item.0, s.count);
                }
            }
        }
        if cells.processing {
            push_item_output(&mut cells, recipe.output.item.0, recipe.output.count);
        }
        self.apply_filled(cells)
    }

    /// 按配方查询卡片填入（支持流体配方和超过 9 种输入 / 3 种产物）。
    pub fn fill_card(&mut self, card: &RecipeCard) -> Vec<UiAction> {
        let mut cells = PatternCells {
            processing: true,
            ..PatternCells::default()
        };
        for c in &card.inputs {
            match c {
                RecipeCell::Empty => {}
                RecipeCell::Item { stack, .. } => {
                    push_item_input(&mut cells, stack.item.0, stack.count);
                }
                RecipeCell::Fluid { key, ml }
                    if *ml > 0 && cells.fluid_inputs.len() < MAX_EXTRA_CELLS =>
                {
                    cells.fluid_inputs.push((key.clone(), *ml));
                }
                RecipeCell::Fluid { .. } => {}
            }
        }
        for c in &card.outputs {
            match c {
                RecipeCell::Empty => {}
                RecipeCell::Item { stack, .. } => {
                    push_item_output(&mut cells, stack.item.0, stack.count);
                }
                RecipeCell::Fluid { key, ml }
                    if *ml > 0 && cells.fluid_outputs.len() < MAX_EXTRA_CELLS =>
                {
                    cells.fluid_outputs.push((key.clone(), *ml));
                }
                RecipeCell::Fluid { .. } => {}
            }
        }
        self.apply_filled(cells)
    }

    fn apply_filled(&mut self, cells: PatternCells) -> Vec<UiAction> {
        self.cells = cells;
        self.extra_in_offset = 0;
        self.extra_out_offset = 0;
        self.fluid_in_offset = 0;
        self.fluid_out_offset = 0;
        self.changed()
    }
}

fn push_item_input(cells: &mut PatternCells, item: u32, count: u32) {
    if let Some(slot) = cells.inputs.iter_mut().find(|s| s.is_none()) {
        *slot = Some((item, count));
    } else if cells.extra_inputs.len() < MAX_EXTRA_CELLS {
        cells.extra_inputs.push((item, count));
    }
}

fn push_item_output(cells: &mut PatternCells, item: u32, count: u32) {
    if let Some(slot) = cells.outputs.iter_mut().find(|s| s.is_none()) {
        *slot = Some((item, count));
    } else if cells.extra_outputs.len() < MAX_EXTRA_CELLS {
        cells.extra_outputs.push((item, count));
    }
}
