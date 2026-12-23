//! 滑动胶囊 Toggle 开关控件：圆角轨（`R4`）+ 圆形滑块 + 90ms 过渡动画。
//!
//! 仅事件处理方法产出 [`UiSound::Toggle`] / [`UiSound::Denied`]，绘制函数零发声。

use crate::anim::{Tween, HOVER_DURATION};
use crate::draw::{DrawList, Rect};
use crate::input::Key;
use crate::keybinds::gamepad::PadButton;
use crate::skin::Look;
use crate::tokens::{Breakpoint, Radius, TOUCH_TARGET_MIN};
use crate::ui_audio::UiSound;
use crate::widgets::button::{draw_double_focus_ring, expand_hitbox, lerp_color};

/// 桌面标准开关轨道宽度（pt）。
pub const TOGGLE_WIDTH: f32 = 36.0;
/// 桌面标准开关轨道高度（pt）。
pub const TOGGLE_HEIGHT: f32 = 20.0;

/// Toggle 开关状态与 90ms 过渡动画通道。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToggleState {
    /// 当前开关布尔值。
    pub on: bool,
    /// 指针是否悬停。
    pub hover: bool,
    /// 是否持有键盘或手柄焦点。
    pub focused: bool,
    /// 是否可交互。
    pub enabled: bool,
    /// 滑块位置插值（`0.0` 关，`1.0` 开）。
    pub anim: Tween,
}

impl ToggleState {
    /// 构造指定初始状态的开关。
    pub fn new(on: bool) -> Self {
        Self {
            on,
            hover: false,
            focused: false,
            enabled: true,
            anim: Tween::new(f32::from(on), HOVER_DURATION),
        }
    }

    /// 设定目标状态；若 `reduced_motion` 为真则立刻贴合终态。
    pub fn set_on(&mut self, on: bool, reduced_motion: bool) {
        self.on = on;
        if reduced_motion {
            self.anim.snap(f32::from(on));
        } else {
            self.anim.set_target(f32::from(on));
        }
    }

    /// 翻转开关状态并返回语义音效（禁用态拒绝并返回 [`UiSound::Denied`]）。
    pub fn toggle(&mut self, reduced_motion: bool) -> UiSound {
        if !self.enabled {
            return UiSound::Denied;
        }
        self.set_on(!self.on, reduced_motion);
        UiSound::Toggle(self.on)
    }

    /// 推进滑块过渡动画，返回是否产生视觉变化。
    pub fn tick(&mut self, dt: f32, reduced_motion: bool) -> bool {
        self.anim.step(dt, reduced_motion)
    }

    /// 是否仍在过渡动画中。
    pub fn is_settling(&self) -> bool {
        self.anim.is_settling()
    }

    /// 处理聚焦态键盘切换（`Enter`）。
    pub fn handle_key(&mut self, key: Key, reduced_motion: bool) -> Option<UiSound> {
        if !self.focused {
            return None;
        }
        (key == Key::Enter).then(|| self.toggle(reduced_motion))
    }

    /// 处理聚焦态手柄确认键切换。
    pub fn handle_pad(&mut self, btn: PadButton, reduced_motion: bool) -> Option<UiSound> {
        if !self.focused {
            return None;
        }
        (btn == PadButton::South).then(|| self.toggle(reduced_motion))
    }
}

/// 返回开关命中热区（`Compact` 断点下自动扩展至 ≥ 44×44pt）。
pub fn toggle_hit_rect(track: Rect, breakpoint: Breakpoint) -> Rect {
    expand_hitbox(track, breakpoint, TOUCH_TARGET_MIN)
}

/// 绘制滑动胶囊 Toggle 开关（零发声，适配暗/浅/经典外观）。
pub fn draw_toggle(out: &mut DrawList, rect: Rect, state: &ToggleState, reduced_motion: bool) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let track_h = rect
        .h
        .min(TOGGLE_HEIGHT.max(rect.h * 0.5))
        .max(8.0)
        .min(rect.h);
    let track_w = rect.w.min(TOGGLE_WIDTH.max(track_h * 1.6));
    let track = Rect::new(
        rect.x + (rect.w - track_w) * 0.5,
        rect.y + (rect.h - track_h) * 0.5,
        track_w,
        track_h,
    );
    let radius = if classic {
        Radius::R0.corners()
    } else {
        Radius::R4.corners()
    };
    let t = if reduced_motion {
        f32::from(state.on)
    } else {
        state.anim.value().clamp(0.0, 1.0)
    };
    let off_bg = tokens.surface_recessed;
    let on_bg = tokens.accent_primary.fg;
    let mut bg = lerp_color(off_bg, on_bg, t);
    let mut border = if state.on || (state.hover && state.enabled) {
        tokens.accent_primary.fg
    } else {
        tokens.border_subtle
    };
    if !state.enabled {
        bg = lerp_color(bg, tokens.surface_base, 0.5);
        border = tokens.text_disabled;
    }
    let track_elem = if state.on { "toggle_on" } else { "toggle_off" };
    out.skin(track_elem, track, |out| {
        out.fill_rounded(track, radius, bg);
        out.frame_rounded(track, radius, border, 1.0);
    });

    let pad = 2.0;
    let knob_d = (track.h - pad * 2.0).max(4.0);
    let travel = (track.w - pad * 2.0 - knob_d).max(0.0);
    let knob = Rect::new(track.x + pad + travel * t, track.y + pad, knob_d, knob_d);
    let knob_color = if !state.enabled {
        tokens.text_disabled
    } else if state.on {
        tokens.text_on_accent
    } else {
        tokens.text_primary
    };
    out.skin("toggle_knob", knob, |out| {
        out.fill_rounded(knob, radius, knob_color);
        if !classic && state.enabled {
            out.frame_rounded(knob, radius, tokens.border_default.with_alpha(96), 1.0);
        }
    });
    if state.focused && state.enabled {
        draw_double_focus_ring(out, track, radius, tokens);
    }
    crate::draw::hint_toggle(
        out,
        track,
        state.on,
        state.enabled,
        state.hover,
        state.focused,
    );
}
