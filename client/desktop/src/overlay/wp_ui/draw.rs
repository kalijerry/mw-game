//! 路标管理列表（U 键）的绘制：顶栏、筛选、排序、批量操作栏与滚动列表。单行在 `row.rs`。

use super::logic::{dim_label, filtered_sorted_marks};
use super::row::draw_row;
use super::{DimFilter, SortBy, WpAct, WpPanel, WpView};
use crate::overlay::map_waypoints::mark_color;
use crate::overlay::theme_bridge::{mono_font, semibold_font, HudPalette};
use crate::overlay::Overlay;
use egui::{Align2, Area, FontId, Id, Order, ScrollArea, Sense, Stroke};
use mw_mod_waypoints::BOOK_MAX;
use mw_ui::i18n::{tr, tr_args};

const LIST_W: f32 = 680.0;
const LIST_H: f32 = 500.0;

impl Overlay {
    /// 绘制居中的路标管理列表面板（U 键）。
    pub(in crate::overlay) fn draw_waypoint_list(
        &self,
        ctx: &egui::Context,
        pal: &HudPalette,
        player: (f64, f64),
    ) {
        if !matches!(self.wp_ui.view.borrow().panel, WpPanel::List) {
            return;
        }
        let screen = ctx.content_rect();
        let w = LIST_W.min((screen.width() - 32.0).max(320.0));
        let h = LIST_H.min((screen.height() - 40.0).max(240.0));
        let all = self.waypoints.all_marks();
        let dims = self.waypoints.dims();
        let cur_dim = self.waypoints.dim().to_owned();
        let total = all.len();
        let visible_total = all.iter().filter(|d| d.mark.enabled).count();
        let mut acts = Vec::new();

        let area = Area::new(Id::new("mw-wp-list"))
            .order(Order::Tooltip)
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(pal.surface_elevated)
                    .stroke(Stroke::new(1.5, pal.accent))
                    .corner_radius(pal.r2)
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        let inner = egui::vec2(w - 24.0, h - 24.0);
                        ui.set_min_size(inner);
                        ui.set_max_size(inner);
                        let mut st = self.wp_ui.view.borrow_mut();
                        let items = filtered_sorted_marks(
                            all,
                            &cur_dim,
                            &st.dim_filter,
                            &st.search,
                            st.sort,
                            player,
                        );
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(tr("desk.wp.list_title"))
                                    .font(semibold_font(ui.ctx(), 15.0))
                                    .color(pal.text_primary),
                            );
                            ui.label(
                                egui::RichText::new(tr_args(
                                    "desk.wp.count_summary",
                                    &[
                                        ("shown", &visible_total.to_string()),
                                        ("total", &total.to_string()),
                                        ("max", &BOOK_MAX.to_string()),
                                    ],
                                ))
                                .font(mono_font(12.0))
                                .color(pal.text_secondary),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button(tr("desk.wp.close_btn")).clicked() {
                                        acts.push(WpAct::Close);
                                    }
                                    if ui.button(tr("desk.wp.new_btn")).clicked() {
                                        acts.push(WpAct::OpenCreate);
                                    }
                                    let mut keep_hist = self.keep_death_history;
                                    if ui
                                        .checkbox(&mut keep_hist, tr("desk.wp.keep_death_history"))
                                        .changed()
                                    {
                                        self.wp_ui.death_history_toggle.set(true);
                                    }
                                },
                            );
                        });
                        ui.horizontal_wrapped(|ui| {
                            let all_on = matches!(st.dim_filter, DimFilter::All);
                            if ui.selectable_label(all_on, tr("desk.wp.dim_all")).clicked() {
                                st.dim_filter = DimFilter::All;
                            }
                            let cur_on = matches!(st.dim_filter, DimFilter::Current);
                            if ui
                                .selectable_label(cur_on, tr("desk.wp.dim_current"))
                                .clicked()
                            {
                                st.dim_filter = DimFilter::Current;
                            }
                            for d in &dims {
                                let active = st.dim_filter == DimFilter::Only(d.clone());
                                if ui.selectable_label(active, dim_label(d)).clicked() {
                                    st.dim_filter = DimFilter::Only(d.clone());
                                }
                            }
                            let search = ui.add(
                                egui::TextEdit::singleline(&mut st.search)
                                    .hint_text(tr("desk.wp.search_hint"))
                                    .desired_width(140.0),
                            );
                            st.search_focused = search.has_focus();
                        });
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(tr("desk.wp.sort_label"))
                                    .font(FontId::proportional(12.0))
                                    .color(pal.text_secondary),
                            );
                            for (s, key) in [
                                (SortBy::Id, "desk.wp.sort_id"),
                                (SortBy::Name, "desk.wp.sort_name"),
                                (SortBy::Distance, "desk.wp.sort_dist"),
                                (SortBy::Color, "desk.wp.sort_color"),
                            ] {
                                if ui.selectable_label(st.sort == s, tr(key)).clicked() {
                                    st.sort = s;
                                }
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let all_picked = !items.is_empty()
                                        && items.iter().all(|d| {
                                            st.picked
                                                .contains(&(d.dim.clone(), d.mark.name.clone()))
                                        });
                                    let key = if all_picked {
                                        "desk.map.menu_none"
                                    } else {
                                        "desk.map.menu_pick_all"
                                    };
                                    if ui
                                        .add_enabled(!items.is_empty(), egui::Button::new(tr(key)))
                                        .clicked()
                                    {
                                        if all_picked {
                                            for d in &items {
                                                st.picked
                                                    .remove(&(d.dim.clone(), d.mark.name.clone()));
                                            }
                                        } else {
                                            for d in &items {
                                                st.picked
                                                    .insert((d.dim.clone(), d.mark.name.clone()));
                                            }
                                        }
                                    }
                                },
                            );
                        });
                        if !st.picked.is_empty() {
                            draw_batch_bar(ui, &mut st, pal, &mut acts);
                        }
                        ui.separator();
                        if items.is_empty() {
                            ui.centered_and_justified(|ui| {
                                ui.label(
                                    egui::RichText::new(tr("desk.wp.empty"))
                                        .color(pal.text_disabled),
                                );
                            });
                            return;
                        }
                        let row_h = (h - 165.0).max(120.0);
                        ScrollArea::vertical().max_height(row_h).show(ui, |ui| {
                            for item in &items {
                                draw_row(ui, &mut st, item, &cur_dim, player, pal, &mut acts);
                            }
                        });
                    });
            });
        self.wp_ui.rect.set(Some(area.response.rect));
        self.wp_ui.acts.borrow_mut().append(&mut acts);
    }
}

