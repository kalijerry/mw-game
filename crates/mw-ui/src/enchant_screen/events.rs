//! 铭刻附魔三页签界面的鼠标、键盘与手柄焦点事件处理。

use super::{EnchantCmd, EnchantScreen, EnchantTab, ReforgeMode};
use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::keybinds::gamepad::NavDir;
use crate::pad_nav::move_rect_focus;
use crate::ui_audio::UiSound;
use crate::widgets::segment_rects;

impl EnchantScreen {
    /// 处理铭刻附魔界面的输入事件并产出 [`UiAction`]。
    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        let l = self.layout();
        match *ev {
            UiEvent::Key(Key::Escape | Key::Inventory) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                self.focus = None;
                return vec![];
            }
            UiEvent::Key(Key::PrevPage) => {
                let idx = (self.view.tab.index() + 2) % 3;
                return self.switch_tab(EnchantTab::ALL[idx]);
            }
            UiEvent::Key(Key::NextPage | Key::Tab) => {
                let idx = (self.view.tab.index() + 1) % 3;
                return self.switch_tab(EnchantTab::ALL[idx]);
            }
            UiEvent::Key(Key::Up | Key::Down | Key::Left | Key::Right) => {
                let dir = match *ev {
                    UiEvent::Key(Key::Up) => NavDir::Up,
                    UiEvent::Key(Key::Down) => NavDir::Down,
                    UiEvent::Key(Key::Left) => NavDir::Left,
                    _ => NavDir::Right,
                };
                let rects: Vec<Rect> = l.inv_slots.iter().map(|(r, _)| *r).collect();
                let before = self.focus;
                self.focus = move_rect_focus(&rects, self.focus, dir, 0);
                if self.focus.is_some() && self.focus != before {
                    self.sounds.push(UiSound::Tick);
                }
                return vec![];
            }
            UiEvent::Key(Key::Enter) => {
                if let Some(&(_, slot_idx)) = self.focus.and_then(|i| l.inv_slots.get(i)) {
                    return self.pick_inv_slot(slot_idx, false);
                }
                return vec![];
            }
            UiEvent::Press {
                button: Button::Left,
                shift,
            } => {
                let (px, py) = self.pointer;
                for (i, r) in l.tabs.iter().enumerate() {
                    if r.contains(px, py) {
                        return self.switch_tab(EnchantTab::ALL[i]);
                    }
                }
                for &(r, slot_idx) in &l.inv_slots {
                    if r.contains(px, py) {
                        return self.pick_inv_slot(slot_idx, shift);
                    }
                }
                return match self.view.tab {
                    EnchantTab::Inscribe => self.click_inscribe(l.work, l.compact, px, py),
                    EnchantTab::Reforge => self.click_reforge(l.work, px, py),
                    EnchantTab::Cleanse => self.click_cleanse(l.work, px, py),
                };
            }
            _ => {}
        }
        vec![]
    }

    fn switch_tab(&mut self, tab: EnchantTab) -> Vec<UiAction> {
        if self.view.tab == tab {
            return vec![];
        }
        self.view.tab = tab;
        self.sounds.push(UiSound::Tab);
        vec![UiAction::Enchant(EnchantCmd::SwitchTab(tab))]
    }

    fn pick_inv_slot(&mut self, slot_idx: usize, shift: bool) -> Vec<UiAction> {
        self.sounds.push(UiSound::Click);
        if self.view.tab == EnchantTab::Reforge
            && matches!(
                self.view.reforge_mode,
                ReforgeMode::Upgrade | ReforgeMode::Transfer
            )
        {
            if self.view.target_slot == Some(slot_idx) {
                self.view.target_slot = None;
                return vec![UiAction::Enchant(EnchantCmd::SelectTarget(None))];
            }
            if self.view.secondary_slot == Some(slot_idx) {
                self.view.secondary_slot = None;
                return vec![UiAction::Enchant(EnchantCmd::SelectSecondary(None))];
            }
            if self.view.target_slot.is_none() || (shift && self.view.secondary_slot.is_some()) {
                self.view.target_slot = Some(slot_idx);
                return vec![UiAction::Enchant(EnchantCmd::SelectTarget(Some(slot_idx)))];
            }
            self.view.secondary_slot = Some(slot_idx);
            return vec![UiAction::Enchant(EnchantCmd::SelectSecondary(Some(
                slot_idx,
            )))];
        }
        let next = if self.view.target_slot == Some(slot_idx) {
            None
        } else {
            Some(slot_idx)
        };
        self.view.target_slot = next;
        vec![UiAction::Enchant(EnchantCmd::SelectTarget(next))]
    }

    fn click_inscribe(&mut self, work: Rect, compact: bool, px: f32, py: f32) -> Vec<UiAction> {
        let r = self.inscribe_rects(work, compact);
        if r.target_slot.contains(px, py) && self.view.target_slot.is_some() {
            self.view.target_slot = None;
            self.sounds.push(UiSound::Click);
            return vec![UiAction::Enchant(EnchantCmd::SelectTarget(None))];
        }
        if r.retune_btn.contains(px, py) {
            if self.view.can_retune {
                self.sounds.push(UiSound::Click);
                return vec![UiAction::Enchant(EnchantCmd::Retune)];
            }
            self.sounds.push(UiSound::Denied);
            return vec![];
        }
        for (card_r, route_index) in r.offer_btns {
            if card_r.contains(px, py) {
                let offer = self
                    .view
                    .offers
                    .iter()
                    .find(|o| o.route_index == route_index);
                if let (Some(slot), Some(o)) = (self.view.target_slot, offer) {
                    if o.affordable {
                        self.sounds.push(UiSound::Click);
                        return vec![UiAction::Enchant(EnchantCmd::Inscribe {
                            slot: slot as u16,
                            route_index,
                        })];
                    }
                }
                self.sounds.push(UiSound::Denied);
                return vec![];
            }
        }
        vec![]
    }

    fn click_reforge(&mut self, work: Rect, px: f32, py: f32) -> Vec<UiAction> {
        let r = self.reforge_rects(work);
        for (i, sr) in segment_rects(r.mode_bar, ReforgeMode::ALL.len())
            .into_iter()
            .enumerate()
        {
            if sr.contains(px, py) {
                let mode = ReforgeMode::ALL[i];
                if self.view.reforge_mode != mode {
                    self.view.reforge_mode = mode;
                    self.sounds.push(UiSound::Tab);
                    return vec![UiAction::Enchant(EnchantCmd::SetReforgeMode(mode))];
                }
                return vec![];
            }
        }
        if r.primary_slot.contains(px, py) && self.view.target_slot.is_some() {
            self.view.target_slot = None;
            self.sounds.push(UiSound::Click);
            return vec![UiAction::Enchant(EnchantCmd::SelectTarget(None))];
        }
        if self.view.reforge_mode == ReforgeMode::Pool {
            let max_locks = self
                .view
                .reforge_pool_preview
                .as_ref()
                .map_or(3, |p| p.max_locks);
            for (pill, id) in r.affix_pills {
                if pill.contains(px, py) {
                    if let Some(pos) = self.view.locked_affixes.iter().position(|l| l == &id) {
                        self.view.locked_affixes.remove(pos);
                        self.sounds.push(UiSound::Tick);
                        return vec![UiAction::Enchant(EnchantCmd::ToggleReforgeLock(id))];
                    }
                    if self.view.locked_affixes.len() < max_locks {
                        self.view.locked_affixes.push(id.clone());
                        self.sounds.push(UiSound::Tick);
                        return vec![UiAction::Enchant(EnchantCmd::ToggleReforgeLock(id))];
                    }
                    self.sounds.push(UiSound::Denied);
                    return vec![];
                }
            }
            return vec![];
        }
        if r.secondary_slot.contains(px, py) && self.view.secondary_slot.is_some() {
            self.view.secondary_slot = None;
            self.sounds.push(UiSound::Click);
            return vec![UiAction::Enchant(EnchantCmd::SelectSecondary(None))];
        }
        for (pill, id) in r.affix_pills {
            if pill.contains(px, py) {
                self.view.selected_affix = Some(id.clone());
                self.sounds.push(UiSound::Tick);
                return vec![UiAction::Enchant(EnchantCmd::SelectAffix(id))];
            }
        }
        if r.apply_btn.contains(px, py) {
            let can = self
                .view
                .reforge_preview
                .as_ref()
                .is_some_and(|p| p.can_apply);
            if let (true, Some(entry_id)) = (can, self.view.selected_affix.clone()) {
                let mode = self.view.reforge_mode;
                let dst = self.view.target_slot.unwrap_or(0) as u16;
                let src = match mode {
                    ReforgeMode::Imprint | ReforgeMode::Pool => dst,
                    ReforgeMode::Upgrade | ReforgeMode::Transfer => {
                        self.view.secondary_slot.unwrap_or(0) as u16
                    }
                };
                self.sounds.push(UiSound::Click);
                return vec![UiAction::Enchant(EnchantCmd::ApplyReforge {
                    mode,
                    dst_slot: dst,
                    src_slot: src,
                    entry_id,
                })];
            }
            self.sounds.push(UiSound::Denied);
        }
        vec![]
    }

    fn click_cleanse(&mut self, work: Rect, px: f32, py: f32) -> Vec<UiAction> {
        let r = self.cleanse_rects(work);
        if r.target_slot.contains(px, py) && self.view.target_slot.is_some() {
            self.view.target_slot = None;
            self.sounds.push(UiSound::Click);
            return vec![UiAction::Enchant(EnchantCmd::SelectTarget(None))];
        }
        for (row_r, id) in r.entry_rows {
            if row_r.contains(px, py) {
                self.view.selected_affix = Some(id.clone());
                self.sounds.push(UiSound::Tick);
                return vec![UiAction::Enchant(EnchantCmd::SelectAffix(id))];
            }
        }
        let sel = self
            .view
            .selected_affix
            .as_deref()
            .and_then(|id| self.view.cleanse_entries.iter().find(|e| e.affix.id == id));
        if r.cleanse_btn.contains(px, py) {
            if let (Some(slot), Some(e)) = (self.view.target_slot, sel) {
                if e.can_cleanse {
                    self.sounds.push(UiSound::Click);
                    return vec![UiAction::Enchant(EnchantCmd::Cleanse {
                        slot: slot as u16,
                        entry_id: e.affix.id.clone(),
                    })];
                }
            }
            self.sounds.push(UiSound::Denied);
        } else if r.extract_btn.contains(px, py) {
            if let (Some(slot), Some(e)) = (self.view.target_slot, sel) {
                if e.can_extract {
                    self.sounds.push(UiSound::Click);
                    return vec![UiAction::Enchant(EnchantCmd::Extract {
                        slot: slot as u16,
                        entry_id: e.affix.id.clone(),
                    })];
                }
            }
            self.sounds.push(UiSound::Denied);
        }
        vec![]
    }
}
