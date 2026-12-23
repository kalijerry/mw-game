//! 把手指接到游戏局上：步行、主交互、实用侧栏（副手/丢弃/聊天/大地图）与载具触屏驾驶。

use super::{Act, Button};
use crate::voxel_app::Play;
use glam::Vec2;
use mw_ui::{Key as UiKey, UiEvent};
use std::time::Instant;
use winit::event::{MouseButton, Touch as Event, TouchPhase};

impl Play {
    /// 界面和叠加层开着时，手指当鼠标左键用；游玩中交给触屏操作。
    pub(in crate::voxel_app) fn touch_event(&mut self, event: Event) {
        self.touch.seen = true;
        let at = event.location;
        if self.vui.ui.open() || self.overlay.captures() || self.command.active() {
            self.touch.clear();
            self.cursor_moved(at);
            match event.phase {
                TouchPhase::Started => self.mouse_button(MouseButton::Left, true),
                TouchPhase::Moved => {}
                TouchPhase::Ended | TouchPhase::Cancelled => {
                    self.mouse_button(MouseButton::Left, false);
                    // 正在打字时软键盘可能被收起过，点一下重新叫出来。
                    if self.ime {
                        self.window.set_ime_allowed(true);
                    }
                }
            }
            return;
        }
        if !self.locked {
            self.sync_cursor();
        }
        let k = self.window.scale_factor();
        let at = Vec2::new((at.x / k) as f32, (at.y / k) as f32);
        let now = Instant::now();
        let act = match event.phase {
            TouchPhase::Started => {
                let window = self.window.inner_size().to_logical::<f32>(k);
                let size = (window.width, window.height);
                let slots = self.slot_boxes(size);
                self.touch.down(event.id, at, size.into(), &slots, now)
            }
            TouchPhase::Moved => {
                self.touch.moved(event.id, at);
                None
            }
            TouchPhase::Ended => self.touch.up(event.id, now),
            TouchPhase::Cancelled => {
                self.touch.cancel(event.id);
                None
            }
        };
        match act {
            Some(Act::Use) | Some(Act::Press(Button::Use)) => {
                self.note_press(mw_ui::Action::Use);
                self.use_pressed = true;
            }
            Some(Act::Slot(i)) => self.slot = Some(i),
            Some(Act::Press(Button::Bag)) => self.touch_key(UiKey::Inventory),
            Some(Act::Press(Button::Pause)) => self.touch_key(UiKey::Escape),
            Some(Act::Press(Button::SwapHands)) => self.touch_key(UiKey::SwapHands),
            Some(Act::Press(Button::Drop)) => self.throw_key(),
            Some(Act::Press(Button::Chat)) => {
                self.touch.clear();
                self.overlay.chat.open("");
                self.load_chat_names();
                self.sync_cursor();
            }
            Some(Act::Press(Button::Map)) => {
                self.touch.clear();
                self.overlay.map.open_at_player();
                self.sync_cursor();
            }
            Some(Act::Press(_)) | None => {}
        }
    }

    /// 按下界面键：开背包、暂停、副手切换或关掉当前窗口。
    pub(in crate::voxel_app) fn touch_key(&mut self, key: UiKey) {
        self.touch.clear();
        self.pad_ui.push(UiEvent::Key(key));
    }

    /// 快捷栏各格在屏幕上的触控热区（窄屏下外扩至至少 `36×36pt`）。
    fn slot_boxes(&self, size: (f32, f32)) -> Vec<(Vec2, f32)> {
        touch_slot_boxes(size, self.vui.ui.ui.settings.gui_scale)
    }
}

/// 计算快捷栏各格触控命中框：逻辑绘制缩放过小时外扩命中区至 `>= 36×36pt`（ADR-0010）。
pub(super) fn touch_slot_boxes(size: (f32, f32), gui_scale: f32) -> Vec<(Vec2, f32)> {
    const MIN_SLOT_PT: f32 = 36.0;
    let k = mw_ui::effective_scale(gui_scale, size);
    let raw = mw_ui::hud::hotbar_rects((size.0 / k, size.1 / k));
    let count = raw.len().max(1) as f32;
    let max_fit = ((size.0 - 8.0) / count).max(16.0);
    let side = (raw.first().map_or(MIN_SLOT_PT, |r| r.w * k)).max(MIN_SLOT_PT.min(max_fit));
    let total_w = side * count;
    let start_x = ((size.0 - total_w) * 0.5).max(4.0);
    let bottom = raw
        .first()
        .map_or(size.1 - 8.0, |r| (r.y + r.h) * k)
        .min(size.1);
    let y = (bottom - side).max(0.0);
    (0..raw.len())
        .map(|i| (Vec2::new(start_x + i as f32 * side, y), side))
        .collect()
}
