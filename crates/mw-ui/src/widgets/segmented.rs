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

/// 分段器推荐最少选项数。
pub const SEGMENT_MIN: usize = 2;
/// 分段器推荐最多选项数。
pub const SEGMENT_MAX: usize = 5;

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

/// 绘制分段选择器（零发声，自适应暗/浅/经典外观）。
pub fn draw_segmented(
    out: &mut DrawList,
    rect: Rect,
    labels: &[&str],
    state: &SegmentedState,
    reduced_motion: bool,
) {
    if labels.is_empty() || rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let outer_r = if classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    let pill_r = if classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };
    let n = labels.len().min(SEGMENT_MAX);
    let rects = segment_rects(rect, n);
    let active_idx = state.selected.min(n - 1);

    // 外轨道：E0 内凹槽。
    out.skin("panel_inset", rect, |out| {
        out.fill_rounded(rect, outer_r, tokens.surface_recessed);
        out.frame_rounded(rect, outer_r, tokens.border_default, 1.0);
    });

    // 高亮选中滑块底板。
    let pos = if reduced_motion {
        active_idx as f32
    } else {
        state.slide.value().clamp(0.0, (n - 1) as f32)
    };
    let seg_w = rects[0].w;
    let pill = Rect::new(rects[0].x + seg_w * pos, rects[0].y, seg_w, rects[0].h);
    let pill_bg = if state.enabled {
        tokens.surface_elevated
    } else {
        tokens.surface_base
    };
    out.skin("tab_active", pill, |out| {
        out.fill_rounded(pill, pill_r, pill_bg);
        if !classic && state.enabled {
            out.highlight_edge(pill, pill_r, tokens.border_highlight);
        }
        out.frame_rounded(
            pill,
            pill_r,
            if state.enabled {
                tokens.accent_primary.border
            } else {
                tokens.border_subtle
            },
            1.0,
        );
        if state.enabled && pill.h >= 4.0 && pill.w >= 8.0 {
            out.fill(
                Rect::new(
                    pill.x + 4.0,
                    pill.bottom() - 2.0,
                    (pill.w - 8.0).max(0.0),
                    2.0,
                ),
                tokens.accent_primary.fg,
            );
        }
    });

    // 悬停提示与各段标签。
    let font_size = FONT_TITLE.min(rect.h.max(FONT_CAPTION));
    for (i, (seg, label)) in rects.iter().zip(labels.iter().take(n)).enumerate() {
        if state.hover == Some(i) && i != active_idx && state.enabled {
            out.fill_rounded(
                seg.inset(1.0),
                pill_r,
                tokens.surface_elevated.with_alpha(96),
            );
        }
        let fg = if !state.enabled {
            tokens.text_disabled
        } else if i == active_idx {
            tokens.text_primary
        } else {
            tokens.text_secondary
        };
        let style = if i == active_idx {
            FontStyle::Semibold
        } else {
            FontStyle::Regular
        };
        out.styled_text(
            seg.x + seg.w * 0.5,
            seg.y + (seg.h - font_size) * 0.5,
            *label,
            font_size,
            style,
            Some((seg.w - 6.0).max(0.0)),
            fg,
            Align::Center,
        );
        crate::draw::hint_tab(
            out,
            *seg,
            label,
            i == active_idx,
            state.enabled,
            state.hover == Some(i),
            state.focused && i == active_idx,
        );
    }

    if state.focused && state.enabled {
        draw_double_focus_ring(out, rect, outer_r, tokens);
    }
}
