//! 工艺卡编码终端的额外输入/副产物栏与流体栏交互辅助。

use super::*;

fn edit_vec<T: Clone + PartialEq>(
    list: &mut Vec<(T, u32)>,
    offset: &mut usize,
    vis: usize,
    slot: usize,
    button: Button,
    ghost: Option<T>,
    default_qty: u32,
) -> bool {
    let idx = *offset + slot;
    if button == Button::Right {
        if idx >= list.len() {
            return false;
        }
        list.remove(idx);
        *offset = (*offset).min(list.len().saturating_sub(vis.saturating_sub(1)));
        return true;
    }
    let Some(key) = ghost else { return false };
    if let Some(entry) = list.get_mut(idx) {
        if entry.0 == key {
            return false;
        }
        entry.0 = key;
        return true;
    }
    if list.len() >= MAX_EXTRA_CELLS {
        return false;
    }
    list.push((key, default_qty));
    true
}

fn scroll_vec<T>(
    list: &mut [(T, u32)],
    offset: &mut usize,
    vis: usize,
    slot: usize,
    d: i32,
    step: i64,
    max_qty: u32,
) -> Option<bool> {
    if let Some((_, n)) = list.get_mut(*offset + slot) {
        let new =
            (i64::from(*n) - i64::from(d.signum()) * step).clamp(1, i64::from(max_qty)) as u32;
        return Some(if new != *n {
            *n = new;
            true
        } else {
            false
        });
    }
    let max = list.len().saturating_sub(vis.saturating_sub(1)) as i64;
    *offset = (*offset as i64 + i64::from(d)).clamp(0, max) as usize;
    None
}

impl PatternScreen {
    pub(super) fn click_strip(&mut self, button: Button) -> Option<Vec<UiAction>> {
        if !self.cells.processing {
            return None;
        }
        let changed = if let Some(i) = self.hit(EXTRA_IN_VIS, |i| self.extra_in_rect(i)) {
            edit_vec(
                &mut self.cells.extra_inputs,
                &mut self.extra_in_offset,
                EXTRA_IN_VIS,
                i,
                button,
                self.ghost,
                1,
            )
        } else if let Some(i) = self.hit(EXTRA_OUT_VIS, |i| self.extra_out_rect(i)) {
            edit_vec(
                &mut self.cells.extra_outputs,
                &mut self.extra_out_offset,
                EXTRA_OUT_VIS,
                i,
                button,
                self.ghost,
                1,
            )
        } else if let Some(i) = self.hit(FLUID_VIS, |i| self.fluid_in_rect(i)) {
            edit_vec(
                &mut self.cells.fluid_inputs,
                &mut self.fluid_in_offset,
                FLUID_VIS,
                i,
                button,
                self.ghost_fluid.clone(),
                DEFAULT_FLUID_ML,
            )
        } else if let Some(i) = self.hit(FLUID_VIS, |i| self.fluid_out_rect(i)) {
            edit_vec(
                &mut self.cells.fluid_outputs,
                &mut self.fluid_out_offset,
                FLUID_VIS,
                i,
                button,
                self.ghost_fluid.clone(),
                DEFAULT_FLUID_ML,
            )
        } else {
            return None;
        };
        Some(self.finish_click(changed))
    }

    pub(super) fn scroll_strip(&mut self, d: i32, item_step: i64, fluid_step: i64) -> (bool, bool) {
        let hit = if let Some(i) = self.hit(EXTRA_IN_VIS, |i| self.extra_in_rect(i)) {
            scroll_vec(
                &mut self.cells.extra_inputs,
                &mut self.extra_in_offset,
                EXTRA_IN_VIS,
                i,
                d,
                item_step,
                MAX_COUNT,
            )
        } else if let Some(i) = self.hit(EXTRA_OUT_VIS, |i| self.extra_out_rect(i)) {
            scroll_vec(
                &mut self.cells.extra_outputs,
                &mut self.extra_out_offset,
                EXTRA_OUT_VIS,
                i,
                d,
                item_step,
                MAX_COUNT,
            )
        } else if let Some(i) = self.hit(FLUID_VIS, |i| self.fluid_in_rect(i)) {
            scroll_vec(
                &mut self.cells.fluid_inputs,
                &mut self.fluid_in_offset,
                FLUID_VIS,
                i,
                d,
                fluid_step,
                MAX_FLUID_ML,
            )
        } else if let Some(i) = self.hit(FLUID_VIS, |i| self.fluid_out_rect(i)) {
            scroll_vec(
                &mut self.cells.fluid_outputs,
                &mut self.fluid_out_offset,
                FLUID_VIS,
                i,
                d,
                fluid_step,
                MAX_FLUID_ML,
            )
        } else {
            return (false, false);
        };
        (true, hit.unwrap_or(false))
    }
}
