//! 全屏地图右侧可折叠图例与路标管理轻工具条（从 `map_full.rs` 拆出）。

use super::hud::HudInfo;
use super::theme_bridge::{mono_font, paint_hud_panel, semibold_font, HudPalette};
use super::Overlay;
use egui::{Align2, Area, FontId, Id, Order, Pos2, Rect, Stroke};
use mw_ui::i18n::tr;

const SIDEBAR_W: f32 = 196.0;

/// 全屏地图右侧工具条产生的瞬时操作。
#[derive(Clone, Debug)]
pub(super) enum MapCmd {
    ToggleSidebar,
    ToggleGrid,
    ToggleClaims,
    ToggleDocks,
    ToggleDeaths,
    ToggleWaypoints,
    CycleGroup,
    ToggleClaimsDrawer,
    ToggleClaimEdit,
    ClaimCmd(String),
    Focus((f64, f64), (f64, f64)),
    Delete(String),
    /// 在这个屏幕位置打开某个路标的菜单。
    Menu(String, Pos2),
}

impl Overlay {
    /// 右侧图层/路标工具条的屏幕矩形（供点击防穿透判定）。
    pub(super) fn sidebar_rect(&self, rect: Rect) -> Option<Rect> {
        if rect.width() < 360.0 || rect.height() < 160.0 {
            return None;
        }
        let open = self.map.sidebar_open;
        let w = if open { SIDEBAR_W } else { 32.0 };
        let h = if open {
            (rect.height() - 16.0).min(348.0)
        } else {
            28.0
        };
        Some(Rect::from_min_size(
            Pos2::new(rect.right() - w - 8.0, rect.top() + 8.0),
            egui::vec2(w, h),
        ))
    }

