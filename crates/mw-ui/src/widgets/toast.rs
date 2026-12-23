//! 多条堆叠语义 Toast 控件：最多同时展示 3 条 + `+N` 剩余角标，支持 4 级语义色与图标。
//!
//! 生命周期：`160ms` 滑入 / `3.5s` 滞留 / `220ms` 淡出（纯帧间隔 `dt` 推进，无墙钟读取）。
//! 开启 `reduced_motion` 后无滑入位移与渐隐持续脏帧；全部绘制函数零发声。

use std::collections::VecDeque;

use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::input::clamp_dt;
use crate::notice::NoticeLevel;
use crate::skin::Look;
use crate::tokens::{Breakpoint, Elevation, Radius, FONT_BODY, FONT_CAPTION, FONT_MICRO};

/// 同时可见的 Toast 上限。
pub const MAX_VISIBLE_TOASTS: usize = 3;
/// 滑入时长（160ms）。
pub const TOAST_SLIDE_IN: f32 = 0.160;
/// 默认滞留时长（3.5s）。
pub const TOAST_HOLD: f32 = 3.5;
/// 淡出时长（220ms）。
pub const TOAST_FADE_OUT: f32 = 0.220;

/// 单条活跃 Toast 的视觉状态。
#[derive(Clone, Debug, PartialEq)]
pub struct ToastItem {
    /// 提示文本。
    pub text: String,
    /// 语义级别。
    pub level: NoticeLevel,
    /// 已运行时间（秒）。
    pub elapsed: f32,
    /// 滞留时长（秒）。
    pub hold: f32,
    /// 重复合并次数（默认 1）。
    pub count: u32,
}

impl ToastItem {
    /// 构造一条新 Toast。
    pub fn new(text: impl Into<String>, level: NoticeLevel, hold: f32) -> Self {
        Self {
            text: text.into(),
            level,
            elapsed: 0.0,
            hold: hold.max(0.0),
            count: 1,
        }
    }

    /// 返回总生命周期（秒）；`reduced_motion` 下仅保留滞留阶段。
    pub fn total_duration(&self, reduced_motion: bool) -> f32 {
        if reduced_motion {
            self.hold
        } else {
            TOAST_SLIDE_IN + self.hold + TOAST_FADE_OUT
        }
    }

    /// 是否已完全结束并可移除。
    pub fn is_expired(&self, reduced_motion: bool) -> bool {
        self.elapsed >= self.total_duration(reduced_motion)
    }

    /// 当前不透明度因子（`0.0..=1.0`）。
    pub fn alpha(&self, reduced_motion: bool) -> f32 {
        if reduced_motion {
            return if self.is_expired(true) { 0.0 } else { 1.0 };
        }
        if self.elapsed < TOAST_SLIDE_IN {
            (self.elapsed / TOAST_SLIDE_IN).clamp(0.0, 1.0)
        } else if self.elapsed <= TOAST_SLIDE_IN + self.hold {
            1.0
        } else {
            let fade_t = (self.elapsed - TOAST_SLIDE_IN - self.hold) / TOAST_FADE_OUT;
            (1.0 - fade_t).clamp(0.0, 1.0)
        }
    }

    /// 当前水平滑入偏移（逻辑 px；`reduced_motion` 下恒为 `0.0`）。
    pub fn offset_x(&self, reduced_motion: bool) -> f32 {
        if reduced_motion || self.elapsed >= TOAST_SLIDE_IN {
            return 0.0;
        }
        let t = (self.elapsed / TOAST_SLIDE_IN).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - t) * (1.0 - t);
        (1.0 - ease) * 20.0
    }
}

/// 多条堆叠 Toast 队列（至多 3 条同屏，超额排队并展示 `+N` 角标）。
#[derive(Clone, Debug, Default)]
pub struct ToastStack {
    visible: Vec<ToastItem>,
    queued: VecDeque<(String, NoticeLevel, f32)>,
}

impl ToastStack {
    /// 创建空 Toast 堆栈。
    pub fn new() -> Self {
        Self::default()
    }

    /// 以默认滞留时长（`3.5s`）推入一条语义 Toast。
    pub fn push(&mut self, text: impl Into<String>, level: NoticeLevel) {
        self.push_for(text, level, TOAST_HOLD);
    }

    /// 以指定滞留时长推入一条语义 Toast（同类且同级消息自动去重并计数）。
    pub fn push_for(&mut self, text: impl Into<String>, level: NoticeLevel, hold: f32) {
        let text = text.into();
        if text.is_empty() {
            return;
        }
        if let Some(existing) = self
            .visible
            .iter_mut()
            .find(|t| t.text == text && t.level == level)
        {
            existing.count = existing.count.saturating_add(1);
            existing.elapsed = existing.elapsed.min(TOAST_SLIDE_IN);
            return;
        }
        if self.visible.len() < MAX_VISIBLE_TOASTS {
            self.visible.push(ToastItem::new(text, level, hold));
        } else {
            self.queued.push_back((text, level, hold.max(0.0)));
        }
    }

