//! 随身探索仪表与望远镜圆形镜框绘制（指南针 / 追溯指南针 / 昼夜时钟 / 编号地图摘要卡）。

use super::hud::HudInfo;
use super::theme_bridge::HudPalette;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_map::{clock_phase, needle_angle_rad};
use mw_ui::i18n::{tr, tr_args};
use mw_world::Coord;

/// 手持探索仪表的只读 HUD 快照。
#[derive(Clone, Debug, PartialEq)]
pub enum HeldInstrument {
    /// 指南针：指向世界出生点或已绑定的磁石坐标；跨维度时为 `None`（指针旋转）。
    Compass {
        target: Option<(Coord, Coord)>,
        bound: bool,
    },
    /// 追溯指南针：指向最近一次死亡坐标；尚无记录或跨维度时为 `None`（指针旋转）。
    RecoveryCompass { target: Option<(Coord, Coord)> },
    /// 昼夜时钟：根据昼夜相位绘制太阳/月亮与指针。
    Clock,
    /// 手持编号地图卡：显示编号、缩放档位与锁定标志。
    MapCard { id: u64, scale: u8, locked: bool },
}

/// 传给 HUD 绘制的探索仪表视图状态。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InstrumentView {
    /// 望远镜开镜平滑强度（0 未开镜，1 完全拉近）。
    pub spyglass_zoom: f32,
    /// 当前昼夜分数（0 午夜，0.25 日出，0.5 正午，0.75 日落）。
    pub day_fraction: f32,
    /// 当前主手正在显示的随身探索仪表。
    pub held: Option<HeldInstrument>,
}

/// 在屏幕中央绘制望远镜圆形镜框遮罩，透明度随平滑变焦比例过渡。
pub fn draw_spyglass_mask(p: &Painter, screen: Rect, zoom: f32) {
    let alpha = (zoom.clamp(0.0, 1.0) * 238.0) as u8;
    if alpha < 4 {
        return;
    }
    let center = screen.center();
    let radius = (screen.height().min(screen.width()) * 0.42).max(96.0);
    let dark = Color32::from_rgba_unmultiplied(8, 10, 14, alpha);
    // 用四条外缘矩形围成近似圆形的镜框暗角，并以粗圆环覆盖四角衔接处。
    let pad = screen.width().max(screen.height());
    p.rect_filled(
        Rect::from_min_max(screen.min, Pos2::new(screen.right(), center.y - radius)),
        0.0,
        dark,
    );
    p.rect_filled(
        Rect::from_min_max(Pos2::new(screen.left(), center.y + radius), screen.max),
        0.0,
        dark,
    );
    p.rect_filled(
        Rect::from_min_max(
            Pos2::new(screen.left(), center.y - radius),
            Pos2::new(center.x - radius, center.y + radius),
        ),
        0.0,
        dark,
    );
    p.rect_filled(
        Rect::from_min_max(
            Pos2::new(center.x + radius, center.y - radius),
            Pos2::new(screen.right(), center.y + radius),
        ),
        0.0,
        dark,
    );
    let ring_w = pad * 0.35;
    p.circle_stroke(center, radius + ring_w * 0.5, Stroke::new(ring_w, dark));
    let rim = Color32::from_rgba_unmultiplied(198, 160, 88, (zoom * 220.0) as u8);
    p.circle_stroke(center, radius, Stroke::new(3.0, rim));
    let hair = Color32::from_rgba_unmultiplied(235, 240, 248, (zoom * 140.0) as u8);
    let gap = 6.0;
    let len = 18.0;
    p.line_segment(
        [
            Pos2::new(center.x - len, center.y),
            Pos2::new(center.x - gap, center.y),
        ],
        Stroke::new(1.0, hair),
    );
    p.line_segment(
        [
            Pos2::new(center.x + gap, center.y),
            Pos2::new(center.x + len, center.y),
        ],
        Stroke::new(1.0, hair),
    );
    p.line_segment(
        [
            Pos2::new(center.x, center.y - len),
            Pos2::new(center.x, center.y - gap),
        ],
        Stroke::new(1.0, hair),
    );
    p.line_segment(
        [
            Pos2::new(center.x, center.y + gap),
            Pos2::new(center.x, center.y + len),
        ],
        Stroke::new(1.0, hair),
    );
}

