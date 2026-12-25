//! 统一滚动条与带 `PushClip`/`PopClip` 裁切闭合保证的滚动视口容器。
//!
//! 供通用界面、金属工控窗口与物品选择器共享滑块几何计算，消除多套不一致实现。

use crate::draw::{DrawList, Rect};
use crate::skin::Look;
use crate::theme::*;
use crate::tokens::Radius;

/// 最小滑块高度（逻辑像素）。
pub const MIN_THUMB_HEIGHT: f32 = 14.0;

/// 计算竖向滚动条滑块矩形（无溢出或非法轨道时返回 `None`）。
pub fn scrollbar_thumb_rect(
    track: Rect,
    first: usize,
    total: usize,
    visible: usize,
) -> Option<Rect> {
    if total <= visible || total == 0 || track.h <= 0.0 || track.w <= 0.0 {
        return None;
    }
    let frac = (visible as f32 / total as f32).clamp(0.0, 1.0);
    let h = (track.h * frac).max(MIN_THUMB_HEIGHT).min(track.h);
    let max_first = total - visible;
    let y = track.y + (track.h - h) * (first.min(max_first) as f32 / max_first as f32);
    let inset = if track.w >= 4.0 { 1.0 } else { 0.0 };
    Some(Rect::new(
        track.x + inset,
        y,
        (track.w - 2.0 * inset).max(0.0),
        h,
    ))
}

/// 通用竖向滚动条：`active` 表示正在悬停或拖动滑块。
pub fn scrollbar(
    out: &mut DrawList,
    track: Rect,
    first: usize,
    total: usize,
    visible: usize,
    active: bool,
) {
    if track.w <= 0.0 || track.h <= 0.0 {
        return;
    }
    if out.look == Look::Glass {
        glass_scrollbar(out, track, first, total, visible, active);
        return;
    }
    out.skin("scroll_track", track, |out| {
        out.fill(track, SLOT);
        out.frame(track, PANEL_EDGE, 1.0);
    });
    if let Some(thumb) = scrollbar_thumb_rect(track, first, total, visible) {
        out.skin("scroll_thumb", thumb, |out| {
            out.fill(thumb, if active { ACCENT } else { ACCENT_DIM });
        });
    }
}

/// 「玻璃」外观的细滚动条：没有槽，只有一根浮着的圆条，拖动时变宽变亮。
fn glass_scrollbar(
    out: &mut DrawList,
    track: Rect,
    first: usize,
    total: usize,
    visible: usize,
    active: bool,
) {
    let Some(thumb) = scrollbar_thumb_rect(track, first, total, visible) else {
        return;
    };
    let tokens = out.look.tokens();
    let (w, color) = if active {
        (6.0, tokens.accent_primary.fg)
    } else {
        (4.0, tokens.text_secondary.with_alpha(110))
    };
    let w = thumb.w.min(w);
    let bar = Rect::new(thumb.right() - w, thumb.y, w, thumb.h);
    out.skin("scroll_thumb", bar, |out| {
        out.fill_rounded(bar, Radius::R4.corners(), color);
    });
}

/// 滚动视口容器：管理内容滚动偏移，自动成对闭合 `PushClip` 与 `PopClip`。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollViewport {
    /// 视口外框矩形（逻辑像素）。
    pub rect: Rect,
    /// 内容总高度（逻辑像素）。
    pub content_height: f32,
    /// 当前滚动偏移（逻辑像素）。
    pub offset: f32,
    /// 溢出时右侧滚动条轨道宽度（逻辑像素）。
    pub track_width: f32,
}

impl ScrollViewport {
    /// 以默认 `6pt` 滚动条轨道宽度创建滚动视口。
    pub fn new(rect: Rect, content_height: f32) -> Self {
        let mut vp = Self {
            rect,
            content_height: content_height.max(0.0),
            offset: 0.0,
            track_width: 6.0,
        };
        vp.clamp();
        vp
    }

    /// 返回允许的最大滚动偏移。
    pub fn max_offset(&self) -> f32 {
        (self.content_height - self.rect.h).max(0.0)
    }

    /// 将当前滚动偏移钳制到合法区间 `[0, max_offset]`。
    pub fn clamp(&mut self) {
        let max_off = self.max_offset();
        if !self.offset.is_finite() {
            self.offset = 0.0;
        }
        self.offset = self.offset.clamp(0.0, max_off);
    }

    /// 按像素增量滚动内容。
    pub fn scroll_by(&mut self, delta_y: f32) {
        if delta_y.is_finite() {
            self.offset += delta_y;
            self.clamp();
        }
    }

    /// 是否需要显示滚动条。
    pub fn overflows(&self) -> bool {
        self.content_height > self.rect.h && self.rect.h > 0.0
    }

    /// 返回内容裁切矩形（溢出时让出右侧滚动条宽度）。
    pub fn content_rect(&self) -> Rect {
        let reserve = if self.overflows() {
            (self.track_width + 2.0).min(self.rect.w)
        } else {
            0.0
        };
        Rect::new(
            self.rect.x,
            self.rect.y,
            (self.rect.w - reserve).max(0.0),
            self.rect.h.max(0.0),
        )
    }

    /// 返回滚动条轨道矩形（未溢出时返回 `None`）。
    pub fn track_rect(&self) -> Option<Rect> {
        if !self.overflows() || self.rect.w <= 0.0 {
            return None;
        }
        let w = self.track_width.min(self.rect.w);
        Some(Rect::new(
            self.rect.right() - w,
            self.rect.y,
            w,
            self.rect.h,
        ))
    }

    /// 在裁切区域内渲染视口内容并按需绘制统一滚动条。
    ///
    /// 保证每压入一次 `PushClip` 必弹出一次 `PopClip`；回调接收 `(out, content_rect, offset)`。
    pub fn draw(&self, out: &mut DrawList, active: bool, f: impl FnOnce(&mut DrawList, Rect, f32)) {
        let clip = self.content_rect();
        if clip.w > 0.0 && clip.h > 0.0 {
            let offset = if self.offset.is_finite() {
                self.offset.clamp(0.0, self.max_offset())
            } else {
                0.0
            };
            out.with_clip(clip, |out| {
                f(out, clip, offset);
            });
        }
        if let Some(track) = self.track_rect() {
            let total = self.content_height.ceil().max(1.0) as usize;
            let visible = self.rect.h.floor().max(1.0) as usize;
            let first = self.offset.clamp(0.0, self.max_offset()).round() as usize;
            scrollbar(out, track, first, total, visible, active);
        }
    }
}
