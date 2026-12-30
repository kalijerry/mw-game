//! 背包界面的绘制：主窗、整合装备侧翼、动态人物框与饮食营养平衡面板。

use mw_items::ItemStack;

use super::figure;
use super::*;
use crate::diet_panel::{draw_diet_panel, DietView};
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::skin::Look;
use crate::slot_view::{draw_locks, draw_pointer, draw_slots};
use crate::slots::{Region, Target};
use crate::theme::*;
use crate::tokens::{Breakpoint, Elevation, Radius, FONT_MICRO};
use crate::widgets::{draw_button, panel_with_skin, ButtonOptions, ButtonState, ButtonVariant};

fn draw_wing_surface(out: &mut DrawList, r: Rect, title: &str) {
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    if classic {
        panel_with_skin(out, r, title, "panel_workbench");
        return;
    }
    let rad = Radius::R3.corners();
    if let Some(sh) = Elevation::E2.shadow(rad) {
        out.shadow(r, sh);
    }
    out.skin("panel_workbench", r, |out| {
        out.fill_rounded(r, rad, tokens.surface_base);
        out.highlight_edge(r, rad, tokens.border_highlight);
        out.frame_rounded(r, rad, tokens.border_default, 1.0);
    });
    if !title.is_empty() {
        out.styled_text(
            r.x + PAD,
            r.y + 6.0,
            title,
            TITLE_SIZE - 1.0,
            FontStyle::Semibold,
            Some((r.w - 2.0 * PAD).max(20.0)),
            tokens.accent_primary.fg,
            Align::Left,
        );
    }
}

impl InventoryScreen {
    /// 绘制背包界面（零发声）。
    pub fn draw(&self, data: &Data, player: &PlayerInv, out: &mut DrawList) {
        let _ = self.draw_with_item_tip(data, player, out, false);
    }

    /// 工作台叠画侧栏时，可把当前格子的物品提示留给外层绘制。
    pub(crate) fn draw_with_item_tip(
        &self,
        data: &Data,
        player: &PlayerInv,
        out: &mut DrawList,
        defer_item_tip: bool,
    ) -> Option<ItemStack> {
        let reg = data.items;
        let l = self.current_layout(reg, player);
        self.rect.set(l.rect);
        let mut view = self.panel.clone();
        view.slots = l.slots.clone();
        let tokens = out.look.tokens();
        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim,
        );
        panel_with_skin(
            out,
            l.window,
            &crate::i18n::tr(self.title),
            "panel_workbench",
        );
        if let Some(r) = l.up_box.filter(|_| !l.compact_diet) {
            draw_wing_surface(out, r, &crate::i18n::tr("ui.inv.pack_upgrades"));
        }
        if let Some(r) = l.pack_box {
            if !l.compact_diet {
                draw_wing_surface(out, r, &crate::i18n::tr("ui.inv.back"));
            }
        }
        if let Some(r) = l.equip_box {
            if !l.compact_diet {
                draw_wing_surface(out, r, &crate::i18n::tr("ui.inv.wing.equip"));
                if let Some(sum) = l.equip_summary {
                    let stats = player.armor_stats(reg);
                    let kb_pct = stats.knockback_resistance_permille / 10;
                    let text = if kb_pct > 0 {
                        format!("D{} T{} K{kb_pct}%", stats.defense, stats.toughness)
                    } else if stats.toughness > 0 {
                        format!("D{} T{}", stats.defense, stats.toughness)
                    } else {
                        format!("DEF {}", stats.defense)
                    };
                    out.skin("panel_inset", sum, |out| {
                        out.fill(sum, tokens.surface_recessed);
                    });
                    out.styled_text(
                        sum.x + sum.w * 0.5,
                        sum.y + 2.5,
                        text,
                        FONT_MICRO,
                        FontStyle::MonoNumeric,
                        Some((sum.w - 4.0).max(20.0)),
                        if stats.defense > 0 {
                            tokens.accent_primary.fg
                        } else {
                            tokens.text_secondary
                        },
                        Align::Center,
                    );
                }
                if let Some(dx) = l.equip_divider_x {
                    let y0 = r.y + 48.0;
                    let h = 4.0 * SLOT_SIZE;
                    out.fill(Rect::new(dx, y0, 1.0, h), tokens.border_subtle);
                }
            }
        }
        if let Some(r) = l.figure {
            figure::draw(out, r, reg, player);
        }
        if out.look == Look::Glass {
            let r = Rect::new(l.arrow.0 - 9.0, l.arrow.1 - 2.0, 18.0, 18.0);
            out.icon(r, IconKind::ArrowRight, tokens.accent_primary.fg);
        } else {
            out.text(
                l.arrow.0,
                l.arrow.1,
                "→",
                TITLE_SIZE,
                TEXT_DIM,
                Align::Center,
            );
        }
        for (x, y, key) in &l.labels {
            out.text(
                *x,
                *y,
                crate::i18n::tr(key),
                TITLE_SIZE - 2.0,
                TEXT_DIM,
                Align::Left,
            );
        }
        let preview = player.grid_view(self.dim).preview_with(reg, data.recipes);
        let stack_at = |t: Target| match t.region {
            Region::Player => player.inv.get(t.index),
            Region::Grid => player.grid.get(t.index),
            Region::Result => preview,
            Region::Upgrade => player.upgrades.get(t.index),
            Region::Back => player.back.get(t.index),
            Region::Off => player.off.get(t.index),
            Region::Pack => player.pack.get(t.index),
            Region::Trinket => player.trinkets.get(t.index),
            Region::Armor => player.armor.get(t.index),
            Region::PackUpgrade | Region::PackFilter => super::bag::stack(reg, player, t),
            Region::Machine => None,
        };
        draw_slots(out, reg, &view, &stack_at, &|t| {
            t.region == Region::Player && t.index == player.selected
        });
        self.draw_ghost(reg, &view, &player.grid, out);
        self.draw_settings(reg, player, &view, &l, out);
        draw_locks(out, &view, &player.locked);
        figure::draw_marks(out, &view, &stack_at);
        if let Some((rect, _)) = self.focus.and_then(|i| view.slots.get(i)) {
            crate::widgets::draw_focus_ring(out, *rect);
        }
        if let Some(diet_r) = l.diet_box {
            let snapshot = self.diet.unwrap_or(DietView {
                enabled: true,
                ..DietView::default()
            });
            draw_diet_panel(out, diet_r, &snapshot);
        }
        if let Some(btn) = l.diet_toggle {
            let hover = btn.contains(self.panel.pointer.0, self.panel.pointer.1);
            let label = crate::i18n::tr(if self.diet_open {
                "ui.inv.wing.diet_close"
            } else {
                "ui.inv.wing.diet"
            });
            let opts = ButtonOptions {
                variant: if self.diet_open {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                state: ButtonState {
                    hover,
                    active: self.diet_open,
                    ..ButtonState::default()
                },
                breakpoint: Breakpoint::from_size(self.size.0, self.size.1),
                ..ButtonOptions::default()
            };
            draw_button(out, btn, &label, &opts);
        }
        if defer_item_tip && player.cursor.0.is_none() {
            return view.hit().and_then(stack_at);
        }
        draw_pointer(out, reg, &view, player.cursor, &stack_at, self.size);
        if player.cursor.0.is_none() {
            figure::draw_hint(out, &view, &stack_at, self.size);
        }
        None
    }
}
