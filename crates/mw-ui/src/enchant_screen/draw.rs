//! 铭刻附魔界面的外框、页签栏、历练读数、背包区与悬停提示绘制（零发声）。

use mw_items::{ItemRegistry, PlayerInv};

use super::{EnchantScreen, EnchantTab};
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::pixel::{raised, RAISED};
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Elevation, Radius, FONT_CAPTION, FONT_MICRO};
use crate::widgets::{draw_focus_ring, slot, tab_styled, tooltip_lines, TabLayout};

impl EnchantScreen {
    /// 绘制整页铭刻附魔界面（零发声）。
    pub fn draw(&self, reg: &ItemRegistry, player: &PlayerInv, out: &mut DrawList) {
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let l = self.layout();
        let (px, py) = self.pointer;

        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim,
        );
        let rad = if classic {
            Radius::R0.corners()
        } else {
            Radius::R3.corners()
        };
        if !classic {
            if let Some(sh) = Elevation::E3.shadow(rad) {
                out.shadow(l.panel, sh);
            }
        }
        out.skin("panel_enchant", l.panel, |out| {
            if classic {
                raised(out, l.panel, RAISED);
            } else {
                out.fill_rounded(l.panel, rad, tokens.surface_base.with_alpha(244));
                out.highlight_edge(l.panel, rad, tokens.border_highlight);
                out.frame_rounded(l.panel, rad, tokens.border_default, 1.5);
            }
        });

        // 顶部三页签。
        for (i, tab) in EnchantTab::ALL.iter().enumerate() {
            let r = l.tabs[i];
            tab_styled(
                out,
                r,
                &crate::i18n::tr(tab.label_key()),
                TabLayout::Horizontal,
                *tab == self.view.tab,
                r.contains(px, py),
                false,
            );
        }

        // 右上角历练余额与成长等级胶囊。
        let xp_pill = Rect::new(l.panel.right() - PAD - 134.0, l.panel.y + 7.0, 134.0, 22.0);
        let pill_rad = if classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };
        out.skin("panel_inset", xp_pill, |out| {
            out.fill_rounded(xp_pill, pill_rad, tokens.func_vault.bg);
            out.frame_rounded(xp_pill, pill_rad, tokens.func_vault.fg.with_alpha(150), 1.0);
        });
        out.icon(
            Rect::new(xp_pill.x + 5.0, xp_pill.y + 5.0, 12.0, 12.0),
            IconKind::Star,
            tokens.func_vault.fg,
        );
        let xp_text = crate::i18n::tr_args(
            "ui.enchant.xp_badge",
            &[
                ("xp", &self.view.player_xp.to_string()),
                ("lv", &self.view.display_level.to_string()),
            ],
        );
        out.styled_text(
            xp_pill.right() - 6.0,
            xp_pill.y + 4.5,
            xp_text,
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some(xp_pill.w - 24.0),
            tokens.text_primary,
            Align::Right,
        );

        // 顶部下方发丝分隔线。
        out.fill(
            Rect::new(
                l.panel.x + PAD,
                l.panel.y + 32.0,
                l.panel.w - 2.0 * PAD,
                1.0,
            ),
            tokens.border_subtle,
        );

        // 页签主体工作区。
        let resonance_tip_area = match self.view.tab {
            EnchantTab::Inscribe => self.draw_inscribe_tab(reg, player, l.work, l.compact, out),
            EnchantTab::Reforge => {
                self.draw_reforge_tab(reg, player, l.work, l.compact, out);
                None
            }
            EnchantTab::Cleanse => {
                self.draw_cleanse_tab(reg, player, l.work, l.compact, out);
                None
            }
        };

        // 反馈条（紧贴工作区底部上方，非阻塞显示成功或拒绝原因）。
        if let Some((ok, msg)) = &self.view.feedback {
            let sem = if *ok {
                tokens.func_logistics
            } else {
                tokens.func_danger
            };
            let fb = Rect::new(l.work.x, l.work.bottom() - 18.0, l.work.w, 17.0);
            out.fill_rounded(fb, pill_rad, sem.bg.with_alpha(220));
            out.frame_rounded(fb, pill_rad, sem.fg.with_alpha(180), 1.0);
            out.icon(
                Rect::new(fb.x + 5.0, fb.y + 3.0, 11.0, 11.0),
                if *ok {
                    IconKind::Success
                } else {
                    IconKind::Warn
                },
                sem.fg,
            );
            out.styled_text(
                fb.x + 20.0,
                fb.y + 2.5,
                msg,
                FONT_MICRO,
                FontStyle::Regular,
                Some((fb.w - 26.0).max(40.0)),
                tokens.text_primary,
                Align::Left,
            );
        }

        // 下半区玩家背包分隔线与格子。
        out.fill(
            Rect::new(l.inv_area.x, l.inv_area.y - 4.0, l.inv_area.w, 1.0),
            tokens.border_subtle,
        );
        let mut hovered_stack = None;
        for (idx, &(r, slot_idx)) in l.inv_slots.iter().enumerate() {
            let stack = player.inv.get(slot_idx);
            let hover = r.contains(px, py);
            let is_primary = self.view.target_slot == Some(slot_idx);
            let is_secondary = self.view.secondary_slot == Some(slot_idx);
            slot(out, reg, r, stack, hover, is_primary);
            if is_secondary {
                out.frame(r, tokens.func_vault.fg, 2.0);
            }
            if self.focus == Some(idx) {
                draw_focus_ring(out, r);
            }
            if hover {
                hovered_stack = stack;
            }
        }

        // 悬停提示（背包物品富文本提示卡，或共鸣阵触媒统计与上限提示）。
        if let Some(s) = hovered_stack {
            crate::tips::draw_item_tooltip(out, reg, s, px, py, self.size);
        } else if let Some(res_r) = resonance_tip_area.filter(|r| r.contains(px, py)) {
            let _ = res_r;
            let mut lines = vec![crate::i18n::tr_args(
                "ui.enchant.res_tip_head",
                &[
                    ("power", &self.view.resonance.total_power.to_string()),
                    ("tier", &self.view.resonance.tier.to_string()),
                ],
            )];
            if self.view.resonance.catalysts.is_empty() {
                lines.push(crate::i18n::tr("ui.enchant.res_tip_empty"));
            } else {
                for c in self.view.resonance.catalysts.iter().take(8) {
                    lines.push(format!(
                        "{} [{}] {}/{} (cap {}) +{}",
                        c.name, c.lineage_label, c.counted, c.raw_count, c.cap, c.power
                    ));
                }
            }
            let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
            tooltip_lines(out, &refs, px, py, self.size);
        }
    }

    /// 绘制标签标题小字。
    pub(super) fn section_title(out: &mut DrawList, x: f32, y: f32, w: f32, key: &str) {
        let tokens = out.look.tokens();
        out.styled_text(
            x,
            y,
            crate::i18n::tr(key),
            FONT_CAPTION,
            FontStyle::Semibold,
            Some(w),
            tokens.text_secondary,
            Align::Left,
        );
    }
}