fn draw_batch_bar(ui: &mut egui::Ui, st: &mut WpView, pal: &HudPalette, acts: &mut Vec<WpAct>) {
    let picked: Vec<(String, String)> = st.picked.iter().cloned().collect();
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(tr_args(
                "desk.wp.picked_count",
                &[("n", &picked.len().to_string())],
            ))
            .color(pal.accent),
        );
        if ui.button(tr("desk.wp.batch_show")).clicked() {
            acts.push(WpAct::BatchEnable(picked.clone(), true));
        }
        if ui.button(tr("desk.wp.batch_hide")).clicked() {
            acts.push(WpAct::BatchEnable(picked.clone(), false));
        }
        if ui.button(tr("desk.wp.batch_global")).clicked() {
            acts.push(WpAct::BatchGlobal(picked.clone(), true));
        }
        if ui.button(tr("desk.wp.batch_local")).clicked() {
            acts.push(WpAct::BatchGlobal(picked.clone(), false));
        }
        if ui.button(tr("desk.wp.batch_color")).clicked() {
            st.batch_color_open = !st.batch_color_open;
        }
        if st.batch_color_open {
            for i in 0..8u8 {
                let (r, resp) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::click());
                ui.painter()
                    .rect_filled(r.shrink(1.5), 3.0, mark_color(i, false, pal));
                if resp.clicked() {
                    acts.push(WpAct::BatchColor(picked.clone(), i));
                }
            }
        }
        if ui.button(tr("desk.map.waypoint_del")).clicked() {
            acts.push(WpAct::Delete(picked));
        }
    });
}
