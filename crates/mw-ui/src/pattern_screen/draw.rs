//! 工艺卡编码终端的绘制：统一工控令牌、物品/流体双模式选择器、额外输入/副产物栏与流体栏。

use mw_items::{ItemId, ItemRegistry};

use super::*;
use crate::draw::{Align, Color, DrawList, FontStyle, IconKind};
use crate::metal::{
    metal_badge, metal_button, metal_button_state, metal_button_variant, metal_panel, slot_radius,
    well,
};
use crate::recipe_card::draw_recipe_fluid_cell;
use crate::recipe_window::fluid_color;
use crate::tokens::FONT_MICRO;
use crate::widgets::{text_field, ButtonState, ButtonVariant};

pub(crate) fn icon(out: &mut DrawList, items: &ItemRegistry, r: Rect, item: u32) {
    if (item as usize) < items.len() {
        let id = ItemId(item);
        out.item(r.inset(4.0), id, Color::rgb(items.get(id).color));
    }
}

fn counted(out: &mut DrawList, items: &ItemRegistry, r: Rect, cell: PatternCell) {
    let Some((item, n)) = cell else { return };
    icon(out, items, r, item);
    if n > 1 {
        let tokens = out.look.tokens();
        let plate_r = Rect::new(r.x + 2.0, r.bottom() - 12.5, (r.w - 4.0).max(0.0), 10.5);
        out.fill(plate_r, tokens.surface_recessed.with_alpha(175));
        out.styled_text(
            r.right() - 2.5,
            r.bottom() - 12.0,
            n.to_string(),
            FONT_MICRO,
            FontStyle::MonoNumeric,
            None,
            tokens.text_primary,
            Align::Right,
        );
    }
}

fn strip_label(out: &mut DrawList, x: f32, y: f32, key: &str) {
    let tokens = out.look.tokens();
    out.styled_text(
        x,
        y + 12.0,
        crate::i18n::tr(key),
        FONT_MICRO,
        FontStyle::Semibold,
        Some(30.0),
        tokens.text_secondary,
        Align::Left,
    );
}

