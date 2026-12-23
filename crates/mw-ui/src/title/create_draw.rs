//! 新建世界页的「暮锻曜仪」绘制：分段表单、预设分段器、地形 Toggle、玩法包卡片与裁切滚动。

use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::skin::Look;
use crate::theme::PAD;
use crate::title::create::CreatePage;
use crate::title::{PackSelection, WorldProfileKind};
use crate::tokens::{Breakpoint, Radius, FONT_BODY, FONT_CAPTION, FONT_H2};
use crate::widgets::{
    draw_button, draw_focus_ring, draw_segmented, draw_toggle, scrollbar, text_field,
    ButtonOptions, ButtonState, ButtonVariant, SegmentedState, ToggleState, TOGGLE_HEIGHT,
    TOGGLE_WIDTH,
};

impl CreatePage {
    pub(super) fn draw(&self, out: &mut DrawList, reduced: bool) {
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let bp = Breakpoint::from_size(self.size.0, self.size.1);
        let panel_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R3.corners()
        };
        let card_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };

        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim,
        );
        let p = self.panel_rect();
        out.skin("panel_menu", p, |out| {
            out.fill_rounded(p, panel_r, tokens.surface_base);
            if !classic {
                out.highlight_edge(p, panel_r, tokens.border_highlight);
            }
            out.frame_rounded(p, panel_r, tokens.border_default, 1.5);
        });
        out.styled_text(
            p.x + PAD,
            p.y + 10.0,
            crate::i18n::tr("ui.title.create_title"),
            FONT_H2,
            FontStyle::Semibold,
            Some((p.w - 2.0 * PAD).max(60.0)),
            tokens.text_primary,
            Align::Left,
        );

        let body = self.body_rect();
        let hover = |r: Rect| {
            body.contains(self.pointer.0, self.pointer.1)
                && r.contains(self.pointer.0, self.pointer.1)
        };
        let create_idx = 2 + self.available.indices().count();

        out.with_clip(body, |out| {
            // 基本设置：种子输入 + 预设模式分段器。
            let field = self.field();
            out.styled_text(
                body.x,
                field.y - 18.0,
                crate::i18n::tr("ui.title.seed_label"),
                FONT_CAPTION,
                FontStyle::Semibold,
                Some(body.w - 8.0),
                tokens.text_secondary,
                Align::Left,
            );
            text_field(
                out,
                field,
                &self.buf,
                &crate::i18n::tr("ui.title.seed_hint"),
                true,
                hover(field),
            );

            let seg = self.profile_segmented();
            out.styled_text(
                body.x,
                seg.y - 18.0,
                crate::i18n::tr("ui.title.profile_label"),
                FONT_CAPTION,
                FontStyle::Semibold,
                Some(body.w - 8.0),
                tokens.text_secondary,
                Align::Left,
            );
            let prof_labels = [
                crate::i18n::tr(WorldProfileKind::Stable.label_key()),
                crate::i18n::tr(WorldProfileKind::Test.label_key()),
                crate::i18n::tr(WorldProfileKind::Expedition.label_key()),
            ];
            let prof_refs: Vec<&str> = prof_labels.iter().map(String::as_str).collect();
            let sel = match self.profile {
                WorldProfileKind::Stable => 0,
                WorldProfileKind::Test => 1,
                WorldProfileKind::Expedition => 2,
            };
            let mut seg_st = SegmentedState::new(sel);
            seg_st.focused = self.focus == Some(0);
            draw_segmented(out, seg, &prof_refs, &seg_st, reduced);

            // 地形选项行：Toggle 开关 + 语义说明徽标。
            let terrain_r = self.terrain_row();
            let can_pick = self.can_pick_terrain();
            out.fill_rounded(
                terrain_r,
                card_r,
                if hover(terrain_r) && can_pick {
                    tokens.surface_elevated
                } else {
                    tokens.surface_recessed.with_alpha(150)
                },
            );
            out.frame_rounded(terrain_r, card_r, tokens.border_subtle, 1.0);
            let terrain_key = if self.flat && can_pick {
                "ui.title.terrain_flat"
            } else {
                "ui.title.terrain_normal"
            };
            out.styled_text(
                terrain_r.x + 10.0,
                terrain_r.y + (terrain_r.h - FONT_BODY) * 0.5,
                crate::i18n::tr(terrain_key),
                FONT_BODY,
                FontStyle::Regular,
                Some((terrain_r.w - 64.0).max(40.0)),
                if can_pick {
                    tokens.text_primary
                } else {
                    tokens.text_disabled
                },
                Align::Left,
            );
            let tog_r = Rect::new(
                terrain_r.right() - TOGGLE_WIDTH - 10.0,
                terrain_r.y + (terrain_r.h - TOGGLE_HEIGHT) * 0.5,
                TOGGLE_WIDTH,
                TOGGLE_HEIGHT,
            );
            let mut tog_st = ToggleState::new(self.flat && can_pick);
            tog_st.enabled = can_pick;
            tog_st.focused = self.focus == Some(1);
            tog_st.hover = hover(terrain_r);
            draw_toggle(out, tog_r, &tog_st, reduced);

            let note = match self.profile {
                WorldProfileKind::Stable => self.flat.then_some("ui.title.terrain_flat_note"),
                WorldProfileKind::Test => Some("ui.title.profile_test_warn"),
                WorldProfileKind::Expedition => Some("ui.title.profile_expedition_note"),
            };
            if let Some(key) = note {
                let chip = Rect::new(body.x, terrain_r.bottom() + 6.0, body.w - 8.0, 22.0);
                out.fill_rounded(chip, card_r, tokens.func_power.bg);
                out.frame_rounded(chip, card_r, tokens.func_power.border, 1.0);
                out.icon(
                    Rect::new(chip.x + 6.0, chip.y + 4.0, 14.0, 14.0),
                    IconKind::Warn,
                    tokens.func_power.fg,
                );
                out.styled_text(
                    chip.x + 24.0,
                    chip.y + (chip.h - FONT_CAPTION) * 0.5,
                    crate::i18n::tr(key),
                    FONT_CAPTION,
                    FontStyle::Regular,
                    Some((chip.w - 30.0).max(40.0)),
                    tokens.text_primary,
                    Align::Left,
                );
            }

            // 玩法包卡片列表。
            if create_idx > 2 {
                out.styled_text(
                    body.x,
                    self.pack_button(0).y - 18.0,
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
                let focused = self.focus == Some(2 + slot);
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
                    if hover(r) || on {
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
            }
        });

        if self.max_scroll() > 0.5 {
            let track = Rect::new(body.right() - 6.0, body.y, 6.0, body.h);
            scrollbar(
                out,
                track,
                self.scroll_px.round() as usize,
                self.content_height().ceil().max(1.0) as usize,
                body.h.floor().max(1.0) as usize,
                false,
            );
        }

        let (create, back) = self.buttons();
        let create_opts = ButtonOptions {
            variant: ButtonVariant::Primary,
            state: ButtonState {
                hover: create.contains(self.pointer.0, self.pointer.1),
                focused: self.focus == Some(create_idx),
                ..ButtonState::default()
            },
            reduced_motion: reduced,
            breakpoint: bp,
            ..ButtonOptions::default()
        };
        draw_button(
            out,
            create,
            &crate::i18n::tr("ui.title.create"),
            &create_opts,
        );
        let back_opts = ButtonOptions {
            variant: ButtonVariant::Secondary,
            state: ButtonState {
                hover: back.contains(self.pointer.0, self.pointer.1),
                focused: self.focus == Some(create_idx + 1),
                ..ButtonState::default()
            },
            reduced_motion: reduced,
            breakpoint: bp,
            ..ButtonOptions::default()
        };
        draw_button(out, back, &crate::i18n::tr("ui.manage.back"), &back_opts);
    }
}
