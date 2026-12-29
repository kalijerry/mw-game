//! 工艺卡编码终端的输入事件、点击与滚轮处理。

use super::*;

impl PatternScreen {
    pub(super) fn reset_offsets(&mut self) {
        self.extra_in_offset = 0;
        self.extra_out_offset = 0;
        self.fluid_in_offset = 0;
        self.fluid_out_offset = 0;
    }

    fn click(&mut self, button: Button) -> Vec<UiAction> {
        let (x, y) = self.pointer;
        if let Some(i) = self.hit(COLS * PICK_ROWS, |i| self.pick_rect(i)) {
            let idx = self.first * COLS + i;
            if self.picker_fluid {
                if let Some(key) = self.found_fluids.get(idx).cloned() {
                    self.ghost = None;
                    self.ghost_fluid = Some(key);
                    self.sounds.push(UiSound::Click);
                }
            } else if let Some(id) = self.found.get(idx) {
                self.ghost_fluid = None;
                self.ghost = Some(id.0);
                self.sounds.push(UiSound::Click);
            }
            return vec![];
        }
        if self.mode_rect().contains(x, y) {
            let processing = !self.cells.processing;
            self.cells = PatternCells {
                processing,
                ..PatternCells::default()
            };
            if !processing {
                self.picker_fluid = false;
                self.ghost_fluid = None;
            }
            self.reset_offsets();
            self.sounds.push(UiSound::Tab);
            return self.changed();
        }
        if self.picker_mode_rect().contains(x, y) {
            self.picker_fluid = !self.picker_fluid;
            self.first = 0;
            let switched = self.picker_fluid && !self.cells.processing;
            if switched {
                self.cells = PatternCells {
                    processing: true,
                    ..PatternCells::default()
                };
            }
            self.sounds.push(UiSound::Tab);
            return if switched { self.changed() } else { vec![] };
        }
        if self.clear_rect().contains(x, y) {
            self.ghost = None;
            self.ghost_fluid = None;
            self.cells = PatternCells {
                processing: self.cells.processing,
                ..PatternCells::default()
            };
            self.reset_offsets();
            self.sounds.push(UiSound::Click);
            return self.changed();
        }
        if self.write_rect().contains(x, y) {
            if !self.is_ready() {
                self.sounds.push(UiSound::Denied);
                return vec![];
            }
            self.sounds.push(UiSound::Click);
            return vec![UiAction::PatternWrite(Box::new(self.cells.clone()))];
        }
        if let Some(actions) = self.click_strip(button) {
            return actions;
        }
        if self.cells.processing && button == Button::Left {
            if let Some(key) = self.ghost_fluid.clone() {
                if self.hit(9, |i| self.input_rect(i)).is_some()
                    && self.cells.fluid_inputs.len() < MAX_EXTRA_CELLS
                {
                    self.cells.fluid_inputs.push((key, DEFAULT_FLUID_ML));
                    return self.finish_click(true);
                }
                if self.hit(3, |i| self.output_rect(i)).is_some()
                    && self.cells.fluid_outputs.len() < MAX_EXTRA_CELLS
                {
                    self.cells.fluid_outputs.push((key, DEFAULT_FLUID_ML));
                    return self.finish_click(true);
                }
            }
        }
        let ghost = self.ghost;
        let Some(cell) = self.cell_at() else {
            return vec![];
        };
        let new = match (button, ghost) {
            (Button::Right, _) => None,
            (_, Some(g)) => Some((g, 1)),
            (_, None) => return vec![],
        };
        if *cell == new {
            return vec![];
        }
        *cell = new;
        self.finish_click(true)
    }

    pub(super) fn finish_click(&mut self, changed: bool) -> Vec<UiAction> {
        if !changed {
            return vec![];
        }
        self.sounds.push(UiSound::Click);
        self.changed()
    }

    fn scroll(&mut self, d: i32) -> Vec<UiAction> {
        let item_step = if self.shift { 10 } else { 1 };
        let fluid_step = if self.shift { 1_000 } else { 100 };
        if self.cells.processing {
            let (hit_strip, changed) = self.scroll_strip(d, item_step, fluid_step);
            if hit_strip {
                return if changed { self.changed() } else { vec![] };
            }
            if let Some(Some((_, n))) = self.cell_at() {
                let new = (i64::from(*n) - i64::from(d.signum()) * item_step)
                    .clamp(1, i64::from(MAX_COUNT)) as u32;
                if new != *n {
                    *n = new;
                    return self.changed();
                }
                return vec![];
            }
        }
        let max = self.max_first() as i64;
        self.first = (self.first as i64 + i64::from(d)).clamp(0, max) as usize;
        vec![]
    }

    pub fn event(&mut self, ev: &UiEvent, items: &ItemRegistry) -> Vec<UiAction> {
        if let UiEvent::Move { x, y } = *ev {
            self.pointer = (x, y);
            return vec![];
        }
        if let Some((d, mods)) = ev.scroll_info() {
            self.shift = mods.shift;
            return self.scroll(d);
        }
        if let Some((button, mods)) = ev.press_info() {
            self.shift = mods.shift;
            let hit_search = button == Button::Left
                && self.search_rect().contains(self.pointer.0, self.pointer.1);
            if hit_search {
                if !self.search_focused {
                    self.sounds.push(UiSound::Click);
                }
                self.search_focused = true;
                return vec![];
            }
            self.search_focused = false;
            return if button != Button::Middle {
                self.click(button)
            } else {
                vec![]
            };
        }
        match ev.key_info().map(|(k, _)| k) {
            Some(Key::Escape) if self.search_focused => {
                self.search_focused = false;
                self.sounds.push(UiSound::Back);
            }
            Some(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            Some(Key::Backspace) if self.search_focused && self.search.pop().is_some() => {
                self.refilter(items);
            }
            _ => {
                if let UiEvent::Char(c) = *ev {
                    if self.search_focused && !c.is_control() && self.search.chars().count() < 24 {
                        self.search.push(c);
                        self.refilter(items);
                    }
                }
            }
        }
        vec![]
    }
}