impl PatternScreen {
    pub fn draw(&self, items: &ItemRegistry, out: &mut DrawList) {
        let tokens = out.look.tokens();
        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim,
        );
        metal_panel(out, self.rect, &crate::i18n::tr("ui.pattern.title"));
        let (px, py) = self.pointer;
        let hover = |r: Rect| r.contains(px, py);
        let mode = self.mode_rect();
        let mode_key = if self.cells.processing {
            "ui.pattern.mode.process"
        } else {
            "ui.pattern.mode.craft"
        };
        metal_button_state(
            out,
            mode,
            &crate::i18n::tr(mode_key),
            ButtonState {
                hover: hover(mode),
                active: self.cells.processing,
                ..ButtonState::default()
            },
        );
        let pmode = self.picker_mode_rect();
        let pkey = if self.picker_fluid {
            "ui.pattern.pick.fluids"
        } else {
            "ui.pattern.pick.items"
        };
        metal_button_state(
            out,
            pmode,
            &crate::i18n::tr(pkey),
            ButtonState {
                hover: hover(pmode),
                active: self.picker_fluid,
                ..ButtonState::default()
            },
        );
        let sb = self.search_rect();
        let hint = crate::i18n::tr("ui.vault.search_hint");
        text_field(out, sb, &self.search, &hint, self.search_focused, hover(sb));
        for i in 0..COLS * PICK_ROWS {
            let r = self.pick_rect(i);
            well(out, r, hover(r));
            let idx = self.first * COLS + i;
            if self.picker_fluid {
                if let Some(key) = self.found_fluids.get(idx) {
                    draw_recipe_fluid_cell(out, r, fluid_color(key), 0, hover(r));
                }
            } else if let Some(id) = self.found.get(idx) {
                icon(out, items, r, id.0);
            }
        }
        for i in 0..9 {
            let r = self.input_rect(i);
            well(out, r, hover(r));
            counted(out, items, r, self.cells.inputs[i]);
        }
        let arrow = self.input_rect(5);
        out.icon(
            Rect::new(arrow.right() + 22.0, arrow.y + 10.0, 16.0, 16.0),
            IconKind::ArrowRight,
            tokens.text_secondary,
        );
        let ready = self.is_ready();
        if self.cells.processing {
            for i in 0..3 {
                let r = self.output_rect(i);
                well(out, r, hover(r));
                if i == 0 && ready {
                    out.frame_rounded(r, slot_radius(out.look), tokens.func_vault.fg, 1.5);
                }
                counted(out, items, r, self.cells.outputs[i]);
            }
            self.draw_strips(items, out, hover);
        } else {
            let r = self.output_rect(1);
            well(out, r, hover(r));
            if ready {
                out.frame_rounded(r, slot_radius(out.look), tokens.func_vault.fg, 1.5);
            }
            counted(out, items, r, self.status.result);
        }
        self.draw_footer(out, hover, ready);
        if let Some(g) = self.ghost {
            icon(out, items, Rect::new(px + 2.0, py + 2.0, 28.0, 28.0), g);
        } else if let Some(key) = &self.ghost_fluid {
            let r = Rect::new(px + 2.0, py + 2.0, 28.0, 28.0);
            draw_recipe_fluid_cell(out, r, fluid_color(key), 0, false);
        }
        self.draw_tip(items, out);
    }

    fn draw_strips(&self, items: &ItemRegistry, out: &mut DrawList, hover: impl Fn(Rect) -> bool) {
        let ey = self.extra_strip_y();
        strip_label(out, self.rect.x + PAD, ey, "ui.pattern.extra_in");
        for i in 0..EXTRA_IN_VIS {
            let r = self.extra_in_rect(i);
            well(out, r, hover(r));
            let cell = self
                .cells
                .extra_inputs
                .get(self.extra_in_offset + i)
                .copied();
            counted(out, items, r, cell);
        }
        strip_label(out, self.rect.x + PAD + 268.0, ey, "ui.pattern.extra_out");
        for i in 0..EXTRA_OUT_VIS {
            let r = self.extra_out_rect(i);
            well(out, r, hover(r));
            let cell = self
                .cells
                .extra_outputs
                .get(self.extra_out_offset + i)
                .copied();
            counted(out, items, r, cell);
        }
        let fy = self.fluid_strip_y();
        strip_label(out, self.rect.x + PAD, fy, "ui.pattern.fluid_in");
        for i in 0..FLUID_VIS {
            let r = self.fluid_in_rect(i);
            let h = hover(r);
            well(out, r, h);
            if let Some((key, ml)) = self.cells.fluid_inputs.get(self.fluid_in_offset + i) {
                draw_recipe_fluid_cell(out, r, fluid_color(key), u64::from(*ml), h);
            }
        }
        strip_label(out, self.rect.x + PAD + 218.0, fy, "ui.pattern.fluid_out");
        for i in 0..FLUID_VIS {
            let r = self.fluid_out_rect(i);
            let h = hover(r);
            well(out, r, h);
            if let Some((key, ml)) = self.cells.fluid_outputs.get(self.fluid_out_offset + i) {
                draw_recipe_fluid_cell(out, r, fluid_color(key), u64::from(*ml), h);
            }
        }
    }

    fn draw_footer(&self, out: &mut DrawList, hover: impl Fn(Rect) -> bool, ready: bool) {
        let tokens = out.look.tokens();
        let write = self.write_rect();
        metal_button_variant(
            out,
            write,
            &crate::i18n::tr("ui.pattern.write"),
            if ready {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            ButtonState {
                hover: hover(write),
                enabled: ready,
                ..ButtonState::default()
            },
        );
        let clear = self.clear_rect();
        metal_button(
            out,
            clear,
            &crate::i18n::tr("ui.pattern.clear"),
            hover(clear),
            true,
        );
        let blanks = crate::i18n::tr_args(
            "ui.pattern.blanks",
            &[("n", &self.status.blanks.to_string())],
        );
        let foot = self.rect.bottom() - PAD - 16.0;
        let b_sem = if self.status.blanks == 0 {
            tokens.func_danger
        } else {
            tokens.func_vault
        };
        metal_badge(
            out,
            Rect::new(self.rect.x + PAD, foot, 108.0, 16.0),
            &blanks,
            b_sem.fg,
            b_sem.bg,
            b_sem.border,
        );
        let (msg, m_fg) = if !self.status.message.is_empty() {
            (self.status.message.as_str(), tokens.text_primary)
        } else if ready && self.status.blanks > 0 {
            ("✓", tokens.func_logistics.fg)
        } else {
            ("", tokens.text_secondary)
        };
        if !msg.is_empty() {
            out.styled_text(
                self.rect.right() - PAD,
                foot + 2.0,
                msg,
                FONT_MICRO,
                FontStyle::Semibold,
                Some((self.rect.w - 134.0).max(40.0)),
                m_fg,
                Align::Right,
            );
        }
    }
}
