//! 新建世界页的游戏规则配置子面板布局与交互。

use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::PAD;
use crate::title::gamerules::{GameruleGroup, GameruleKind, GameruleSelection};
use crate::ui_audio::UiSound;
use crate::widgets::{segment_rects, TOGGLE_HEIGHT, TOGGLE_WIDTH};

const ROW_H: f32 = 30.0;
const ROW_GAP: f32 = 4.0;
const STEP_BTN_W: f32 = 24.0;

pub(super) struct RulesModal {
    pub(super) open: bool,
    pub(super) group: GameruleGroup,
    pub(super) scroll_px: f32,
}

impl Default for RulesModal {
    fn default() -> Self {
        Self {
            open: false,
            group: GameruleGroup::Survival,
            scroll_px: 0.0,
        }
    }
}

impl RulesModal {
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(super) fn panel_rect(&self, size: (f32, f32)) -> Rect {
        let max_w = size.0.max(200.0);
        let max_h = size.1.max(220.0);
        let w = (size.0 - 24.0).clamp(260.0, 560.0).min(max_w);
        let h = (size.1 - 24.0).clamp(240.0, 440.0).min(max_h);
        Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    pub(super) fn tabs_rect(&self, size: (f32, f32)) -> Rect {
        let p = self.panel_rect(size);
        Rect::new(p.x + PAD, p.y + 38.0, (p.w - 2.0 * PAD).max(160.0), 26.0)
    }

    pub(super) fn body_rect(&self, size: (f32, f32)) -> Rect {
        let p = self.panel_rect(size);
        Rect::new(
            p.x + PAD,
            p.y + 72.0,
            (p.w - 2.0 * PAD).max(160.0),
            (p.h - 122.0).max(80.0),
        )
    }

    pub(super) fn content_height(&self) -> f32 {
        let n = GameruleSelection::group_indices(self.group).len() as f32;
        (n * (ROW_H + ROW_GAP) - ROW_GAP).max(0.0)
    }

    pub(super) fn max_scroll(&self, size: (f32, f32)) -> f32 {
        (self.content_height() - self.body_rect(size).h).max(0.0)
    }

    pub(super) fn row_rect(&self, size: (f32, f32), slot: usize) -> Rect {
        let b = self.body_rect(size);
        Rect::new(
            b.x,
            b.y + slot as f32 * (ROW_H + ROW_GAP) - self.scroll_px,
            b.w - 8.0,
            ROW_H,
        )
    }

    pub(super) fn toggle_rect(&self, row: Rect) -> Rect {
        Rect::new(
            row.right() - TOGGLE_WIDTH - 10.0,
            row.y + (row.h - TOGGLE_HEIGHT) * 0.5,
            TOGGLE_WIDTH,
            TOGGLE_HEIGHT,
        )
    }

    pub(super) fn stepper_rects(&self, row: Rect) -> (Rect, Rect, Rect) {
        let plus = Rect::new(
            row.right() - STEP_BTN_W - 8.0,
            row.y + 4.0,
            STEP_BTN_W,
            22.0,
        );
        let val = Rect::new(plus.x - 58.0, row.y + 4.0, 54.0, 22.0);
        let minus = Rect::new(val.x - STEP_BTN_W - 4.0, row.y + 4.0, STEP_BTN_W, 22.0);
        (minus, val, plus)
    }

    pub(super) fn footer_buttons(&self, size: (f32, f32)) -> (Rect, Rect) {
        let p = self.panel_rect(size);
        let y = p.bottom() - PAD - 30.0;
        let done = Rect::new(p.right() - PAD - 92.0, y, 92.0, 30.0);
        let reset = Rect::new(p.x + PAD, y, 108.0, 30.0);
        (reset, done)
    }

    /// 处理子面板事件；调用前应确认 `self.open == true`。
    pub(super) fn event(
        &mut self,
        size: (f32, f32),
        pointer: (f32, f32),
        rules: &mut GameruleSelection,
        ev: &UiEvent,
        sounds: &mut Vec<UiSound>,
    ) {
        match *ev {
            UiEvent::Scroll(d) => {
                self.scroll_px =
                    (self.scroll_px + d as f32 * 28.0).clamp(0.0, self.max_scroll(size));
            }
            UiEvent::Key(Key::Escape) => {
                self.open = false;
                sounds.push(UiSound::Back);
            }
            UiEvent::Press {
                button: Button::Left,
                shift,
            } => {
                let (x, y) = pointer;
                let (reset, done) = self.footer_buttons(size);
                if done.contains(x, y) {
                    self.open = false;
                    sounds.push(UiSound::Back);
                    return;
                }
                if reset.contains(x, y) {
                    *rules = GameruleSelection::default();
                    sounds.push(UiSound::Click);
                    return;
                }
                let tabs = self.tabs_rect(size);
                if tabs.contains(x, y) {
                    let rects = segment_rects(tabs, GameruleGroup::ALL.len());
                    if let Some(idx) = rects.iter().position(|r| x >= r.x && x < r.right()) {
                        self.group = GameruleGroup::ALL[idx];
                        self.scroll_px = 0.0;
                        sounds.push(UiSound::Tab);
                    }
                    return;
                }
                if self.body_rect(size).contains(x, y) {
                    let step = if shift { 10 } else { 1 };
                    for (slot, (global_idx, spec)) in GameruleSelection::group_indices(self.group)
                        .into_iter()
                        .enumerate()
                    {
                        let row = self.row_rect(size, slot);
                        if !row.contains(x, y) {
                            continue;
                        }
                        match spec.kind {
                            GameruleKind::Bool(_) => {
                                if let Some(next) = rules.toggle(global_idx) {
                                    sounds.push(UiSound::Toggle(next));
                                }
                            }
                            GameruleKind::Int { .. } => {
                                let (minus, _, plus) = self.stepper_rects(row);
                                if minus.contains(x, y) {
                                    rules.step_int(global_idx, -step);
                                    sounds.push(UiSound::Click);
                                } else if plus.contains(x, y) {
                                    rules.step_int(global_idx, step);
                                    sounds.push(UiSound::Click);
                                }
                            }
                        }
                        return;
                    }
                }
            }
            _ => {}
        }
    }
}
