//! 点击终端网格与侧栏。

use super::*;

impl VaultScreen {
    fn over_craftable(&self) -> bool {
        let (x, y) = self.pointer;
        (0..COLS * self.lines)
            .find(|&i| self.cell_rect(i).contains(x, y))
            .and_then(|i| self.row_at(i))
            .is_some_and(|r| r.craftable)
    }

    /// 点击搜索框获焦并消费事件，点击其余区域则失焦并交由后续逻辑处理。
    pub(super) fn update_search_focus(&mut self, button: Button) -> bool {
        let hit =
            button == Button::Left && self.search_rect().contains(self.pointer.0, self.pointer.1);
        if hit && !self.search_focused {
            self.push_sound(UiSound::Click);
        }
        self.search_focused = hit;
        hit
    }

    pub(super) fn handle_panel_event(
        &mut self,
        ev: &UiEvent,
        items: &ItemRegistry,
        player: &mut PlayerInv,
    ) -> Vec<UiAction> {
        if let Some((d, _)) = ev.scroll_info() {
            let max = self.max_first();
            self.first = (self.first as i64 + i64::from(d)).clamp(0, max as i64) as usize;
            return vec![];
        }
        if let Some((button, mods)) = ev.press_info() {
            if button == Button::Middle && !self.over_craftable() {
                self.pick_ghost();
                return vec![];
            }
            return self.click(mods.shift, button);
        }
        match ev.key_info().map(|(k, _)| k) {
            Some(Key::Escape) if self.search_focused => {
                self.search_focused = false;
                self.push_sound(UiSound::Back);
            }
            Some(Key::Escape) => return self.close(items, player),
            Some(Key::Backspace) if self.query.search.pop().is_some() => {
                self.first = 0;
                return self.changed();
            }
            _ => {
                if let UiEvent::Char(c) = *ev {
                    if !c.is_control() && self.query.search.chars().count() < 24 {
                        self.query.search.push(c);
                        self.first = 0;
                        return self.changed();
                    }
                }
            }
        }
        vec![]
    }

    pub(super) fn click(&mut self, shift: bool, button: Button) -> Vec<UiAction> {
        let (x, y) = self.pointer;
        if let Some(i) = (0..COLS * self.lines).find(|&i| self.cell_rect(i).contains(x, y)) {
            let Some(row) = self.row_at(i) else {
                return vec![];
            };
            // 能做的物品：库里没有时点一下下单，有库存时中键下单。
            if row.craftable && (row.count == 0 || button == Button::Middle) {
                let item = row.key;
                self.push_sound(UiSound::Click);
                return vec![UiAction::OrderOpen { item }];
            }
            let unit = if row.fluid { BUCKET_ML } else { STACK };
            let amount = match (button, shift) {
                (_, true) => row.count,
                (Button::Right, _) => (unit / 2).max(1),
                _ => unit,
            };
            let action = UiAction::VaultTake {
                fluid: row.fluid,
                key: row.key,
                amount: amount.min(row.count),
            };
            self.push_sound(UiSound::Click);
            return vec![action];
        }
        if self.side_rect(JOBS_BUTTON).contains(x, y) {
            self.push_sound(UiSound::Click);
            return vec![UiAction::OrderJobs];
        }
        if let Some(a) = self.dispatch_button_click() {
            return a;
        }
        if let Some(i) = (0..3).find(|&i| self.side_rect(i).contains(x, y)) {
            match i {
                0 => {
                    self.query.tab = match self.query.tab {
                        VaultTab::Both => VaultTab::Items,
                        VaultTab::Items => VaultTab::Fluids,
                        VaultTab::Fluids => VaultTab::Both,
                    };
                    self.push_sound(UiSound::Tab);
                }
                1 => {
                    self.query.sort = match self.query.sort {
                        VaultSort::Name => VaultSort::Count,
                        VaultSort::Count => VaultSort::Name,
                    };
                    self.push_sound(UiSound::Click);
                }
                _ => {
                    self.query.descending = !self.query.descending;
                    self.push_sound(UiSound::Toggle(self.query.descending));
                }
            }
            self.first = 0;
            return self.changed();
        }
        if let Some(a) = self.craft_click(shift, button) {
            return a;
        }
        let track = self.track();
        if track.contains(x, y) {
            let frac = ((y - track.y) / track.h).clamp(0.0, 1.0);
            self.first = (frac * self.max_first() as f32).round() as usize;
            return vec![];
        }
        vec![]
    }
}