    /// 绘制可折叠右侧图例开关与路标管理轻工具条。
    pub(super) fn draw_map_sidebar(
        &self,
        ctx: &egui::Context,
        rect: Rect,
        pal: &HudPalette,
        info: &HudInfo,
    ) {
        let Some(panel) = self.sidebar_rect(rect) else {
            return;
        };
        let open = self.map.sidebar_open;
        let w = panel.width();
        Area::new(Id::new("mw-map-sidebar"))
            .order(Order::Tooltip)
            .fixed_pos(panel.min)
            .show(ctx, |ui| {
                ui.set_min_size(panel.size());
                paint_hud_panel(ui.painter(), panel, pal, pal.r2, Some(pal.accent));
                let btn = Rect::from_min_size(
                    Pos2::new(panel.right() - 26.0, panel.top() + 3.0),
                    egui::vec2(22.0, 22.0),
                );
                let tog = ui.allocate_rect(btn, egui::Sense::click());
                ui.painter().text(
                    btn.center(),
                    Align2::CENTER_CENTER,
                    if open { "»" } else { "«" },
                    semibold_font(ui.ctx(), 13.0),
                    pal.text_primary,
                );
                if tog.clicked() {
                    *self.map_sidebar_cmd.borrow_mut() = Some(MapCmd::ToggleSidebar);
                }
                if !open {
                    return;
                }
                ui.painter().text(
                    Pos2::new(panel.left() + 10.0, panel.top() + 14.0),
                    Align2::LEFT_CENTER,
                    tr("desk.map.toolbar"),
                    semibold_font(ui.ctx(), 12.0),
                    pal.text_primary,
                );
                let mut y = panel.top() + 30.0;
                let toggles = [
                    (
                        MapCmd::ToggleGrid,
                        self.map.show_grid,
                        "desk.map.legend_grid",
                        pal.text_secondary,
                    ),
                    (
                        MapCmd::ToggleClaims,
                        self.map.show_claims,
                        "desk.map.legend_claims",
                        pal.vault,
                    ),
                    (
                        MapCmd::ToggleDocks,
                        self.map.show_docks,
                        "desk.map.legend_docks",
                        pal.logistics,
                    ),
                    (
                        MapCmd::ToggleDeaths,
                        self.map.show_deaths,
                        "desk.map.legend_deaths",
                        pal.danger,
                    ),
                    (
                        MapCmd::ToggleWaypoints,
                        self.map.show_waypoints,
                        "desk.map.legend_waypoints",
                        pal.power,
                    ),
                ];
                for (cmd, on, key, dot) in toggles {
                    let row = Rect::from_min_size(
                        Pos2::new(panel.left() + 8.0, y),
                        egui::vec2(w - 16.0, 20.0),
                    );
                    let resp = ui.allocate_rect(row, egui::Sense::click());
                    if on {
                        ui.painter().rect_filled(row, pal.r1, pal.surface_recessed);
                    }
                    ui.painter().circle_filled(
                        Pos2::new(row.left() + 9.0, row.center().y),
                        3.5,
                        if on { dot } else { pal.text_disabled },
                    );
                    ui.painter().text(
                        Pos2::new(row.left() + 18.0, row.center().y),
                        Align2::LEFT_CENTER,
                        tr(key),
                        FontId::proportional(11.5),
                        if on {
                            pal.text_primary
                        } else {
                            pal.text_disabled
                        },
                    );
                    if resp.clicked() {
                        *self.map_sidebar_cmd.borrow_mut() = Some(cmd);
                    }
                    y += 22.0;
                }
                y += 4.0;
                ui.painter().line_segment(
                    [
                        Pos2::new(panel.left() + 8.0, y),
                        Pos2::new(panel.right() - 8.0, y),
                    ],
                    Stroke::new(1.0, pal.border_subtle),
                );
                y += 6.0;
                let grp_r = Rect::from_min_size(
                    Pos2::new(panel.left() + 8.0, y),
                    egui::vec2(w - 16.0, 20.0),
                );
                let grp_resp = ui.allocate_rect(grp_r, egui::Sense::click());
                let (bg, ink) = if self.map.group_filter.is_some() {
                    (pal.surface_elevated, pal.accent)
                } else {
                    (pal.surface_recessed, pal.text_secondary)
                };
                ui.painter().rect_filled(grp_r, pal.r1, bg);
                let label = mw_ui::i18n::tr_args(
                    "desk.wp.sidebar_group",
                    &[("group", &self.group_filter_label())],
                );
                ui.painter().text(
                    Pos2::new(grp_r.left() + 6.0, grp_r.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(11.0),
                    ink,
                );
                if grp_resp.clicked() {
                    *self.map_sidebar_cmd.borrow_mut() = Some(MapCmd::CycleGroup);
                }
                y += 24.0;
                ui.painter().text(
                    Pos2::new(panel.left() + 10.0, y + 6.0),
                    Align2::LEFT_CENTER,
                    tr("desk.map.waypoints_title"),
                    semibold_font(ui.ctx(), 11.5),
                    pal.accent,
                );
                y += 18.0;
                let wps: Vec<_> = self
                    .waypoints
                    .marks()
                    .into_iter()
                    .filter(|w| self.group_matches(w))
                    .collect();
                if wps.is_empty() {
                    ui.painter().text(
                        Pos2::new(panel.left() + 10.0, y + 8.0),
                        Align2::LEFT_CENTER,
                        tr("desk.map.waypoint_empty"),
                        FontId::proportional(11.0),
                        pal.text_disabled,
                    );
                    return;
                }
                for wp in wps {
                    if y + 20.0 > panel.bottom() - 6.0 {
                        break;
                    }
                    let focus_r = Rect::from_min_size(
                        Pos2::new(panel.left() + 8.0, y),
                        egui::vec2(w - 50.0, 20.0),
                    );
                    let del_r = Rect::from_min_size(
                        Pos2::new(focus_r.right() + 4.0, y),
                        egui::vec2(30.0, 20.0),
                    );
                    let row = ui.allocate_rect(focus_r, egui::Sense::click());
                    if row.secondary_clicked() {
                        let at = row.interact_pointer_pos().unwrap_or(focus_r.center());
                        *self.map_sidebar_cmd.borrow_mut() =
                            Some(MapCmd::Menu(wp.name.clone(), at));
                    }
                    if row.clicked() {
                        *self.map_sidebar_cmd.borrow_mut() = Some(MapCmd::Focus(
                            (info.pos.x, info.pos.z),
                            (wp.pos[0] as f64, wp.pos[2] as f64),
                        ));
                    }
                    ui.painter().text(
                        Pos2::new(focus_r.left() + 4.0, focus_r.center().y),
                        Align2::LEFT_CENTER,
                        &wp.name,
                        mono_font(11.0),
                        if wp.enabled {
                            pal.text_primary
                        } else {
                            pal.text_disabled
                        },
                    );
                    let del_resp = ui.allocate_rect(del_r, egui::Sense::click());
                    ui.painter()
                        .rect_filled(del_r, pal.r1, pal.surface_recessed);
                    ui.painter().text(
                        del_r.center(),
                        Align2::CENTER_CENTER,
                        tr("desk.map.waypoint_del"),
                        FontId::proportional(10.5),
                        pal.danger,
                    );
                    if del_resp.clicked() {
                        *self.map_sidebar_cmd.borrow_mut() = Some(MapCmd::Delete(wp.name.clone()));
                    }
                    y += 22.0;
                }
            });
    }

    /// 执行全屏地图侧栏本帧触发的命令。
    pub fn apply_map_sidebar_cmd(&mut self) {
        let Some(cmd) = self.map_sidebar_cmd.borrow_mut().take() else {
            return;
        };
        match cmd {
            MapCmd::ToggleSidebar => self.map.sidebar_open = !self.map.sidebar_open,
            MapCmd::ToggleGrid => self.map.show_grid = !self.map.show_grid,
            MapCmd::ToggleClaims => self.map.show_claims = !self.map.show_claims,
            MapCmd::ToggleDocks => self.map.show_docks = !self.map.show_docks,
            MapCmd::ToggleDeaths => self.map.show_deaths = !self.map.show_deaths,
            MapCmd::ToggleWaypoints => self.map.show_waypoints = !self.map.show_waypoints,
            MapCmd::CycleGroup => self.cycle_waypoint_group(false),
            MapCmd::ToggleClaimsDrawer => {
                self.map.claims_drawer_open = !self.map.claims_drawer_open;
            }
            MapCmd::ToggleClaimEdit => self.map.claim_edit = !self.map.claim_edit,
            MapCmd::ClaimCmd(line) => {
                self.claims.queue_remote(line);
            }
            MapCmd::Focus(player, target) => self.map.focus_world(player, target),
            MapCmd::Delete(name) => {
                let _ = self.waypoints.remove(&name);
                self.close_map_menu();
            }
            MapCmd::Menu(name, at) => self.open_point_menu(name, at),
        }
    }
}
