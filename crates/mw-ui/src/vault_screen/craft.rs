//! 合成终端的 3×3 合成区：中键从网络格选物品，左键放进合成格，右键清格，点成品制作。
//!
//! 合成区只记物品编号。界面不认识配方：摆放变了交出 [`UiAction::VaultPattern`]，外壳算好
//! 成品预览后用 [`VaultScreen::set_preview`] 换上；点成品交出 [`UiAction::VaultCraft`]，
//! 由外壳从网络取料。

use mw_items::{is_variant, ItemId, ItemRegistry};

use super::*;
use crate::draw::{Align, Color, DrawList, FontStyle, IconKind};
use crate::metal::{side_icon_button, slot_radius, well};
use crate::tokens::FONT_MICRO;
use crate::widgets::tooltip_lines;

/// 合成区占的高度（含与网格之间的空隙）。
pub(super) const AREA_H: f32 = 3.0 * PITCH + 6.0;

impl VaultScreen {
    fn area_y(&self) -> f32 {
        self.rect.y + 58.0 + self.lines as f32 * PITCH - 2.0 + 8.0
    }

    /// 合成区连同成品格在窗口里居中。
    fn craft_x(&self) -> f32 {
        let width = 3.0 * PITCH + 70.0 + CELL + 6.0;
        (self.rect.x + (self.rect.w - width) / 2.0).floor()
    }

