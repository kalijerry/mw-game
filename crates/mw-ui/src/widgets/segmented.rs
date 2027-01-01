//! 分段选择器（Segmented Control）：2–5 项紧凑互斥单选条与滑块底板。
//!
//! 仅事件处理方法产出 [`UiSound::Tab`] / [`UiSound::Denied`]，绘制函数零发声。

use crate::anim::{Tween, HOVER_DURATION};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::input::{Key, UiEvent};
use crate::keybinds::gamepad::{NavDir, PadButton};
use crate::skin::Look;
use crate::tokens::{Breakpoint, Radius, FONT_CAPTION, FONT_TITLE, TOUCH_TARGET_MIN};
use crate::ui_audio::UiSound;
use crate::widgets::button::{draw_double_focus_ring, expand_hitbox};
mod draw_segmented_ops;
pub use draw_segmented_ops::draw_segmented;

/// 分段器推荐最少选项数。
pub const SEGMENT_MIN: usize = 2;
/// 分段器最多选项数（覆盖 ADR 0019 的六档预设）。
pub const SEGMENT_MAX: usize = 6;

/// 分段选择器状态与高亮滑块动画通道。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentedState {
    /// 当前选中项下标。
    pub selected: usize,
    /// 当前悬停项下标。
    pub hover: Option<usize>,
    /// 是否持有键盘或手柄焦点。
    pub focused: bool,
    /// 是否可交互。
    pub enabled: bool,
    /// 选中滑块位置的平滑下标插值。
    pub slide: Tween,
}

impl SegmentedState {
    /// 构造默认选中 `selected` 的分段器状态。
    pub fn new(selected: usize) -> Self {
        Self {
            selected,
            hover: None,
            focused: false,
            enabled: true,
            slide: Tween::new(selected as f32, HOVER_DURATION),
        }
    }

    /// 选中指定下标并按需发出 [`UiSound::Tab`]。
    pub fn select(&mut self, index: usize, count: usize, reduced_motion: bool) -> Option<UiSound> {
        if !self.enabled {
            return Some(UiSound::Denied);
        }
        let n = count.clamp(1, SEGMENT_MAX);
        let next = index.min(n - 1);
        if next == self.selected {
            return None;
        }
        self.selected = next;
        if reduced_motion {
            self.slide.snap(next as f32);
        } else {
            self.slide.set_target(next as f32);
        }
        Some(UiSound::Tab)
    }

    /// 按左右方向步进选项。
    pub fn move_dir(&mut self, dir: NavDir, count: usize, reduced_motion: bool) -> Option<UiSound> {
        let n = count.clamp(1, SEGMENT_MAX);
        let next = match dir {
            NavDir::Left => self.selected.saturating_sub(1),
            NavDir::Right => (self.selected + 1).min(n - 1),
            NavDir::Up | NavDir::Down => return None,
        };
        self.select(next, n, reduced_motion)
    }

    /// 推进选中滑块动画，返回是否产生视觉变化。
    pub fn tick(&mut self, dt: f32, reduced_motion: bool) -> bool {
        self.slide.step(dt, reduced_motion)
    }

    /// 是否仍在过渡动画中。
    pub fn is_settling(&self) -> bool {
        self.slide.is_settling()
    }

    /// 处理聚焦态手柄方向键。
    pub fn handle_pad(
        &mut self,
        btn: PadButton,
        count: usize,
        reduced_motion: bool,
    ) -> Option<UiSound> {
        if !self.focused {
            return None;
        }
        match btn {
            PadButton::DpadLeft | PadButton::LeftBumper => {
                self.move_dir(NavDir::Left, count, reduced_motion)
            }
            PadButton::DpadRight | PadButton::RightBumper => {
                self.move_dir(NavDir::Right, count, reduced_motion)
            }
            _ => None,
        }
    }

    /// 处理鼠标移动、左键点击与键盘方向键事件。
    pub fn handle_event(
        &mut self,
        rect: Rect,
        count: usize,
        pointer: (f32, f32),
        ev: &UiEvent,
        breakpoint: Breakpoint,
        reduced_motion: bool,
    ) -> Option<UiSound> {
        let rects = segment_rects(rect, count);
        match *ev {
            UiEvent::Move { x, y } => {
                let hit = expand_hitbox(rect, breakpoint, TOUCH_TARGET_MIN);
                self.hover = if hit.contains(x, y) {
                    rects.iter().position(|r| x >= r.x && x < r.right())
                } else {
                    None
                };
                None
            }
            UiEvent::Press {
                button: crate::input::Button::Left,
                ..
            } => {
                let (x, y) = pointer;
                let hit = expand_hitbox(rect, breakpoint, TOUCH_TARGET_MIN);
                if !hit.contains(x, y) {
                    return None;
                }
                let idx = rects
                    .iter()
                    .position(|r| x >= r.x && x < r.right())
                    .unwrap_or_else(|| rects.len().saturating_sub(1));
                self.select(idx, count, reduced_motion)
            }
            UiEvent::Key(key) if self.focused => match key {
                Key::Left | Key::PrevPage => self.move_dir(NavDir::Left, count, reduced_motion),
                Key::Right | Key::NextPage => self.move_dir(NavDir::Right, count, reduced_motion),
                _ => None,
            },
            _ => None,
        }
    }
}

/// 返回分段器整体命中热区（`Compact` 断点下高度 ≥ 44pt）。
pub fn segmented_hit_rect(rect: Rect, breakpoint: Breakpoint) -> Rect {
    expand_hitbox(rect, breakpoint, TOUCH_TARGET_MIN)
}

/// 将外框均分为至多 [`SEGMENT_MAX`] 个子段矩形。
pub fn segment_rects(rect: Rect, count: usize) -> Vec<Rect> {
    let n = count.clamp(1, SEGMENT_MAX);
    let inner = rect.inset(2.0);
    if inner.w <= 0.0 || inner.h <= 0.0 {
        return vec![Rect::new(rect.x, rect.y, 0.0, 0.0); n];
    }
    let seg_w = inner.w / n as f32;
    (0..n)
        .map(|i| Rect::new(inner.x + seg_w * i as f32, inner.y, seg_w, inner.h))
        .collect()
}
