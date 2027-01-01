//! 新建世界页「世界选项…」弹窗的超平坦层厚与单一群系子区域绘制。

use crate::draw::{Align, Corners, DrawList, FontStyle, IconKind, Rect};
use crate::theme::PAD;
use crate::title::create_options::OptionsModal;
use crate::title::world_options::{WorldOptionsSelection, WorldPresetChoice};
use crate::tokens::{FONT_BODY, FONT_CAPTION};
use crate::widgets::{
    draw_button, draw_toggle, ButtonOptions, ToggleState, TOGGLE_HEIGHT, TOGGLE_WIDTH,
};

impl OptionsModal {
    pub(super) fn draw_preset_detail(
        &self,
        out: &mut DrawList,
        size: (f32, f32),
        (p, preset_w, card_r): (Rect, f32, Corners),
        opts: &WorldOptionsSelection,
        btn: &ButtonOptions,
    ) {
        let tokens = out.look.tokens();
        if opts.preset == WorldPresetChoice::Flat {
            let label = format!(
                "{} ({}/256)",
                crate::i18n::tr("ui.title.flat_layers_label"),
                opts.flat_layers.total()
            );
            out.styled_text(
                p.x + PAD,
                p.y + 226.0,
                label,
                FONT_CAPTION,
                FontStyle::Semibold,
                Some(preset_w),
                tokens.text_secondary,
                Align::Left,
            );
            let rows = [
                ("ui.title.flat_layer_bedrock", opts.flat_layers.bedrock),
                ("ui.title.flat_layer_stone", opts.flat_layers.stone),
                ("ui.title.flat_layer_dirt", opts.flat_layers.dirt),
                ("ui.title.flat_layer_grass", opts.flat_layers.grass),
            ];
            for (idx, (key, val)) in rows.into_iter().enumerate() {
                let (rect, minus, plus) = self.flat_layer_btns(size, idx);
                out.fill_rounded(rect, card_r, tokens.surface_recessed.with_alpha(150));
                out.frame_rounded(rect, card_r, tokens.border_subtle, 1.0);
                out.styled_text(
                    rect.x + 8.0,
                    rect.y + (rect.h - FONT_BODY) * 0.5,
                    crate::i18n::tr(key),
                    FONT_BODY,
                    FontStyle::Regular,
                    Some(80.0),
                    tokens.text_primary,
                    Align::Left,
                );
                draw_button(out, minus, "-", btn);
                out.styled_text(
                    minus.right(),
                    rect.y + (rect.h - FONT_BODY) * 0.5,
                    val.to_string(),
                    FONT_BODY,
                    FontStyle::Semibold,
                    Some((plus.x - minus.right()).max(18.0)),
                    tokens.text_primary,
                    Align::Center,
                );
                draw_button(out, plus, "+", btn);
            }
        } else if opts.preset == WorldPresetChoice::SingleBiome {
            out.styled_text(
                p.x + PAD,
                p.y + 226.0,
                crate::i18n::tr("ui.title.single_biome_label"),
                FONT_CAPTION,
                FontStyle::Semibold,
                Some(preset_w),
                tokens.text_secondary,
                Align::Left,
            );
            let (rect, prev, next) = self.biome_btns(size);
            out.fill_rounded(rect, card_r, tokens.surface_recessed.with_alpha(150));
            out.frame_rounded(rect, card_r, tokens.border_subtle, 1.0);
            let key = format!("ui.title.biome.{}", opts.biome_slug());
            out.styled_text(
                rect.x + 10.0,
                rect.y + (rect.h - FONT_BODY) * 0.5,
                crate::i18n::tr(&key),
                FONT_BODY,
                FontStyle::Semibold,
                Some((prev.x - rect.x - 16.0).max(40.0)),
                tokens.text_primary,
                Align::Left,
            );
            draw_button(out, prev, "<", btn);
            draw_button(out, next, ">", btn);
        }

        if self.show_hardcore_note(opts, p) {
            let chip = Rect::new(
                p.x + PAD,
                p.bottom() - PAD - 60.0,
                (p.w - 2.0 * PAD).max(160.0),
                22.0,
            );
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
                crate::i18n::tr("ui.title.hardcore_note"),
                FONT_CAPTION,
                FontStyle::Regular,
                Some((chip.w - 30.0).max(40.0)),
                tokens.text_primary,
                Align::Left,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_toggle_row(
        &self,
        out: &mut DrawList,
        rect: Rect,
        pointer: (f32, f32),
        card_r: Corners,
        label_key: &str,
        on: bool,
        reduced: bool,
    ) {
        let tokens = out.look.tokens();
        let hover = rect.contains(pointer.0, pointer.1);
        out.fill_rounded(
            rect,
            card_r,
            if hover {
                tokens.surface_elevated
            } else {
                tokens.surface_recessed.with_alpha(150)
            },
        );
        out.frame_rounded(rect, card_r, tokens.border_subtle, 1.0);
        out.styled_text(
            rect.x + 8.0,
            rect.y + (rect.h - FONT_BODY) * 0.5,
            crate::i18n::tr(label_key),
            FONT_BODY,
            FontStyle::Regular,
            Some((rect.w - TOGGLE_WIDTH - 22.0).max(40.0)),
            tokens.text_primary,
            Align::Left,
        );
        let tog = Rect::new(
            rect.right() - TOGGLE_WIDTH - 8.0,
            rect.y + (rect.h - TOGGLE_HEIGHT) * 0.5,
            TOGGLE_WIDTH,
            TOGGLE_HEIGHT,
        );
        let mut st = ToggleState::new(on);
        st.hover = hover;
        draw_toggle(out, tog, &st, reduced);
    }
}
