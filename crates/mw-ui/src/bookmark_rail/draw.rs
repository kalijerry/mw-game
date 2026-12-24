//! 左侧收藏栏框架绘制：折叠按钮、栏头、滚动裁剪区、色带与底部撤销条。

use mw_items::{BookmarkStore, GroupMode, Inventory};

use super::badge::group_display_name;
use super::layout::{self, RailHit, RailLayout, COMPACT_W};
use super::{BookmarkRail, UNDO_DURATION_SECS};
use crate::draw::{Align, DrawList, IconKind, Rect, UiRole};
use crate::layout_3col::RailMode;
use crate::theme::*;
use crate::ui::Data;
use crate::widgets::{button_state, draw_focus_ring, panel, ButtonState};

pub(super) fn small_btn(out: &mut DrawList, r: Rect, label: &str, hover: bool, active: bool) {
    let state = ButtonState {
        hover,
        active,
        ..ButtonState::default()
    };
    button_state(out, r, label, state);
}

pub(crate) fn truncate(text: &str, max_w: f32) -> String {
    if max_w <= 8.0 {
        return String::new();
    }
    let (mut out, mut used) = (String::new(), 0.0);
    for ch in text.chars() {
        let cw = if ch.is_ascii() { 6.5 } else { 11.5 };
        if used + cw > max_w {
            break;
        }
        out.push(ch);
        used += cw;
    }
    out
}

fn draw_strip(out: &mut DrawList, r: Rect, mode: GroupMode, active: bool) {
    match mode {
        GroupMode::ChainMode => {
            out.fill(r, CYAN);
            if active {
                out.frame(r, ACCENT, 1.0);
            }
        }
        GroupMode::ListMode => {
            let color = if active { ACCENT_DIM } else { TEXT_DIM };
            let mut y = r.y;
            while y < r.bottom() {
                out.fill(Rect::new(r.x, y, r.w, 4.0_f32.min(r.bottom() - y)), color);
                y += 7.0;
            }
        }
    }
}

impl BookmarkRail {
    pub(crate) fn draw(
        &self,
        mode: RailMode,
        store: &BookmarkStore,
        data: &Data,
        inv: &Inventory,
        touch: bool,
        out: &mut DrawList,
    ) {
        if let Some(toggle) = mode.toggle_rect() {
            self.draw_toggle(toggle, store, out);
        }
        let Some(body) = mode.panel_rect() else {
            return;
        };
        let is_drawer = matches!(mode, RailMode::Drawer { .. });
        let lay = layout::build(
            body,
            store,
            self.scroll,
            self.undo.is_some(),
            is_drawer,
            touch,
        );
        panel(out, body, "");
        self.draw_header(&lay, store, out);
        self.draw_list(&lay, store, data, inv, out);
        let imp_hover = lay.import_btn.contains(self.pointer.0, self.pointer.1);
        small_btn(
            out,
            lay.import_btn,
            &crate::i18n::tr("ui.bookmark.import"),
            imp_hover,
            false,
        );
        if self.focused_hit == Some(RailHit::ImportPreset) {
            draw_focus_ring(out, lay.import_btn);
        }
        if let Some((bar, btn)) = lay.undo_bar {
            self.draw_undo(bar, btn, out);
        } else if let Some((msg, _)) = &self.notice {
            let y = (lay.import_btn.y - 26.0).max(lay.viewport.y);
            let bar = Rect::new(body.x + 4.0, y, lay.viewport.w, 24.0);
            out.fill(bar, PANEL_LIGHT);
            out.frame(bar, WARN, 1.0);
            out.text(
                bar.x + 5.0,
                bar.y + 5.0,
                truncate(msg, (bar.w - 10.0).max(0.0)),
                TEXT_SIZE - 2.0,
                WARN,
                Align::Left,
            );
        }
    }