    /// 推进一帧动画时间；返回是否仍有视觉运动变化（`reduced_motion` 下仅过期换条时为真）。
    pub fn tick(&mut self, dt: f32, reduced_motion: bool) -> bool {
        let dt = clamp_dt(dt);
        if dt <= 0.0 || self.visible.is_empty() {
            return false;
        }
        let mut visual_changed = false;
        for item in &mut self.visible {
            let prev_anim = !reduced_motion
                && (item.elapsed < TOAST_SLIDE_IN || item.elapsed >= TOAST_SLIDE_IN + item.hold);
            item.elapsed += dt;
            if prev_anim
                || (!reduced_motion
                    && (item.elapsed < TOAST_SLIDE_IN
                        || item.elapsed >= TOAST_SLIDE_IN + item.hold))
            {
                visual_changed = true;
            }
        }
        let before = self.visible.len();
        self.visible.retain(|item| !item.is_expired(reduced_motion));
        if self.visible.len() != before {
            visual_changed = true;
        }
        while self.visible.len() < MAX_VISIBLE_TOASTS {
            let Some((text, level, hold)) = self.queued.pop_front() else {
                break;
            };
            self.visible.push(ToastItem::new(text, level, hold));
            visual_changed = true;
        }
        visual_changed
    }

    /// 当前同屏展示的 Toast 切片（长度 `<= 3`）。
    pub fn visible(&self) -> &[ToastItem] {
        &self.visible
    }

    /// 仍在队列中等待展示的条数（对应 `+N` 角标）。
    pub fn queued_len(&self) -> usize {
        self.queued.len()
    }

    /// 总条数（可见 + 排队）。
    pub fn total_len(&self) -> usize {
        self.visible.len() + self.queued.len()
    }
}

/// 在指定右上角锚点向下堆叠绘制语义 Toast（E4 海拔，零发声）。
pub fn draw_toasts(
    out: &mut DrawList,
    anchor: Rect,
    stack: &ToastStack,
    reduced_motion: bool,
    breakpoint: Breakpoint,
) {
    if stack.visible().is_empty() || anchor.w <= 0.0 || anchor.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let radius = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R3.corners()
    };
    let card_w = anchor.w.min(if breakpoint == Breakpoint::Compact {
        260.0
    } else {
        300.0
    });
    let card_h = 34.0;
    let gap = 6.0;
    let mut y = anchor.y;

    for item in stack.visible() {
        let alpha = item.alpha(reduced_motion);
        if alpha <= 0.0 {
            continue;
        }
        let ox = item.offset_x(reduced_motion);
        let card = Rect::new(anchor.right() - card_w + ox, y, card_w, card_h);
        let (sem, icon) = match item.level {
            NoticeLevel::Info => (tokens.func_fluid, IconKind::Info),
            NoticeLevel::Success => (tokens.func_logistics, IconKind::Success),
            NoticeLevel::Warning => (tokens.func_power, IconKind::Warn),
            NoticeLevel::Error => (tokens.func_danger, IconKind::Close),
        };
        let a_u8 = |base: u8| -> u8 { (base as f32 * alpha).round() as u8 };
        out.skin("toast_frame", card, |out| {
            if out.look != Look::Classic {
                if let Some(mut sh) = Elevation::E4.shadow(radius) {
                    sh.alpha = a_u8(sh.alpha);
                    out.shadow(card, sh);
                }
            }
            out.fill_rounded(card, radius, tokens.surface_elevated.with_alpha(a_u8(245)));
            out.frame_rounded(card, radius, sem.border.with_alpha(a_u8(sem.border.3)), 1.0);
        });
        // 左侧 3px 功能色强调竖条。
        out.fill(
            Rect::new(card.x, card.y, 3.0, card.h),
            sem.fg.with_alpha(a_u8(255)),
        );
        out.icon(
            Rect::new(card.x + 10.0, card.y + (card.h - 14.0) * 0.5, 14.0, 14.0),
            icon,
            sem.fg.with_alpha(a_u8(255)),
        );
        let label = if item.count > 1 {
            format!("{} ×{}", item.text, item.count)
        } else {
            item.text.clone()
        };
        out.styled_text(
            card.x + 30.0,
            card.y + (card.h - FONT_BODY) * 0.5,
            label,
            FONT_BODY,
            FontStyle::Regular,
            Some((card.w - 38.0).max(0.0)),
            tokens.text_primary.with_alpha(a_u8(255)),
            Align::Left,
        );
        y += card_h + gap;
    }

    if stack.queued_len() > 0 {
        let badge = Rect::new(anchor.right() - 42.0, y, 42.0, 18.0);
        out.fill_rounded(badge, Radius::R4.corners(), tokens.surface_elevated);
        out.frame_rounded(
            badge,
            Radius::R4.corners(),
            tokens.accent_primary.border,
            1.0,
        );
        out.styled_text(
            badge.x + badge.w * 0.5,
            badge.y + (badge.h - FONT_MICRO.min(FONT_CAPTION)) * 0.5,
            format!("+{}", stack.queued_len()),
            FONT_MICRO,
            FontStyle::MonoNumeric,
            None,
            tokens.accent_primary.fg,
            Align::Center,
        );
    }
}
