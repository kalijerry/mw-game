//! 新建页地形入口与世界选项内的地形包分页。

use super::{CreatePage, LandscapeChoice, OptionsModal, WorldOptionsSelection};
use crate::draw::{Align, DrawList, FontStyle};
use crate::i18n::{tr, tr_args};
use crate::measure::FallbackMeasure;
use crate::title::text::wrap_measured;
use crate::tokens::{Breakpoint, FONT_BODY, FONT_CAPTION};
use crate::widgets::{draw_button, ButtonOptions, ButtonState, ButtonVariant};

impl LandscapeChoice {
    fn text(&self, field: &str, fallback: &str) -> String {
        let key = format!(
            "landscape.{}.{}",
            self.selection.id.replace('/', ":"),
            field
        );
        let value = tr(&key);
        if value == key {
            fallback.to_owned()
        } else {
            value
        }
    }

    fn display_name(&self) -> String {
        self.text("name", &self.name)
    }
}

impl CreatePage {
    pub(in crate::title) fn draw_terrain_button(
        &self,
        out: &mut DrawList,
        breakpoint: Breakpoint,
        reduced_motion: bool,
        hover: bool,
    ) {
        let opts = &self.world_options;
        let modal = &self.options_modal;
        let name = if let Some(i) = modal.selected_index(opts) {
            modal.landscapes[i].display_name()
        } else if let Some(selected) = &opts.landscape {
            selected.id.clone()
        } else {
            tr(opts.preset.label_key())
        };
        let label = tr_args("ui.title.terrain_choose", &[("name", &name)]);
        draw_button(
            out,
            self.terrain_row(),
            &label,
            &ButtonOptions {
                state: ButtonState {
                    hover,
                    focused: self.focus == Some(3),
                    ..ButtonState::default()
                },
                breakpoint,
                reduced_motion,
                ..ButtonOptions::default()
            },
        );
    }
}

impl OptionsModal {
    pub(in crate::title) fn draw_landscapes(
        &self,
        out: &mut DrawList,
        size: (f32, f32),
        (x, y): (f32, f32),
        opts: &WorldOptionsSelection,
        mut btn: ButtonOptions,
    ) {
        if !self.landscape_row(opts) {
            return;
        }
        if let Some((prev, next)) = self.page_buttons(size) {
            draw_button(out, prev, "<", &btn);
            draw_button(out, next, ">", &btn);
        }
        let selected = self.selected_index(opts);
        let mut hovered = None;
        for (i, rect) in self.choice_rects(size) {
            let entry = &self.landscapes[i];
            btn.state.hover = rect.contains(x, y);
            btn.state.enabled = entry.available;
            btn.variant = if selected == Some(i) {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            };
            if btn.state.hover {
                hovered = Some(i);
            }
            draw_button(out, rect, &entry.display_name(), &btn);
        }
        let row = self.preset_rect(size);
        let tokens = out.look.tokens();
        let y = row.bottom() + 42.0;
        let mut bottom = self.footer_btns(size).0.y;
        if self.show_hardcore_note(opts, self.panel_rect(size)) {
            bottom -= 30.0;
        }
        if y + FONT_BODY > bottom {
            return;
        }
        if let Some(key) = self.selection_problem(opts) {
            out.styled_text(
                row.x,
                y,
                tr(key),
                FONT_BODY,
                FontStyle::Semibold,
                Some(row.w),
                tokens.func_power.fg,
                Align::Left,
            );
            if let Some(chosen) = opts
                .landscape
                .as_ref()
                .filter(|_| y + 22.0 + FONT_CAPTION <= bottom)
            {
                out.styled_text(
                    row.x,
                    y + 22.0,
                    &chosen.id,
                    FONT_CAPTION,
                    FontStyle::Regular,
                    Some(row.w),
                    tokens.text_secondary,
                    Align::Left,
                );
            }
            return;
        }
        if let Some(i) = hovered.or(selected) {
            let entry = &self.landscapes[i];
            let source = tr_args("ui.title.landscape_source", &[("source", &entry.source)]);
            let info = format!("{}  ·  {source}", entry.display_name());
            out.styled_text(
                row.x,
                y,
                info,
                FONT_CAPTION,
                FontStyle::Semibold,
                Some(row.w),
                tokens.text_secondary,
                Align::Left,
            );
            let description = if entry.available {
                entry.text("description", &entry.description)
            } else {
                tr("ui.title.landscape_missing")
            };
            let mut top = y + 20.0;
            for line in wrap_measured(&description, row.w, &FallbackMeasure) {
                if top + FONT_BODY > bottom {
                    break;
                }
                out.styled_text(
                    row.x,
                    top,
                    line,
                    FONT_BODY,
                    FontStyle::Regular,
                    Some(row.w),
                    tokens.text_primary,
                    Align::Left,
                );
                top += FONT_BODY + 4.0;
            }
        }
    }
}