    /// 合成格第 `i` 格（行优先）。
    pub fn craft_cell_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.craft_x() + (i % 3) as f32 * PITCH,
            self.area_y() + (i / 3) as f32 * PITCH,
            CELL,
            CELL,
        )
    }

    /// 成品格。
    pub fn result_rect(&self) -> Rect {
        Rect::new(
            self.craft_x() + 3.0 * PITCH + 70.0,
            self.area_y() + PITCH,
            CELL + 6.0,
            CELL + 6.0,
        )
    }

    /// 侧栏第 3 个按钮：清空合成区。
    pub fn clear_rect(&self) -> Rect {
        self.side_rect(3)
    }

    pub fn pattern(&self) -> [Option<u32>; 9] {
        self.pattern
    }

    pub fn ghost(&self) -> Option<u32> {
        self.ghost
    }

    /// 换上外壳算出的成品预览。
    pub fn set_preview(&mut self, preview: Option<VaultPreview>) {
        self.preview = preview;
    }

    /// 中键：鼠标下的网络格成为待放物品。
    pub(super) fn pick_ghost(&mut self) {
        let (x, y) = self.pointer;
        if let Some(i) = (0..COLS * self.lines).find(|&i| self.cell_rect(i).contains(x, y)) {
            // 合成只认新物品：带数据的那几行选不进合成区。
            let plain = |r: &&VaultRow| !r.fluid && !is_variant(r.key);
            if let Some(row) = self.row_at(i).filter(plain) {
                self.ghost = Some(row.key);
            }
        }
    }

    /// 拿着物品点合成格：只把种类记进摆放，手上的东西不动。
    pub(super) fn place_held(&mut self, item: u32) -> Option<Vec<UiAction>> {
        let (x, y) = self.pointer;
        let i = (0..9).find(|&i| self.craft_cell_rect(i).contains(x, y))?;
        if self.pattern[i] == Some(item) {
            return Some(vec![]);
        }
        self.pattern[i] = Some(item);
        self.pattern_changed()
    }

    fn pattern_changed(&mut self) -> Option<Vec<UiAction>> {
        self.preview = None;
        self.fill_deficits.clear();
        self.pending_batches = None;
        Some(vec![UiAction::VaultPattern(self.pattern)])
    }

    pub(super) fn craft_click(&mut self, shift: bool, button: Button) -> Option<Vec<UiAction>> {
        let (x, y) = self.pointer;
        if let Some(i) = (0..9).find(|&i| self.craft_cell_rect(i).contains(x, y)) {
            let new = match button {
                Button::Right => None,
                _ => self.ghost.or(self.pattern[i]),
            };
            // 没有待放物品时左键点非空格什么也不做，右键才清。
            let new = if button == Button::Left && self.ghost.is_none() {
                self.pattern[i]
            } else {
                new
            };
            if new == self.pattern[i] {
                return Some(vec![]);
            }
            self.pattern[i] = new;
            return self.pattern_changed();
        }
        if self.clear_rect().contains(x, y) {
            self.pattern = [None; 9];
            self.ghost = None;
            self.push_sound(UiSound::Click);
            return self.pattern_changed();
        }
        if self.result_rect().contains(x, y) {
            let ready = self.preview.is_some_and(|p| p.ready);
            return Some(if ready {
                self.push_sound(UiSound::Click);
                vec![UiAction::VaultCraft {
                    pattern: self.pattern,
                    all: shift,
                }]
            } else {
                self.push_sound(UiSound::Denied);
                vec![]
            });
        }
        None
    }

    pub(super) fn draw_craft(&self, items: &ItemRegistry, out: &mut DrawList) {
        let (px, py) = self.pointer;
        for i in 0..9 {
            let r = self.craft_cell_rect(i);
            well(out, r, r.contains(px, py));
            let deficit = self.fill_deficits.iter().any(|d| d.grid_slot == i);
            if let Some(k) = self.pattern[i].filter(|&k| (k as usize) < items.len()) {
                let id = ItemId(k);
                out.item(r.inset(4.0), id, Color::rgb(items.get(id).color));
            }
            if deficit {
                out.fill(r.inset(2.0), WARN.with_alpha(90));
                out.frame(r, WARN, 1.5);
            }
        }
        let tokens = out.look.tokens();
        let arrow = self.craft_cell_rect(2);
        out.icon(
            Rect::new(arrow.right() + 24.0, arrow.y + PITCH + 10.0, 16.0, 16.0),
            IconKind::ArrowRight,
            tokens.text_secondary,
        );
        let res = self.result_rect();
        let rad = slot_radius(out.look);
        out.fill_rounded(res, rad, tokens.surface_recessed);
        let ready = self.preview.is_some_and(|p| p.ready);
        out.frame_rounded(
            res,
            rad,
            if ready {
                tokens.accent_primary.fg
            } else {
                tokens.border_subtle
            },
            if ready { 2.0 } else { 1.0 },
        );
        if let Some(p) = self.preview.filter(|p| (p.item as usize) < items.len()) {
            let id = ItemId(p.item);
            out.item(res.inset(5.0), id, Color::rgb(items.get(id).color));
            if p.count > 1 {
                out.styled_text(
                    res.right() - 3.0,
                    res.bottom() - 13.0,
                    p.count.to_string(),
                    FONT_MICRO,
                    FontStyle::MonoNumeric,
                    None,
                    tokens.text_primary,
                    Align::Right,
                );
            }
            if !ready {
                out.fill(res.inset(2.0), tokens.surface_recessed.with_alpha(150));
            }
        }
        if let Some(g) = self.ghost.filter(|&g| (g as usize) < items.len()) {
            // 待放物品跟在鼠标旁。
            let id = ItemId(g);
            let r = Rect::new(px + 6.0, py + 6.0, 20.0, 20.0);
            out.item(r, id, Color::rgb(items.get(id).color));
        }
        let clear = self.clear_rect();
        side_icon_button(
            out,
            clear,
            IconKind::Close,
            &crate::i18n::tr("ui.vault.side.clear"),
            clear.contains(px, py),
            false,
        );
    }

    pub(super) fn craft_tip(&self, items: &ItemRegistry, out: &mut DrawList) -> bool {
        let (x, y) = self.pointer;
        if self.clear_rect().contains(x, y) {
            tooltip_lines(
                out,
                &[&crate::i18n::tr("ui.vault.tip.clear")],
                x,
                y,
                self.size,
            );
            return true;
        }
        for i in 0..9 {
            if self.craft_cell_rect(i).contains(x, y) {
                if let Some(d) = self.fill_deficits.iter().find(|d| d.grid_slot == i) {
                    let name = items.get(d.item).name.as_str();
                    let tip = crate::i18n::tr_args(
                        "ui.vault.tip.slot_missing",
                        &[
                            ("name", name),
                            ("have", &d.have.to_string()),
                            ("need", &d.need.to_string()),
                        ],
                    );
                    tooltip_lines(out, &[&tip], x, y, self.size);
                    return true;
                }
            }
        }
        if self.result_rect().contains(x, y) {
            let tip = match self.preview {
                Some(p) if (p.item as usize) < items.len() => {
                    let name = crate::tips::stack_lines(
                        items,
                        mw_items::ItemStack::new(ItemId(p.item), p.count),
                    );
                    let hint = crate::i18n::tr(if p.ready {
                        "ui.vault.tip.craft"
                    } else {
                        "ui.vault.tip.missing"
                    });
                    let mut lines = name;
                    lines.push(hint);
                    if let Some(n) = self.pending_batches.filter(|_| p.ready) {
                        lines.push(crate::i18n::tr_args(
                            "ui.vault.tip.batch_hint",
                            &[("n", &n.to_string())],
                        ));
                    }
                    lines
                }
                _ => vec![crate::i18n::tr("ui.vault.tip.pattern")],
            };
            let refs: Vec<&str> = tip.iter().map(String::as_str).collect();
            tooltip_lines(out, &refs, x, y, self.size);
            return true;
        }
        false
    }
}
