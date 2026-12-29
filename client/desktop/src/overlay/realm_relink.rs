//! 门路重连器六厅选择窗口：接收服务端发来的 `realm_relink_ui:` 私有通知并弹窗，
//! 玩家点击已解封矿厅或返回出发点时只把意图交给服务端裁决。

use super::theme_bridge::{mono_font, semibold_font, HudPalette};
use super::Overlay;
use egui::{Align2, Area, FontId, Id, Order, Rect, Stroke};
use mw_world::Coord;
use std::cell::{Cell, RefCell};

/// 服务端通知打开选厅窗口的协议前缀。
pub const PREFIX: &str = "realm_relink_ui:";

/// 单座矿厅的只读展示项。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HallRow {
    pub num: u8,
    pub done: bool,
    pub available: bool,
    pub pos: [Coord; 3],
    pub title: String,
}

/// 解析后的门路重连器选厅窗口数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuData {
    pub cooldown_secs: u64,
    pub has_back: bool,
    pub halls: Vec<HallRow>,
}

/// 窗口内触发的瞬时动作（绘制只借用 `&Overlay`，帧末统一发出）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Go(u8),
    Return,
    Close,
}

/// 门路重连器选厅弹窗状态。
#[derive(Default)]
pub struct RealmRelinkState {
    open: RefCell<Option<MenuData>>,
    acts: RefCell<Vec<Act>>,
    rect: Cell<Option<Rect>>,
}

impl RealmRelinkState {
    pub fn is_open(&self) -> bool {
        self.open.borrow().is_some()
    }

    pub fn close(&self) {
        self.rect.set(None);
        self.acts.borrow_mut().clear();
        *self.open.borrow_mut() = None;
    }

    pub fn take_acts(&self) -> Vec<Act> {
        std::mem::take(&mut *self.acts.borrow_mut())
    }
}

/// 解析 `realm_relink_ui:<cooldown_secs>:<has_back>:<h1;...;h6>`。
pub fn parse(text: &str) -> Option<MenuData> {
    let rest = text.trim().strip_prefix(PREFIX)?;
    let (cd_raw, rest) = rest.split_once(':')?;
    let (back_raw, halls_raw) = rest.split_once(':')?;
    let cooldown_secs = cd_raw.parse::<u64>().ok()?;
    let has_back = match back_raw {
        "0" => false,
        "1" => true,
        _ => return None,
    };
    let mut halls = Vec::new();
    for entry in halls_raw.split(';').filter(|s| !s.is_empty()) {
        let mut fields = entry.splitn(7, '|');
        let num = fields.next()?.parse::<u8>().ok()?;
        if !(1..=6).contains(&num) {
            return None;
        }
        let done = match fields.next()? {
            "0" => false,
            "1" => true,
            _ => return None,
        };
        let available = match fields.next()? {
            "0" => false,
            "1" => true,
            _ => return None,
        };
        let x = fields.next()?.parse::<Coord>().ok()?;
        let y = fields.next()?.parse::<Coord>().ok()?;
        let z = fields.next()?.parse::<Coord>().ok()?;
        let title = fields.next()?.to_owned();
        if title.is_empty() {
            return None;
        }
        halls.push(HallRow {
            num,
            done,
            available,
            pos: [x, y, z],
            title,
        });
    }
    if halls.len() != 6 {
        return None;
    }
    Some(MenuData {
        cooldown_secs,
        has_back,
        halls,
    })
}

impl Overlay {
    /// 识别并消费 `realm_relink_ui:` 私有协议通知，打开六厅选择窗口。
    pub fn handle_realm_relink_notice(&mut self, text: &str) -> bool {
        let Some(data) = parse(text) else {
            return false;
        };
        self.close_map_menu();
        *self.realm_relink.open.borrow_mut() = Some(data);
        self.realm_relink.acts.borrow_mut().clear();
        true
    }

    pub fn close_realm_relink(&mut self) -> bool {
        let was_open = self.realm_relink.is_open();
        self.realm_relink.close();
        was_open
    }

    pub(super) fn draw_popups(&self, ctx: &egui::Context, pal: &HudPalette, pos: (f64, f64)) {
        self.draw_waypoint_create(ctx, pal);
        self.draw_waypoint_list(ctx, pal, pos);
        self.draw_realm_relink(ctx, pal);
    }

