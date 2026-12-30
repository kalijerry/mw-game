//! 设置页主框架绘制：外框面板、左侧/顶部页签导航栏、裁切滚动分组视口与底部完成按钮。

use super::layout::{build_rows, FormRow, Geometry, HEADER_H, ROW_H};
use super::sections::{describe_entry, tab_icon};
use super::*;
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION, FONT_H2, FONT_MICRO, FONT_TITLE};
use crate::widgets::{
    draw_button, scrollbar, tab_styled, ButtonOptions, ButtonState, ButtonVariant, TabLayout,
};

impl SettingsPage {
    /// 绘制分组设置页（零发声，适配暗色「暮锻」、浅色「瓷昼」与兼容「经典」档）。
    pub fn draw(&self, size: (f32, f32), pointer: (f32, f32), s: &Settings, out: &mut DrawList) {
        let g = self.geo(size, s);
        let entries = self.entries(s);
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let panel_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R3.corners()
        };
        let reduced = s.accessibility.reduces_motion();

        out.skin("panel_menu", g.panel, |out| {
            out.fill_rounded(g.panel, panel_r, tokens.surface_base);
            if !classic {
                out.highlight_edge(g.panel, panel_r, tokens.border_highlight);
            }
            out.frame_rounded(g.panel, panel_r, tokens.border_default, 1.5);
        });
        out.styled_text(
            g.panel.x + PAD,
            g.panel.y + 9.0,
            crate::i18n::tr("settings.title"),
            FONT_H2,
            FontStyle::Semibold,
            Some((g.panel.w - 2.0 * PAD).max(60.0)),
            tokens.text_primary,
            Align::Left,
        );

        let tab_layout = if g.sidebar {
            TabLayout::Sidebar
        } else {
            TabLayout::Horizontal
        };
        for (i, r) in g.tabs.iter().enumerate() {
            let active = i == self.tab;
            let hover = r.contains(pointer.0, pointer.1);
            let title = crate::i18n::tr(TABS[i].0);
            if g.sidebar {
                tab_styled(out, *r, "", tab_layout, active, hover, false);
                let icon_c = if active {
                    tokens.accent_primary.fg
                } else {
                    tokens.text_secondary
                };
                out.icon(
                    Rect::new(r.x + 10.0, r.y + 9.0, 14.0, 14.0),
                    tab_icon(i),
                    icon_c,
                );
                out.styled_text(
                    r.x + 30.0,
                    r.y + (r.h - FONT_BODY) * 0.5,
                    title,
                    FONT_BODY,
                    if active {
                        FontStyle::Semibold
                    } else {
                        FontStyle::Regular
                    },
                    Some((r.w - 36.0).max(20.0)),
                    if active || hover {
                        tokens.text_primary
                    } else {
                        tokens.text_secondary
                    },
                    Align::Left,
                );
            } else {
                tab_styled(out, *r, &title, tab_layout, active, hover, false);
            }
        }

        let (rows, offsets, content_h) = build_rows(self.tab, &entries, g.cols);
        let scroll = self.clamped_scroll(&g, &entries);
        let mut preview_hover = None;
        out.with_clip(g.viewport, |out| {
            for (row, &off) in rows.iter().zip(offsets.iter()) {
                let y = g.viewport.y + off - scroll;
                match row {
                    FormRow::Header(key) => {
                        if y + HEADER_H < g.viewport.y || y > g.viewport.bottom() {
                            continue;
                        }
                        let mut width = g.viewport.w - 4.0;
                        let status = match *key {
                            "settings.group.shading" => s.active_backend_label(),
                            "settings.group.upscale" if cfg!(target_os = "windows") => {
                                s.upscale.active_label()
                            }
                            _ => None,
                        };
                        if let Some(actual) = status {
                            let limit = (crate::widgets::text_width_at(&actual, FONT_MICRO) + 4.)
                                .min(width * 0.6);
                            out.styled_text(
                                g.viewport.right() - 2.,
                                y + 6.,
                                actual,
                                FONT_MICRO,
                                FontStyle::Regular,
                                Some(limit),
                                tokens.text_secondary,
                                Align::Right,
                            );
                            width -= limit + 6.;
                        }
                        out.styled_text(
                            g.viewport.x + 2.0,
                            y + 5.0,
                            crate::i18n::tr(key),
                            FONT_CAPTION,
                            FontStyle::Semibold,
                            Some(width),
                            tokens.accent_primary.fg,
                            Align::Left,
                        );
                        out.fill(
                            Rect::new(g.viewport.x, y + HEADER_H - 2.0, g.viewport.w, 1.0),
                            tokens.border_subtle,
                        );
                    }
                    FormRow::Items(indices) => {
                        if y + ROW_H < g.viewport.y || y > g.viewport.bottom() {
                            continue;
                        }
                        for (col, &idx) in indices.iter().enumerate() {
                            let w = if indices.len() == 1
                                && matches!(entries.get(idx), Some(Entry::Device(_)))
                            {
                                g.viewport.w
                            } else {
                                g.cell_w
                            };
                            let r = Rect::new(
                                g.viewport.x + col as f32 * (g.cell_w + GAP),
                                y,
                                w,
                                ROW_H - 4.0,
                            );
                            if g.preview.is_some()
                                && self.hovered.is_some()
                                && g.viewport.contains(pointer.0, pointer.1)
                                && r.contains(pointer.0, pointer.1)
                            {
                                preview_hover = Some(idx);
                            }
                            self.draw_entry(out, r, idx, &entries[idx], pointer, s, reduced, &g);
                        }
                    }
                }
            }
        });

