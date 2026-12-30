//! 三栏手柄焦点覆盖层绘制：窄屏右目录开关、右栏焦点环、动作菜单与底部提示条。

use mw_items::PlayerInv;

use crate::bookmark_rail::layout::{RailHit, RailLayout};
use crate::draw::{Align, DrawList, IconKind, Rect};
use crate::layout_3col::Layout3Col;
use crate::lookup_dock::{DockView, LookupDock, Placement};
use crate::pad_nav::FocusColumn;
use crate::theme::{ACCENT, PANEL, PANEL_EDGE, PANEL_LIGHT, TEXT, TEXT_DIM, TEXT_SIZE};
use crate::ui::{Data, Ui};
use crate::widgets::{button_state, draw_focus_ring, ButtonState};

pub(crate) fn rail_targets(lay: &RailLayout) -> Vec<(Rect, RailHit)> {
    let mut out = vec![(lay.new_group_btn, RailHit::NewGroup)];
    if let Some(c) = lay.close_btn {
        out.push((c, RailHit::CloseDrawer));
    }
    for g in &lay.groups {
        out.push((g.header, RailHit::GroupToggle(g.group_id.clone())));
        for (opt, hit) in [
            (g.dec_btn, RailHit::GroupDec(g.group_id.clone())),
            (g.inc_btn, RailHit::GroupInc(g.group_id.clone())),
            (g.chain_btn, RailHit::GroupChainCraft(g.group_id.clone())),
            (g.pin_btn, RailHit::GroupPinHud(g.group_id.clone())),
        ] {
            if let Some(r) = opt {
                out.push((r, hit));
            }
        }
        out.push((g.mode_btn, RailHit::GroupMode(g.group_id.clone())));
        out.push((g.export_btn, RailHit::GroupExport(g.group_id.clone())));
        out.push((g.del_btn, RailHit::GroupDelete(g.group_id.clone())));
        for e in &g.entries {
            out.push((e.row, RailHit::EntryRow(g.group_id.clone(), e.entry_idx)));
            out.push((
                e.dec_btn,
                RailHit::EntryDec(g.group_id.clone(), e.entry_idx),
            ));
            out.push((
                e.inc_btn,
                RailHit::EntryInc(g.group_id.clone(), e.entry_idx),
            ));
        }
    }
    out.push((lay.import_btn, RailHit::ImportPreset));
    if let Some((_, btn)) = lay.undo_bar {
        out.push((btn, RailHit::UndoDelete));
    }
    out
}

pub(crate) fn dock_targets(
    dock: &LookupDock,
    place: Placement,
    view: DockView<'_>,
    marks: &[String],
) -> Vec<Rect> {
    let (prev, next) = LookupDock::arrows(place.rect);
    let (filter, sort) = LookupDock::toolbar_rects(place.rect);
    let mut out = vec![
        prev,
        next,
        filter,
        sort,
        LookupDock::history_button(place.rect),
        place.mark,
        LookupDock::search_box(place.rect, place.mark),
        LookupDock::fluids_button(place.rect),
    ];
    out.extend(
        dock.cells(place.rect, view, marks)
            .into_iter()
            .map(|(r, _)| r),
    );
    out
}

impl Ui {
    /// 绘制窄屏右目录抽屉开关、右栏焦点环、动作菜单、导入导出弹窗与底部手柄提示条。
    pub(crate) fn draw_pad_atlas_overlay(
        &self,
        lay: Layout3Col,
        place: Option<Placement>,
        data: &Data,
        player: &PlayerInv,
        out: &mut DrawList,
    ) {
        if self.draw_plan_overlay(lay, data, player, out) {
            return;
        }
        if let Some(toggle) = lay.dock_toggle {
            let hover = toggle.contains(self.dock.pointer.0, self.dock.pointer.1);
            button_state(
                out,
                toggle,
                "",
                ButtonState {
                    hover,
                    active: lay.dock_drawer,
                    ..Default::default()
                },
            );
            let icon = Rect::new(
                toggle.x + (toggle.w - 16.0) * 0.5,
                toggle.y + (toggle.h - 16.0) * 0.5,
                16.0,
                16.0,
            );
            out.icon(
                icon,
                IconKind::Search,
                out.look.text(if lay.dock_drawer { ACCENT } else { TEXT }),
            );
        }
        if self.col_nav.column == FocusColumn::RightDock {
            if let (Some(place), Some(idx)) = (place, self.col_nav.dock_focus) {
                let view = DockView {
                    items: data.items,
                    recipes: data.recipes,
                    inv: &player.inv,
                };
                if let Some(&r) =
                    dock_targets(&self.dock, place, view, &self.settings.bookmarks).get(idx)
                {
                    draw_focus_ring(out, r);
                }
            }
        }
        if let Some(menu) = &self.col_nav.action_menu {
            let (box_r, _) = menu.rect(self.size, self.touch);
            out.fill(box_r, PANEL.with_alpha(238));
            out.frame(box_r, ACCENT, 1.5);
            out.text(
                box_r.x + 8.0,
                box_r.y + 5.0,
                crate::i18n::tr("ui.pad.atlas.menu_title"),
                TEXT_SIZE - 1.0,
                ACCENT,
                Align::Left,
            );
            for (i, (&act, r)) in menu
                .items
                .iter()
                .zip(menu.row_rects(self.size, self.touch))
                .enumerate()
            {
                let sel =
                    i == menu.selected || r.contains(self.dock.pointer.0, self.dock.pointer.1);
                out.fill(r, if sel { PANEL_LIGHT } else { PANEL });
                out.frame(r, PANEL_EDGE, 1.0);
                out.text(
                    r.x + 8.0,
                    r.y + (r.h - TEXT_SIZE) * 0.5,
                    act.label(),
                    TEXT_SIZE - 1.0,
                    if sel { ACCENT } else { TEXT },
                    Align::Left,
                );
                if i == menu.selected {
                    draw_focus_ring(out, r);
                }
            }
        }
        if self.col_nav.show_hint_bar {
            let bar = Rect::new(
                8.0,
                self.size.1 - 26.0,
                (self.size.0 - 16.0).max(80.0),
                22.0,
            );
            out.fill(bar, PANEL.with_alpha(210));
            out.frame(bar, PANEL_EDGE, 1.0);
            out.text(
                bar.x + bar.w * 0.5,
                bar.y + 4.0,
                crate::i18n::tr("ui.pad.atlas.hint_bar"),
                TEXT_SIZE - 2.0,
                TEXT_DIM,
                Align::Center,
            );
        }
        if let Some(dlg) = &self.rail.preset {
            dlg.draw(self.size, self.touch, out);
        }
    }
}
