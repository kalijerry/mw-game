//! 从 `settings_page` 拆出：`apply_slider`、`ensure_entry_visible`、`event`。

use super::*;

impl SettingsPage {
    pub(super) fn apply_slider(&mut self, g: &Geometry, f: Field, x: f32, s: &mut Settings) {
        let entries = self.entries(s);
        let i = entries
            .iter()
            .position(|e| *e == Entry::Cell(Cell::Field(f)));
        if let Some(r) = i.and_then(|i| self.cell_rect_in(g, &entries, i)) {
            let bar = Self::slider(r);
            s.set_fraction(f, (x - bar.x) / bar.w);
            self.record_slider_tick(f, s.fraction(f));
        }
    }

    pub(super) fn ensure_entry_visible(&mut self, g: &Geometry, entries: &[Entry], target: usize) {
        let (rows, offsets, _) = build_rows(self.tab, entries, g.cols);
        for (row, &off) in rows.iter().zip(offsets.iter()) {
            if let FormRow::Items(items) = row {
                if items.contains(&target) {
                    let h = row_height(entries, items);
                    if off < self.scroll_px {
                        self.scroll_px = off;
                    } else if off + h > self.scroll_px + g.viewport.h {
                        self.scroll_px = (off + h - g.viewport.h).max(0.0);
                    }
                    self.scroll_px = self.scroll_px.clamp(0.0, self.max_scroll_px(g, entries));
                    break;
                }
            }
        }
    }

    /// 处理一次输入。`pointer` 是最近的鼠标位置。
    pub fn event(
        &mut self,
        size: (f32, f32),
        pointer: (f32, f32),
        ev: &UiEvent,
        s: &mut Settings,
    ) -> Outcome {
        let g = self.geo(size, s);
        let entries = self.entries(s);
        match *ev {
            UiEvent::Move { x, y } => {
                self.hovered = if g.viewport.contains(x, y) {
                    (0..entries.len()).find(|&i| {
                        self.cell_rect_in(&g, &entries, i)
                            .is_some_and(|r| r.contains(x, y))
                    })
                } else {
                    None
                };
                if self.bar_drag {
                    if let Some(t) = self.track(&g, &entries) {
                        self.drag_to(&g, &entries, y, t);
                    }
                } else if let Some(k) = self.picture.drag {
                    return self.drag_knob(&g, k, (x, y), s);
                } else if let Some(f) = self.dragging {
                    self.apply_slider(&g, f, x, s);
                    return Outcome::Changed;
                }
                Outcome::None
            }
            UiEvent::Release { .. } => {
                self.dragging = None;
                self.picture.drag = None;
                self.slider_bucket = None;
                self.bar_drag = false;
                Outcome::None
            }
            UiEvent::Scroll(d) => {
                let max = self.max_scroll_px(&g, &entries);
                self.scroll_px = (self.scroll_px + d as f32 * ROW_H).clamp(0.0, max);
                Outcome::None
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => self.press(&g, pointer, s),
            UiEvent::Key(Key::Up) => {
                self.nav(size, NavDir::Up, s);
                Outcome::None
            }
            UiEvent::Key(Key::Down) => {
                self.nav(size, NavDir::Down, s);
                Outcome::None
            }
            UiEvent::Key(Key::Left) => self.step_or_nav(size, NavDir::Left, s),
            UiEvent::Key(Key::Right) => self.step_or_nav(size, NavDir::Right, s),
            UiEvent::Key(Key::Enter) => self.confirm_focus(s),
            UiEvent::Key(Key::Tab | Key::NextPage) => {
                self.switch_tab(size, 1, s);
                Outcome::None
            }
            UiEvent::Key(Key::PrevPage) => {
                self.switch_tab(size, -1, s);
                Outcome::None
            }
            _ => Outcome::None,
        }
    }
}
