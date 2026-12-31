//! 从 `segmented` 拆出：`draw_segmented`。

use super::*;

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
    let glass = out.look == Look::Glass;
    let pill_bg = if state.enabled && glass {
        tokens.accent_dim
    } else if state.enabled {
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
        if !glass && state.enabled && pill.h >= 4.0 && pill.w >= 8.0 {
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
    // 上下各留出皮肤切边，矮轨道里的字跟着缩小，避免强调线压住字。
    let font_size = FONT_TITLE.min((rect.h - 9.0).max(FONT_CAPTION));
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