        if let Some(t) = self.track(&g, &entries) {
            scrollbar(
                out,
                t,
                scroll.round() as usize,
                content_h.ceil().max(1.0) as usize,
                g.viewport.h.floor().max(1.0) as usize,
                self.bar_drag,
            );
        }

        if let Some(rect) = g.preview {
            self.draw_preview(out, rect, &entries, preview_hover, s);
        }
        self.draw_description_bar(out, &g, &entries, s);

        let done_opts = ButtonOptions {
            variant: ButtonVariant::Primary,
            state: ButtonState {
                hover: g.done.contains(pointer.0, pointer.1),
                ..ButtonState::default()
            },
            reduced_motion: reduced,
            breakpoint: g.breakpoint,
            ..ButtonOptions::default()
        };
        draw_button(out, g.done, &crate::i18n::tr("settings.done"), &done_opts);
    }

    fn draw_description_bar(
        &self,
        out: &mut DrawList,
        g: &Geometry,
        entries: &[Entry],
        s: &Settings,
    ) {
        let tokens = out.look.tokens();
        let r = g.desc_rect;
        let rad = if out.look == Look::Classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };
        let active_idx = self.hovered.or_else(|| self.focus.map(|f| f.index));
        let active_entry = active_idx.and_then(|i| entries.get(i));
        let notice = self.notice(s);
        let (mut text, badge, mut warn) = describe_entry(self.tab, active_entry, s);
        let is_audio_err = is_audio_tab(self.tab) && notice.is_some();
        if is_audio_err || active_entry.is_none() {
            if let Some(msg) = notice {
                text = msg;
                warn = true;
            }
        }
        let bg = if warn {
            tokens.func_power.bg
        } else {
            tokens.surface_recessed
        };
        let border = if warn {
            tokens.func_power.border
        } else {
            tokens.border_subtle
        };
        out.fill_rounded(r, rad, bg);
        out.frame_rounded(r, rad, border, 1.0);
        let icon = if warn { IconKind::Warn } else { IconKind::Info };
        let icon_c = if warn {
            tokens.func_power.fg
        } else {
            tokens.accent_primary.fg
        };
        out.icon(
            Rect::new(r.x + 8.0, r.y + (r.h - 14.0) * 0.5, 14.0, 14.0),
            icon,
            icon_c,
        );
        let badge_w = if let Some(b) = badge {
            let lbl = crate::i18n::tr(b.label_key());
            let bw = (crate::widgets::text_width_at(&lbl, FONT_MICRO) + 14.0).min(130.0);
            let br = Rect::new(r.right() - bw - 6.0, r.y + (r.h - 18.0) * 0.5, bw, 18.0);
            out.fill_rounded(br, Radius::R4.corners(), tokens.accent_primary.bg);
            out.frame_rounded(br, Radius::R4.corners(), tokens.accent_primary.border, 1.0);
            out.styled_text(
                br.x + br.w * 0.5,
                br.y + (br.h - FONT_MICRO) * 0.5,
                lbl,
                FONT_MICRO,
                FontStyle::Semibold,
                Some((br.w - 8.0).max(12.0)),
                tokens.accent_primary.fg,
                Align::Center,
            );
            bw + 12.0
        } else {
            0.0
        };
        let text_color = if is_audio_err {
            out.look.palette().map_or(crate::theme::WARN, |p| p.warn)
        } else if warn {
            tokens.text_primary
        } else {
            tokens.text_secondary
        };
        out.styled_text(
            r.x + 28.0,
            r.y + (r.h - FONT_CAPTION.min(FONT_TITLE)) * 0.5,
            text,
            FONT_CAPTION,
            FontStyle::Regular,
            Some((r.w - 36.0 - badge_w).max(20.0)),
            text_color,
            Align::Left,
        );
    }
}
