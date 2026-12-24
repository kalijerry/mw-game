//! 从 `form_screen` 拆出：`click`。

use super::*;

impl FormScreen {
    pub(super) fn click(&mut self, reg: Option<&ItemRegistry>) -> Vec<UiAction> {
        let (x, y) = self.pointer;
        if self.has_items() {
            let bar = self.search_bar();
            if self.picker.all_rect(bar).contains(x, y) {
                self.picker.show_all = !self.picker.show_all;
                self.picker.reset_scroll();
                self.sounds.push(UiSound::Toggle(self.picker.show_all));
                return vec![];
            }
            if let Some(clear) = self.picker.clear_rect(bar) {
                if clear.contains(x, y) {
                    self.picker.query.clear();
                    self.picker.reset_scroll();
                    self.picker.focused = true;
                    self.sounds.push(UiSound::Click);
                    return vec![];
                }
            }
            if self.picker.field_rect(bar).contains(x, y) {
                self.picker.focused = true;
                return vec![];
            }
        }
        self.picker.focused = false;
        for row in 0..self.fields.len() {
            let on_label = self.label_rect(row).contains(x, y);
            let choice_r = self.choice_rect(row);
            let choice = choice_r.contains(x, y);
            let steps = self.step_rects(row);
            let chips = match &self.fields[row] {
                FormField::Items { items, .. } => self.chips(row, items.len()),
                _ => Vec::new(),
            };
            match &mut self.fields[row] {
                FormField::Choice { options, at, .. } if choice && !options.is_empty() => {
                    if (2..=3).contains(&options.len()) {
                        let seg_w = choice_r.w / options.len() as f32;
                        let hit =
                            (((x - choice_r.x) / seg_w).floor() as usize).min(options.len() - 1);
                        *at = if hit == *at {
                            (*at + 1) % options.len()
                        } else {
                            hit
                        };
                    } else {
                        *at = (*at + 1) % options.len();
                    }
                    self.sounds.push(UiSound::Click);
                }
                FormField::Number {
                    value, min, max, ..
                } => {
                    if let Some(i) = steps.iter().position(|r| r.contains(x, y)) {
                        let next = (i64::from(*value) + STEPS[i].0)
                            .clamp(i64::from(*min), i64::from(*max))
                            as u32;
                        self.sounds.push(if next == *value {
                            UiSound::Denied
                        } else {
                            UiSound::Click
                        });
                        *value = next;
                    }
                }
                FormField::Items { items, .. } => {
                    if let Some(i) = chips.iter().position(|r| r.contains(x, y)) {
                        items.remove(i);
                        self.selected = row;
                        self.sounds.push(UiSound::Click);
                    } else if on_label {
                        self.selected = row;
                        self.sounds.push(UiSound::Click);
                    }
                }
                FormField::Choice { .. } => {}
            }
        }
        if self.has_items() {
            let matched = self.picker.match_items(&self.candidates, None, reg);
            let vis = self.picker.visible(&matched, COLS, self.vis_cand_rows());
            if let Some(pos) = self
                .candidate_cells(vis.len())
                .iter()
                .position(|r| r.contains(x, y))
            {
                let item = vis[pos].0;
                if let Some(FormField::Items { items, cap, .. }) =
                    self.fields.get_mut(self.selected)
                {
                    if !items.contains(&item) && items.len() < *cap {
                        items.push(item);
                        self.sounds.push(UiSound::Click);
                    } else {
                        self.sounds.push(UiSound::Denied);
                    }
                }
            }
        }
        let (apply, remove, cancel) = self.buttons();
        if apply.contains(x, y) {
            return self.submit(false);
        }
        if remove.is_some_and(|r| r.contains(x, y)) {
            return self.submit(true);
        }
        if cancel.contains(x, y) {
            self.sounds.push(UiSound::Back);
            return vec![UiAction::Closed];
        }
        vec![]
    }
}
