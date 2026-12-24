//! 右键菜单的画法：浅灰立体边框，行是可点的条，和物品窗口一个样子。

use super::hud::HudInfo;
use super::map_menu::{feet, Act, Menu, Page, Spot};
use super::map_menu_widgets::{bevel, c32, item, list_row, title, ROW};
use super::map_waypoints::mark_color;
use super::theme_bridge::HudPalette;
use super::Overlay;
use egui::{Area, Color32, Id, Order, Pos2, Rect, Sense, Ui};
use mw_mod_waypoints::Mark;
use mw_ui::i18n::{tr, tr_args};
use mw_ui::pixel::{ART, RAISED, SUNKEN};
use std::collections::BTreeSet;

const WIDTH: f32 = 188.;
/// 列表一次最多露出几行，再多滚动。
const LIST_ROWS: f32 = 9.;

impl Overlay {
    /// 菜单开着就画在指针旁边，出界时往里收。
    pub(super) fn draw_map_menu(
        &self,
        ctx: &egui::Context,
        map: Rect,
        pal: &HudPalette,
        info: &HudInfo,
    ) {
        let mut open = self.map_menu.open.borrow_mut();
        let Some(menu) = open.as_mut() else {
            self.map_menu.rect.set(None);
            return;
        };
        let size = self
            .map_menu
            .rect
            .get()
            .map_or(egui::vec2(WIDTH, 160.), |r| r.size());
        let at = Pos2::new(
            menu.at.x.min(map.right() - size.x - 4.).max(map.left()),
            menu.at.y.min(map.bottom() - size.y - 4.).max(map.top()),
        );
        let mut acts = Vec::new();
        let area = Area::new(Id::new("mw-map-menu"))
            .order(Order::Tooltip)
            .fixed_pos(at)
            .show(ctx, |ui| {
                let back = ui.painter().add(egui::Shape::Noop);
                let frame = egui::Frame::new().inner_margin(6.).show(ui, |ui| {
                    ui.set_width(WIDTH - 12.);
                    ui.spacing_mut().item_spacing.y = 0.;
                    self.menu_page(ui, menu, pal, info, &mut acts);
                });
                // 先量出大小，再把底板垫在内容下面。
                let r = frame.response.rect;
                let o = c32(RAISED.outline);
                let inner = r.shrink(ART);
                let lit = Rect::from_min_max(inner.min, inner.max - egui::vec2(ART, ART));
                let shapes = [
                    (r, o),
                    (inner, c32(RAISED.shade)),
                    (lit, c32(RAISED.light)),
                    (inner.shrink(ART), c32(RAISED.fill)),
                ]
                .map(|(rect, fill)| egui::Shape::rect_filled(rect, 0., fill));
                ui.painter().set(back, egui::Shape::Vec(shapes.to_vec()));
            });
        self.map_menu.rect.set(Some(area.response.rect));
        self.map_menu.acts.borrow_mut().append(&mut acts);
    }

    fn menu_page(
        &self,
        ui: &mut Ui,
        menu: &mut Menu,
        pal: &HudPalette,
        info: &HudInfo,
        acts: &mut Vec<Act>,
    ) {
        let spot = menu.spot;
        let may = self.map_menu.may_teleport;
        match &mut menu.page {
            Page::Ground => self.ground_page(ui, spot, may, acts),
            Page::Point(name) => {
                let found = self.waypoints.marks().into_iter().find(|m| m.name == *name);
                match found {
                    Some(m) => point_page(ui, &m, may, self.privacy, info, acts),
                    None => self.ground_page(ui, spot, may, acts),
                }
            }
            Page::List { near, picked } => self.list_page(ui, near, picked, pal, acts),
            Page::Rename { name, text: edit } => {
                title(ui, &tr("desk.map.menu_rename"), "");
                ui.add_space(4.);
                ui.visuals_mut().extreme_bg_color = c32(SUNKEN.light);
                ui.visuals_mut().override_text_color = Some(Color32::WHITE);
                let field = ui.add(
                    egui::TextEdit::singleline(edit)
                        .char_limit(mw_mod_waypoints::NAME_MAX)
                        .desired_width(f32::INFINITY),
                );
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if !field.has_focus() && !field.lost_focus() {
                    field.request_focus();
                }
                ui.add_space(4.);
                let ready = !edit.trim().is_empty();
                if (item(ui, &tr("desk.map.menu_ok"), ready) || enter) && ready {
                    acts.push(Act::Rename(name.clone(), edit.clone()));
                }
                if item(ui, &tr("desk.map.menu_back"), true) {
                    acts.push(Act::Show(Page::Point(name.clone())));
                }
            }
            Page::Color(name) => {
                title(ui, &tr("desk.map.menu_color"), "");
                let (r, _) = ui.allocate_exact_size(egui::vec2(WIDTH - 12., 52.), Sense::hover());
                for i in 0..8u8 {
                    let cell = Rect::from_min_size(
                        r.min + egui::vec2(f32::from(i % 4) * 44., 2. + f32::from(i / 4) * 25.),
                        egui::vec2(40., 22.),
                    );
                    let resp = ui.interact(cell, ui.id().with(("color", i)), Sense::click());
                    bevel(ui, cell, if resp.hovered() { SUNKEN } else { RAISED });
                    ui.painter()
                        .rect_filled(cell.shrink(5.), 0., mark_color(i, false, pal));
                    if resp.clicked() {
                        acts.push(Act::Color(name.clone(), i));
                    }
                }
                if item(ui, &tr("desk.map.menu_back"), true) {
                    acts.push(Act::Show(Page::Point(name.clone())));
                }
            }
        }
    }

