//! 新建世界页的可选玩法包卡片绘制与语义开关提示发射。

use crate::draw::{Align, Corners, DrawList, FontStyle, Rect};
use crate::title::create::CreatePage;
use crate::title::PackSelection;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION};
use crate::widgets::{draw_focus_ring, draw_segmented, segment_rects, SegmentedState};

impl CreatePage {
    /// 版本三选一，排在最上面：建好后不能改。
    pub(super) fn draw_edition(
        &self,
        out: &mut DrawList,
        reduced: bool,
        hover: impl Fn(Rect) -> bool,
    ) {
        let seg = self.edition_segmented();
        out.styled_text(
            seg.x,
            seg.y - 16.0,
            crate::i18n::tr("ui.title.edition_label"),
            FONT_CAPTION,
            FontStyle::Semibold,
            Some(seg.w),
            out.look.tokens().text_secondary,
            Align::Left,
        );
        let labels = [
            crate::i18n::tr("ui.title.edition_full"),
            crate::i18n::tr("ui.title.edition_light"),
            crate::i18n::tr("ui.title.edition_sky"),
        ];
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let mut state = SegmentedState::new(self.edition as usize);
        state.focused = self.focus == Some(0);
        if hover(seg) {
            state.hover = segment_rects(seg, 3)
                .iter()
                .position(|r| self.pointer.0 >= r.x && self.pointer.0 < r.right());
        }
        draw_segmented(out, seg, &refs, &state, reduced);
    }

    /// 绘制可选玩法包开关卡片列表并记录 `Toggle` 语义提示。
    pub(super) fn draw_pack_cards(
        &self,
        out: &mut DrawList,
        body: Rect,
        card_r: Corners,
        create_idx: usize,
        hover: impl Fn(Rect) -> bool,
    ) {
        let tokens = out.look.tokens();
        if create_idx > 4 {
            out.styled_text(
                body.x,
                self.pack_button(0).y - 16.0,
                crate::i18n::tr("ui.title.packs_label"),
                FONT_CAPTION,
                FontStyle::Semibold,
                Some(body.w - 8.0),
                tokens.text_secondary,
                Align::Left,
            );
        }
        for (slot, index) in self.available.indices().enumerate() {
            let r = self.pack_button(slot);
            let on = self.packs.get(index);
            let focused = self.focus == Some(4 + slot);
            let hovered = hover(r);
            out.fill_rounded(
                r,
                card_r,
                if on {
                    tokens.surface_elevated
                } else {
                    tokens.surface_recessed.with_alpha(150)
                },
            );
            out.frame_rounded(
                r,
                card_r,
                if hovered || on {
                    tokens.accent_primary.border
                } else {
                    tokens.border_subtle
                },
                1.0,
            );
            let dot = Rect::new(r.x + 8.0, r.y + (r.h - 7.0) * 0.5, 7.0, 7.0);
            out.fill_rounded(
                dot,
                Radius::R4.corners(),
                if on {
                    tokens.func_logistics.fg
                } else {
                    tokens.text_disabled
                },
            );
            let name = crate::i18n::tr(PackSelection::label_key(index));
            let mark = crate::i18n::tr(if on {
                "ui.title.pack_on"
            } else {
                "ui.title.pack_off"
            });
            out.styled_text(
                r.x + 20.0,
                r.y + (r.h - FONT_BODY) * 0.5,
                format!("{name}: {mark}"),
                FONT_BODY,
                if on {
                    FontStyle::Semibold
                } else {
                    FontStyle::Regular
                },
                Some((r.w - 26.0).max(20.0)),
                if on {
                    tokens.text_primary
                } else {
                    tokens.text_secondary
                },
                Align::Left,
            );
            if focused {
                draw_focus_ring(out, r);
            }
            if body.intersect(r).is_some() {
                crate::draw::hint_toggle_labeled(
                    out,
                    r,
                    &name,
                    Some(&mark),
                    on,
                    true,
                    hovered,
                    focused,
                );
            }
        }
    }

    /// 绘制建档页底栏的「游戏规则…」与「世界选项…」两个子面板入口按钮。
    pub(super) fn draw_footer_extras(
        &self,
        out: &mut DrawList,
        bp: crate::tokens::Breakpoint,
        reduced: bool,
    ) {
        use crate::widgets::{draw_button, ButtonOptions, ButtonState, ButtonVariant};
        for (rect, key) in [
            (self.rules_button(), "ui.title.gamerules.button"),
            (self.options_button(), "ui.title.options.button"),
        ] {
            if rect.w >= 48.0 {
                let opts = ButtonOptions {
                    variant: ButtonVariant::Secondary,
                    state: ButtonState {
                        hover: rect.contains(self.pointer.0, self.pointer.1),
                        ..ButtonState::default()
                    },
                    reduced_motion: reduced,
                    breakpoint: bp,
                    ..ButtonOptions::default()
                };
                draw_button(out, rect, &crate::i18n::tr(key), &opts);
            }
        }
    }
}
