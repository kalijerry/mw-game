//! 从 `create` 拆出：`event`。

use super::*;

impl CreatePage {
    /// 返回 `(动作, 是否退出本页)`。
    pub(in super::super) fn event(&mut self, ev: &UiEvent) -> (Vec<TitleAction>, bool) {
        if let UiEvent::Move { x, y } = *ev {
            self.pointer = (x, y);
            self.focus = None;
            return (vec![], false);
        }
        if self.rules_modal.open {
            self.rules_modal.event(
                self.size,
                self.pointer,
                &mut self.gamerules,
                ev,
                &mut self.sounds,
            );
            return (vec![], false);
        }
        if self.options_modal.open {
            if matches!(
                ev,
                UiEvent::Press {
                    button: Button::Left,
                    ..
                }
            ) && self
                .options_modal
                .reload_button(self.size)
                .is_some_and(|r| r.contains(self.pointer.0, self.pointer.1))
            {
                self.sounds.push(UiSound::Click);
                return (vec![TitleAction::ReloadLandscapes], false);
            }
            self.options_modal.event(
                self.size,
                self.pointer,
                &mut self.world_options,
                ev,
                &mut self.sounds,
            );
            self.creative = self.world_options.mode == crate::CreateModeChoice::Creative
                && !self.world_options.hardcore;
            self.flat = self.world_options.preset == crate::WorldPresetChoice::Flat;
            return (vec![], false);
        }
        let create_idx = 4 + self.available.indices().count();
        let count = create_idx + 2;
        match *ev {
            UiEvent::Scroll(d) => {
                self.scroll_px = (self.scroll_px + d as f32 * 28.0).clamp(0.0, self.max_scroll());
            }
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return (vec![], true);
            }
            UiEvent::Key(Key::Up | Key::Left) => {
                self.focus = Some(self.focus.map_or(create_idx, |i| (i + count - 1) % count));
            }
            UiEvent::Key(Key::Down | Key::Right | Key::Tab) => {
                self.focus = Some(self.focus.map_or(create_idx, |i| (i + 1) % count));
            }
            UiEvent::Key(Key::Enter) => match self.focus {
                Some(0) => self.click_edition_index((self.edition as usize + 1) % 3),
                Some(1) => {
                    self.click_mode_index(usize::from(!self.creative));
                }
                Some(2) => {
                    self.profile = self.profile.next();
                    self.sounds.push(UiSound::Tab);
                }
                Some(3) => self.toggle_terrain(),
                Some(i) if i == create_idx + 1 => {
                    self.sounds.push(UiSound::Back);
                    return (vec![], true);
                }
                Some(i) if i < create_idx => {
                    if let Some(index) = self.available.indices().nth(i - 4) {
                        self.toggle_pack(index);
                    }
                }
                _ => {
                    return (self.create(), false);
                }
            },
            UiEvent::Key(Key::Backspace) => {
                self.buf.pop();
            }
            UiEvent::Char(c) if !c.is_control() && self.buf.chars().count() < MAX_SEED_CHARS => {
                self.buf.push(c);
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (create, back) = self.buttons();
                let (x, y) = self.pointer;
                if create.contains(x, y) {
                    return (self.create(), false);
                }
                if back.contains(x, y) {
                    self.sounds.push(UiSound::Back);
                    return (vec![], true);
                }
                let rules_btn = self.rules_button();
                if rules_btn.w >= 48.0 && rules_btn.contains(x, y) {
                    self.rules_modal.open = true;
                    self.sounds.push(UiSound::Click);
                    return (vec![], false);
                }
                let opts_btn = self.options_button();
                if opts_btn.w >= 48.0 && opts_btn.contains(x, y) {
                    self.options_modal.open = true;
                    self.sounds.push(UiSound::Click);
                    return (vec![], false);
                }
                if self.body_rect().contains(x, y) {
                    let edition = self.edition_segmented();
                    if edition.contains(x, y) {
                        let rects = segment_rects(edition, 3);
                        let idx = rects
                            .iter()
                            .position(|r| x >= r.x && x < r.right())
                            .unwrap_or(0);
                        self.click_edition_index(idx);
                        return (vec![], false);
                    }
                    let mode = self.mode_segmented();
                    if mode.contains(x, y) {
                        let rects = segment_rects(mode, 2);
                        let idx = rects
                            .iter()
                            .position(|r| x >= r.x && x < r.right())
                            .unwrap_or(0);
                        self.click_mode_index(idx);
                        return (vec![], false);
                    }
                    let seg = self.profile_segmented();
                    if seg.contains(x, y) {
                        let rects = segment_rects(seg, 3);
                        let idx = rects
                            .iter()
                            .position(|r| x >= r.x && x < r.right())
                            .unwrap_or(0);
                        self.click_profile_index(idx);
                        return (vec![], false);
                    }
                    if self.terrain_row().contains(x, y) {
                        self.toggle_terrain();
                        return (vec![], false);
                    }
                    for (slot, index) in self.available.indices().enumerate() {
                        if self.pack_button(slot).contains(x, y) {
                            self.toggle_pack(index);
                            return (vec![], false);
                        }
                    }
                }
            }
            _ => {}
        }
        (vec![], false)
    }
}