/// 统一绘制望远镜镜框遮罩与手持探索仪表。
pub fn draw_instruments(
    p: &Painter,
    stage: &mut Stage,
    pal: &HudPalette,
    screen: Rect,
    info: &HudInfo,
) {
    if info.instruments.spyglass_zoom > 0.01 {
        draw_spyglass_mask(p, screen, info.instruments.spyglass_zoom);
    }
    let Some(held) = info.instruments.held.as_ref() else {
        return;
    };
    let size = match held {
        HeldInstrument::MapCard { .. } => egui::vec2(128.0, 48.0),
        _ => egui::vec2(76.0, 88.0),
    };
    let min = Pos2::new(
        screen.right() - 16.0 - size.x,
        screen.bottom() - 88.0 - size.y,
    );
    let want = super::stage::to_layout(Rect::from_min_size(min, size));
    let placed = super::stage::from_layout(stage.place("instrument", Layer::Hud, want, Shift::Up));
    p.rect_filled(placed, 6.0, pal.surface_hud);
    p.rect_stroke(
        placed,
        6.0,
        Stroke::new(1.0, pal.border_default),
        StrokeKind::Inside,
    );
    match held {
        HeldInstrument::Compass { target, bound } => {
            let color = if *bound {
                Color32::from_rgb(90, 210, 240)
            } else {
                Color32::from_rgb(220, 74, 74)
            };
            let label = tr(if *bound {
                "desk.instrument.lodestone"
            } else {
                "desk.instrument.spawn"
            });
            draw_compass_dial(p, placed, info, *target, color, &label);
        }
        HeldInstrument::RecoveryCompass { target } => {
            let label = tr("desk.instrument.recovery");
            draw_compass_dial(
                p,
                placed,
                info,
                *target,
                Color32::from_rgb(80, 224, 216),
                &label,
            );
        }
        HeldInstrument::Clock => draw_clock_dial(p, placed, info.instruments.day_fraction),
        HeldInstrument::MapCard { id, scale, locked } => {
            let text = tr_args(
                "desk.instrument.map_title",
                &[
                    ("id", &id.to_string()),
                    ("scale", &(1_u32 << scale.min(&4)).to_string()),
                ],
            );
            p.text(
                Pos2::new(placed.left() + 10.0, placed.top() + 14.0),
                Align2::LEFT_CENTER,
                text,
                FontId::proportional(12.5),
                pal.text_primary,
            );
            let sub = tr(if *locked {
                "desk.instrument.locked"
            } else {
                "desk.instrument.dynamic"
            });
            let c = if *locked {
                Color32::from_rgb(235, 178, 72)
            } else {
                Color32::from_rgb(104, 206, 130)
            };
            p.text(
                Pos2::new(placed.left() + 10.0, placed.top() + 33.0),
                Align2::LEFT_CENTER,
                sub,
                FontId::proportional(11.0),
                c,
            );
        }
    }
}

fn draw_compass_dial(
    p: &Painter,
    rect: Rect,
    info: &HudInfo,
    target: Option<(Coord, Coord)>,
    needle_color: Color32,
    label: &str,
) {
    let center = Pos2::new(rect.center().x, rect.top() + 34.0);
    let r = 24.0;
    p.circle_filled(center, r, Color32::from_rgb(24, 28, 34));
    p.circle_stroke(
        center,
        r,
        Stroke::new(1.5, Color32::from_rgb(156, 166, 180)),
    );
    let angle = needle_angle_rad(
        info.pos.x.floor() as Coord,
        info.pos.z.floor() as Coord,
        info.yaw,
        target,
        info.phase_sec,
    );
    let tip = Pos2::new(
        center.x + angle.sin() * (r - 5.0),
        center.y - angle.cos() * (r - 5.0),
    );
    let tail = Pos2::new(center.x - angle.sin() * 8.0, center.y + angle.cos() * 8.0);
    p.line_segment(
        [tail, center],
        Stroke::new(2.0, Color32::from_rgb(120, 128, 138)),
    );
    p.line_segment([center, tip], Stroke::new(2.5, needle_color));
    p.circle_filled(center, 2.5, Color32::WHITE);
    p.text(
        Pos2::new(rect.center().x, rect.bottom() - 12.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.0),
        Color32::from_rgb(220, 224, 232),
    );
}

fn draw_clock_dial(p: &Painter, rect: Rect, day_fraction: f32) {
    let phase = clock_phase(day_fraction);
    let center = Pos2::new(rect.center().x, rect.top() + 34.0);
    let r = 24.0;
    let sky = if phase.is_day {
        Color32::from_rgb(76, 132, 198)
    } else {
        Color32::from_rgb(22, 28, 52)
    };
    p.circle_filled(center, r, sky);
    p.circle_stroke(center, r, Stroke::new(1.8, Color32::from_rgb(212, 178, 92)));
    let orb = Pos2::new(
        center.x + phase.angle_rad.sin() * (r - 8.0),
        center.y - phase.angle_rad.cos() * (r - 8.0),
    );
    let orb_color = if phase.is_day {
        Color32::from_rgb(250, 224, 96)
    } else {
        Color32::from_rgb(214, 222, 240)
    };
    p.circle_filled(orb, 5.0, orb_color);
    let total_min = (phase.day_fraction * 24.0 * 60.0) as u32 % (24 * 60);
    let text = format!("{:02}:{:02}", total_min / 60, total_min % 60);
    p.text(
        Pos2::new(rect.center().x, rect.bottom() - 12.0),
        Align2::CENTER_CENTER,
        text,
        FontId::monospace(11.0),
        Color32::from_rgb(228, 224, 212),
    );
}
