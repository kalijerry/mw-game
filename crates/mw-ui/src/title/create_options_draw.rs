//! 新建世界页的世界选项配置弹窗绘制。

use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::theme::PAD;
use crate::title::create_options::OptionsModal;
use crate::title::world_options::{
    CreateModeChoice, DifficultyChoice, WorldOptionsSelection, WorldPresetChoice,
};
use crate::tokens::{Breakpoint, Radius, FONT_CAPTION, FONT_H2};
use crate::widgets::{
    draw_button, draw_segmented, segment_rects, ButtonOptions, ButtonState, ButtonVariant,
    SegmentedState,
};

impl OptionsModal {
    pub(super) fn draw(
        &self,
        size: (f32, f32),
        pointer: (f32, f32),
        opts: &WorldOptionsSelection,
        out: &mut DrawList,
        reduced: bool,
    ) {
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let bp = Breakpoint::from_size(size.0, size.1);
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
        out.fill(Rect::new(0.0, 0.0, size.0, size.1), tokens.bg_scrim);
        let p = self.panel_rect(size);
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
            crate::i18n::tr("ui.title.options.title"),
            FONT_H2,
            FontStyle::Semibold,
            Some((p.w - 2.0 * PAD).max(60.0)),
            tokens.text_primary,
            Align::Left,
        );
        let mode_labels: Vec<String> = CreateModeChoice::ALL
            .iter()
            .map(|m| crate::i18n::tr(m.label_key()))
            .collect();
        let active_mode = if opts.hardcore {
            CreateModeChoice::Survival
        } else {
            opts.mode
        };
        let mode_idx = CreateModeChoice::ALL
            .iter()
            .position(|&m| m == active_mode)
            .unwrap_or(0);
        Self::draw_seg(
            out,
            self.mode_rect(size),
            pointer,
            "ui.title.mode_label",
            &mode_labels,
            mode_idx,
            !opts.hardcore,
            reduced,
        );

        let diff_labels: Vec<String> = DifficultyChoice::ALL
            .iter()
            .map(|d| crate::i18n::tr(d.label_key()))
            .collect();
        let active_diff = if opts.hardcore {
            DifficultyChoice::Hard
        } else {
            opts.difficulty
        };
        let diff_idx = DifficultyChoice::ALL
            .iter()
            .position(|&d| d == active_diff)
            .unwrap_or(2);
        Self::draw_seg(
            out,
            self.diff_rect(size),
            pointer,
            "ui.title.difficulty_label",
            &diff_labels,
            diff_idx,
            !opts.hardcore,
            reduced,
        );

        self.draw_toggle_row(
            out,
            self.hardcore_row(size),
            pointer,
            card_r,
            "ui.title.hardcore_label",
            opts.hardcore,
            reduced,
        );
        self.draw_toggle_row(
            out,
            self.bonus_row(size),
            pointer,
            card_r,
            "ui.title.bonus_chest_label",
            opts.bonus_chest,
            reduced,
        );

        let mut preset_labels: Vec<String> = WorldPresetChoice::ALL
            .iter()
            .map(|w| crate::i18n::tr(w.label_key()))
            .collect();
        if self.has_landscapes(opts) {
            preset_labels.push(crate::i18n::tr("ui.title.landscapes"));
        }
        let preset_idx = if opts.landscape.is_some() {
            WorldPresetChoice::ALL.len()
        } else {
            WorldPresetChoice::ALL
                .iter()
                .position(|&w| w == opts.preset)
                .unwrap_or(0)
        };
        let preset_r = self.preset_rect(size);
        Self::draw_seg(
            out,
            preset_r,
            pointer,
            "ui.title.preset_label",
            &preset_labels,
            preset_idx,
            true,
            reduced,
        );

        let btn = ButtonOptions {
            variant: ButtonVariant::Secondary,
            reduced_motion: reduced,
            breakpoint: bp,
            ..ButtonOptions::default()
        };
        self.draw_landscapes(out, size, pointer, opts, btn);
        self.draw_preset_detail(out, size, (p, preset_r.w, card_r), opts, &btn);

        let (reset, done) = self.footer_btns(size);
        let reset_opts = ButtonOptions {
            variant: ButtonVariant::Secondary,
            state: ButtonState {
                hover: reset.contains(pointer.0, pointer.1),
                ..ButtonState::default()
            },
            reduced_motion: reduced,
            breakpoint: bp,
            ..ButtonOptions::default()
        };
        let done_opts = ButtonOptions {
            variant: ButtonVariant::Primary,
            state: ButtonState {
                hover: done.contains(pointer.0, pointer.1),
                ..ButtonState::default()
            },
            reduced_motion: reduced,
            breakpoint: bp,
            ..ButtonOptions::default()
        };
        draw_button(
            out,
            reset,
            &crate::i18n::tr("ui.title.gamerules.reset"),
            &reset_opts,
        );
        if let Some(rect) = self.reload_button(size) {
            let mut reload = reset_opts;
            reload.state.hover = rect.contains(pointer.0, pointer.1);
            draw_button(
                out,
                rect,
                &crate::i18n::tr("ui.title.landscape_reload"),
                &reload,
            );
        }
        draw_button(out, done, &crate::i18n::tr("ui.manage.back"), &done_opts);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_seg(
        out: &mut DrawList,
        rect: Rect,
        pointer: (f32, f32),
        label_key: &str,
        labels: &[String],
        sel: usize,
        enabled: bool,
        reduced: bool,
    ) {
        out.styled_text(
            rect.x,
            rect.y - 16.0,
            crate::i18n::tr(label_key),
            FONT_CAPTION,
            FontStyle::Semibold,
            Some(rect.w),
            out.look.tokens().text_secondary,
            Align::Left,
        );
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let mut st = SegmentedState::new(sel);
        if enabled && rect.contains(pointer.0, pointer.1) {
            st.hover = segment_rects(rect, labels.len())
                .iter()
                .position(|r| pointer.0 >= r.x && pointer.0 < r.right());
        }
        draw_segmented(out, rect, &refs, &st, reduced);
    }
}