    fn draw_toggle(&self, toggle: Rect, store: &BookmarkStore, out: &mut DrawList) {
        let hover = toggle.contains(self.pointer.0, self.pointer.1);
        small_btn(out, toggle, "", hover, self.drawer_open);
        crate::draw::label_last_hint(out, UiRole::Button, || crate::i18n::tr("ui.bookmark.title"));
        let icon_r = Rect::new(
            toggle.x + 5.0,
            toggle.y + (toggle.h - 14.0) * 0.5,
            14.0,
            14.0,
        );
        let star_c = out.look.text(if self.drawer_open { ACCENT } else { TEXT });
        out.icon(icon_r, IconKind::Star, star_c);
        out.text(
            toggle.right() - 6.0,
            toggle.y + (toggle.h - TEXT_SIZE) * 0.5,
            Self::total_entries(store).to_string(),
            TEXT_SIZE,
            TEXT,
            Align::Right,
        );
    }

    fn draw_header(&self, lay: &RailLayout, store: &BookmarkStore, out: &mut DrawList) {
        let over = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let title_w = (lay.new_group_btn.x - lay.header.x - 6.0).max(0.0);
        let title = format!(
            "{} ({})",
            crate::i18n::tr("ui.bookmark.title"),
            Self::total_entries(store)
        );
        out.text(
            lay.header.x + 4.0,
            lay.header.y + 6.0,
            truncate(&title, title_w),
            TEXT_SIZE,
            ACCENT,
            Align::Left,
        );
        small_btn(out, lay.new_group_btn, "+", over(lay.new_group_btn), false);
        if self.focused_hit == Some(RailHit::NewGroup) {
            draw_focus_ring(out, lay.new_group_btn);
        }
        if let Some(close) = lay.close_btn {
            small_btn(out, close, "×", over(close), false);
            if self.focused_hit == Some(RailHit::CloseDrawer) {
                draw_focus_ring(out, close);
            }
        }
    }

    fn draw_list(
        &self,
        lay: &RailLayout,
        store: &BookmarkStore,
        data: &Data,
        inv: &Inventory,
        out: &mut DrawList,
    ) {
        let vp = lay.viewport;
        let active_id = self.active_group_id(store);
        let drag_on = self.dragging.as_ref().is_some_and(|d| d.active);
        let wide = vp.w >= COMPACT_W;
        out.with_clip(vp, |out| {
            if store.groups.is_empty() {
                let msg = truncate(&crate::i18n::tr("ui.bookmark.empty"), vp.w - 8.0);
                out.text(
                    vp.x + vp.w * 0.5,
                    vp.y + 12.0,
                    msg,
                    TEXT_SIZE - 1.0,
                    TEXT_DIM,
                    Align::Center,
                );
                return;
            }
            for gl in &lay.groups {
                let g = &store.groups[gl.group_idx];
                let is_act = active_id == Some(g.id.as_str());
                if let Some(strip) = gl.strip.intersect(vp) {
                    draw_strip(out, strip, g.mode, is_act);
                }
                if gl.header.bottom() >= vp.y && gl.header.y <= vp.bottom() {
                    self.draw_group_header(gl, g, data, inv, is_act, drag_on, out);
                }
                for el in &gl.entries {
                    if el.row.bottom() >= vp.y && el.row.y <= vp.bottom() {
                        let entry = &g.entries[el.entry_idx];
                        self.draw_entry(gl, el, g, entry, data, inv, wide, drag_on, out);
                    }
                }
            }
        });
    }

    fn draw_undo(&self, bar: Rect, btn: Rect, out: &mut DrawList) {
        let Some(undo) = &self.undo else {
            return;
        };
        out.fill(bar, PANEL_LIGHT);
        out.frame(bar, ACCENT, 1.0);
        let frac = (undo.remaining_secs / UNDO_DURATION_SECS).clamp(0.0, 1.0);
        out.fill(
            Rect::new(bar.x + 1.0, bar.bottom() - 3.0, (bar.w - 2.0) * frac, 2.0),
            ACCENT,
        );
        let name = group_display_name(&undo.group);
        let msg = crate::i18n::tr_args("ui.bookmark.undo_deleted", &[("name", &name)]);
        out.text(
            bar.x + 4.0,
            bar.y + 7.0,
            truncate(&msg, (btn.x - bar.x - 6.0).max(0.0)),
            TEXT_SIZE - 1.0,
            TEXT,
            Align::Left,
        );
        let hover = btn.contains(self.pointer.0, self.pointer.1);
        small_btn(out, btn, &crate::i18n::tr("ui.bookmark.undo"), hover, true);
    }
}
