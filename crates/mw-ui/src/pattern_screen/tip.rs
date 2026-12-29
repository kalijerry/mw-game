//! 工艺卡编码终端的悬停提示绘制：物品与流体统一给出名称、数量或毫升。

use mw_items::{ItemId, ItemRegistry, ItemStack};

use super::*;
use crate::draw::DrawList;
use crate::recipe_window::fluid_name;
use crate::widgets::tooltip_lines;

impl PatternScreen {
    pub(super) fn draw_tip(&self, items: &ItemRegistry, out: &mut DrawList) {
        let (x, y) = self.pointer;
        if let Some(i) = self.hit(COLS * PICK_ROWS, |i| self.pick_rect(i)) {
            let idx = self.first * COLS + i;
            if self.picker_fluid {
                if let Some(key) = self.found_fluids.get(idx) {
                    let title = fluid_name(key);
                    tooltip_lines(out, &[title.as_str(), key.as_str()], x, y, self.size);
                }
                return;
            }
            if let Some(id) = self.found.get(idx) {
                let lines = crate::tips::stack_lines(items, ItemStack::new(*id, 1));
                let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
                tooltip_lines(out, &refs, x, y, self.size);
            }
            return;
        }
        let item = if let Some(i) = self.hit(9, |i| self.input_rect(i)) {
            self.cells.inputs[i]
        } else if self.cells.processing {
            if let Some(i) = self.hit(3, |i| self.output_rect(i)) {
                self.cells.outputs[i]
            } else if let Some(i) = self.hit(EXTRA_IN_VIS, |i| self.extra_in_rect(i)) {
                self.cells
                    .extra_inputs
                    .get(self.extra_in_offset + i)
                    .copied()
            } else if let Some(i) = self.hit(EXTRA_OUT_VIS, |i| self.extra_out_rect(i)) {
                self.cells
                    .extra_outputs
                    .get(self.extra_out_offset + i)
                    .copied()
            } else if let Some(i) = self.hit(FLUID_VIS, |i| self.fluid_in_rect(i)) {
                self.draw_fluid_tip(out, self.cells.fluid_inputs.get(self.fluid_in_offset + i));
                return;
            } else if let Some(i) = self.hit(FLUID_VIS, |i| self.fluid_out_rect(i)) {
                self.draw_fluid_tip(out, self.cells.fluid_outputs.get(self.fluid_out_offset + i));
                return;
            } else {
                None
            }
        } else if self.output_rect(1).contains(x, y) {
            self.status.result
        } else {
            None
        };
        let Some((item, n)) = item.filter(|&(i, _)| (i as usize) < items.len()) else {
            return;
        };
        let lines = crate::tips::stack_lines(items, ItemStack::new(ItemId(item), n));
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        tooltip_lines(out, &refs, x, y, self.size);
    }

    fn draw_fluid_tip(&self, out: &mut DrawList, entry: Option<&(String, u32)>) {
        let Some((key, ml)) = entry else { return };
        let line = format!("{} × {ml} mL", fluid_name(key));
        let (x, y) = self.pointer;
        tooltip_lines(out, &[line.as_str(), key.as_str()], x, y, self.size);
    }
}