    fn ground_page(&self, ui: &mut Ui, spot: Spot, may: bool, acts: &mut Vec<Act>) {
        title(
            ui,
            &mw_ui::privacy::mask_xz(self.privacy, spot.x, spot.z),
            "",
        );
        if item(ui, &tr("desk.map.menu_new"), true) {
            acts.push(Act::Create);
        }
        let ground = Self::ground_feet(spot);
        let label = match (may, ground) {
            (false, _) => "desk.map.menu_tp_locked",
            (true, None) => "desk.map.menu_tp_unknown",
            (true, Some(_)) => "desk.map.menu_tp",
        };
        if item(ui, &tr(label), may && ground.is_some()) {
            acts.extend(ground.map(Act::Teleport));
        }
        if item(ui, &tr("desk.map.menu_copy"), true) {
            acts.push(Act::Copy([spot.x, spot.y, spot.z]));
        }
        let n = self.waypoints.marks().len();
        let label = tr_args("desk.map.menu_all", &[("n", &n.to_string())]);
        if item(ui, &label, n > 0) {
            acts.push(Act::Show(Page::List {
                near: None,
                picked: BTreeSet::new(),
            }));
        }
    }

    fn list_page(
        &self,
        ui: &mut Ui,
        near: &Option<Vec<String>>,
        picked: &mut BTreeSet<String>,
        pal: &HudPalette,
        acts: &mut Vec<Act>,
    ) {
        let mut marks = self.waypoints.marks();
        if let Some(near) = near {
            marks.retain(|m| near.contains(&m.name));
        }
        picked.retain(|n| marks.iter().any(|m| m.name == *n));
        let key = if near.is_some() {
            "desk.map.menu_here"
        } else {
            "desk.map.menu_list"
        };
        title(ui, &tr_args(key, &[("n", &marks.len().to_string())]), "");
        egui::ScrollArea::vertical()
            .max_height(ROW * LIST_ROWS)
            .show(ui, |ui| {
                for m in &marks {
                    list_row(ui, m, picked, pal, acts);
                }
            });
        let all = !marks.is_empty() && picked.len() == marks.len();
        let key = if all {
            "desk.map.menu_none"
        } else {
            "desk.map.menu_pick_all"
        };
        if item(ui, &tr(key), !marks.is_empty()) {
            picked.clear();
            if !all {
                picked.extend(marks.iter().map(|m| m.name.clone()));
            }
        }
        let n = picked.len().to_string();
        let label = tr_args("desk.map.menu_delete_picked", &[("n", &n)]);
        if item(ui, &label, !picked.is_empty()) {
            acts.push(Act::Delete(picked.iter().cloned().collect()));
        }
        if near.is_some() && item(ui, &tr("desk.map.menu_new"), true) {
            acts.push(Act::Create);
        }
    }
}

fn point_page(
    ui: &mut Ui,
    m: &Mark,
    may: bool,
    privacy: bool,
    info: &HudInfo,
    acts: &mut Vec<Act>,
) {
    let [x, y, z] = m.pos;
    let dx = x as f64 + 0.5 - info.pos.x;
    let dz = z as f64 + 0.5 - info.pos.z;
    let far = mw_ui::privacy::mask_text(privacy, format!("{:.0} m", dx.hypot(dz)));
    title(ui, &m.name, &far);
    let label = if may {
        "desk.map.menu_tp"
    } else {
        "desk.map.menu_tp_locked"
    };
    if item(ui, &tr(label), may) {
        acts.push(Act::Teleport(feet(m.pos)));
    }
    if item(ui, &tr("desk.map.menu_rename"), true) {
        acts.push(Act::Show(Page::Rename {
            name: m.name.clone(),
            text: m.name.clone(),
        }));
    }
    if item(ui, &tr("desk.map.menu_color"), true) {
        acts.push(Act::Show(Page::Color(m.name.clone())));
    }
    let key = if m.enabled {
        "desk.map.menu_hide"
    } else {
        "desk.map.menu_show"
    };
    if item(ui, &tr(key), true) {
        acts.push(Act::Enable(m.name.clone(), !m.enabled));
    }
    let scope_key = if m.global {
        "desk.map.menu_set_local"
    } else {
        "desk.map.menu_set_global"
    };
    if item(ui, &tr(scope_key), true) {
        acts.push(Act::Global(m.name.clone(), !m.global));
    }
    let coords = format!(
        "{} {}",
        tr("desk.map.menu_copy"),
        mw_ui::privacy::mask_xyz_space(privacy, x, y, z)
    );
    if item(ui, &coords, true) {
        acts.push(Act::Copy(m.pos));
    }
    if item(ui, &tr("desk.map.menu_delete"), true) {
        acts.push(Act::Delete(vec![m.name.clone()]));
    }
    if item(ui, &tr("desk.map.menu_list_back"), true) {
        acts.push(Act::Show(Page::List {
            near: None,
            picked: BTreeSet::new(),
        }));
    }
}