    pub(super) fn draw_realm_relink(&self, ctx: &egui::Context, pal: &HudPalette) {
        let Some(data) = self.realm_relink.open.borrow().clone() else {
            return;
        };
        let screen = ctx.content_rect();
        let width = 460.0_f32.min((screen.width() - 32.0).max(280.0));
        let mut acts = Vec::new();
        let area = Area::new(Id::new("mw-realm-relink"))
            .order(Order::Tooltip)
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(pal.surface_elevated)
                    .stroke(Stroke::new(1.5, pal.accent))
                    .corner_radius(pal.r2)
                    .inner_margin(14.0)
                    .show(ui, |ui| {
                        ui.set_width(width - 28.0);
                        ui.spacing_mut().item_spacing.y = 8.0;
                        ui.label(
                            egui::RichText::new("门路重连器 · 选择矿厅")
                                .font(semibold_font(ui.ctx(), 15.0))
                                .color(pal.text_primary),
                        );
                        let (hint, color) = if data.cooldown_secs > 0 {
                            (
                                format!("冷却中，还剩 {} 秒后可传送。", data.cooldown_secs),
                                pal.danger,
                            )
                        } else if !data.halls.iter().any(|h| h.done && h.available) {
                            (
                                "暂无可传送矿厅，请先前往对应矿厅完成试炼交付。".to_owned(),
                                pal.text_secondary,
                            )
                        } else {
                            (
                                "点击已解封矿厅传送至走廊中央；潜行右键直接返回出发点。".to_owned(),
                                pal.text_secondary,
                            )
                        };
                        ui.label(
                            egui::RichText::new(hint)
                                .font(FontId::proportional(12.0))
                                .color(color),
                        );
                        ui.separator();
                        for hall in &data.halls {
                            draw_hall_row(ui, pal, hall, data.cooldown_secs == 0, &mut acts);
                        }
                        ui.separator();
                        ui.horizontal(|ui| {
                            if data.has_back {
                                let can_back = data.cooldown_secs == 0;
                                let btn = ui.add_enabled(can_back, egui::Button::new("返回出发点"));
                                if btn.clicked() {
                                    acts.push(Act::Return);
                                }
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("关闭").clicked() {
                                        acts.push(Act::Close);
                                    }
                                },
                            );
                        });
                    });
            });
        self.realm_relink.rect.set(Some(area.response.rect));
        self.realm_relink.acts.borrow_mut().append(&mut acts);
    }
}

fn draw_hall_row(
    ui: &mut egui::Ui,
    pal: &HudPalette,
    hall: &HallRow,
    ready: bool,
    acts: &mut Vec<Act>,
) {
    let [x, y, z] = hall.pos;
    let (status, status_color, tip) = if !hall.available {
        ("无祭坛", pal.text_disabled, "未检测到该厅祭坛")
    } else if hall.done {
        ("已解封", pal.accent, "传送到走廊中央")
    } else {
        ("未解封", pal.text_disabled, "请先到该厅完成试炼交付")
    };
    let can_go = hall.done && hall.available && ready;
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!("{}. {}", hall.num, hall.title))
                .font(FontId::proportional(13.0))
                .color(if hall.done && hall.available {
                    pal.text_primary
                } else {
                    pal.text_disabled
                }),
        );
        ui.label(
            egui::RichText::new(format!("({x},{y},{z})"))
                .font(mono_font(11.5))
                .color(pal.text_secondary),
        );
        ui.label(
            egui::RichText::new(status)
                .font(FontId::proportional(11.5))
                .color(status_color),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let btn = ui
                .add_enabled(can_go, egui::Button::new("传送"))
                .on_hover_text(if ready {
                    tip
                } else {
                    "冷却中，请稍后再试"
                });
            if btn.clicked() {
                acts.push(Act::Go(hall.num));
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_payload_and_rejects_malformed() {
        let msg = "realm_relink_ui:12:1:1|1|1|776|25|8|赤砂厅试炼;2|0|1|792|25|8|霜脉厅试炼;3|0|1|808|25|8|青岚厅试炼;4|0|1|824|25|8|雷纹厅试炼;5|0|1|840|25|8|暮辉厅试炼;6|0|0|856|25|8|星髓厅试炼";
        let data = parse(msg).expect("valid payload");
        assert_eq!(data.cooldown_secs, 12);
        assert!(data.has_back);
        assert_eq!(data.halls.len(), 6);
        assert!(data.halls[0].done && data.halls[0].available);
        assert!(!data.halls[1].done && data.halls[1].available);
        assert!(!data.halls[5].available);
        assert_eq!(data.halls[0].pos, [776, 25, 8]);
        assert!(parse("plain text").is_none());
        assert!(parse("realm_relink_ui:bad:0:1|1|1|776|25|8|a").is_none());
        assert!(parse("realm_relink_ui:0:2:1|1|1|776|25|8|a").is_none());
        assert!(parse("realm_relink_ui:0:0:1|1|1|776|25|8|a").is_none());
    }

    #[test]
    fn handle_notice_opens_and_closes_modal() {
        let mut o = Overlay::new(None);
        let msg = "realm_relink_ui:0:0:1|1|1|776|25|8|赤砂厅;2|0|1|792|25|8|霜脉厅;3|0|1|808|25|8|青岚厅;4|0|1|824|25|8|雷纹厅;5|0|1|840|25|8|暮辉厅;6|0|1|856|25|8|星髓厅";
        assert!(!o.handle_realm_relink_notice("hello"));
        assert!(!o.realm_relink.is_open());
        assert!(o.handle_realm_relink_notice(msg));
        assert!(o.realm_relink.is_open());
        assert!(o.captures());
        assert!(o.close_realm_relink());
        assert!(!o.realm_relink.is_open());
    }
}
