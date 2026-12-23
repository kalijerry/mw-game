//! 载具触屏驾驶模式：为 `Car`/`Boat`/`Lifter`/`Plane` 提供左侧油门滑块+转向键、
//! 右侧刹车或俯仰/升降键与清晰离座键，热区全部 `>= 44×44pt`，与载具平视 HUD 无重叠。

use crate::overlay::theme_bridge::{paint_hud_panel, semibold_font, HudPalette};
use egui::{pos2, vec2, Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};
use glam::Vec2;
use mw_play::Craft;
use mw_ui::i18n::tr;

/// 载具触屏按键标准边长（满足 ADR-0010 `>= 44pt`）。
pub(super) const VEH_BTN: f32 = 48.0;
/// 油门滑块宽度（`>= 44pt`）。
const THROTTLE_W: f32 = 44.0;
/// 油门滑块高度。
const THROTTLE_H: f32 = 128.0;

/// 载具触屏按键标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VehicleBtn {
    SteerLeft,
    SteerRight,
    /// `Car`/`Boat` 为刹车，`Lifter` 为上升，`Plane` 为抬头。
    Primary,
    /// `Lifter` 为下降，`Plane` 为压头（陆/船模式隐藏）。
    Secondary,
    /// 清晰离座钮（触发潜行下车）。
    Dismount,
}

/// 载具触屏驾驶状态。
#[derive(Clone, Debug, Default)]
pub(super) struct VehicleTouch {
    /// 正在拖动油门滑块的手指：`(finger_id, throttle -1..=1)`。
    throttle_finger: Option<(u64, f32)>,
    /// 锁定/拖动中的油门输出（松手归零防止误撞）。
    pub(super) throttle: f32,
}

/// 左侧纵向油门滑块矩形。
pub(super) fn throttle_rect(size: Vec2) -> Rect {
    let bottom = (size.y - 68.0).max(150.0);
    let top = (bottom - THROTTLE_H).max(60.0);
    Rect::from_min_max(pos2(14.0, top), pos2(14.0 + THROTTLE_W, bottom))
}

/// 返回指定载具模式下可见的驾驶按键与对应屏幕矩形（全部 `>= 48×48pt`）。
pub(super) fn vehicle_buttons(craft: Craft, size: Vec2) -> Vec<(VehicleBtn, Rect)> {
    let y_bot = size.y - 82.0;
    let y_mid = size.y - 138.0;
    let btn = |cx: f32, cy: f32| Rect::from_center_size(pos2(cx, cy), vec2(VEH_BTN, VEH_BTN));
    let mut out = vec![
        (VehicleBtn::SteerLeft, btn(90.0, y_bot)),
        (VehicleBtn::SteerRight, btn(146.0, y_bot)),
        (VehicleBtn::Primary, btn(size.x - 34.0, y_bot)),
        (VehicleBtn::Dismount, btn(size.x - 90.0, y_bot)),
    ];
    if matches!(craft, Craft::Lifter | Craft::Plane) {
        out.push((VehicleBtn::Secondary, btn(size.x - 34.0, y_mid)));
    }
    out
}

impl VehicleTouch {
    pub(super) fn clear(&mut self) {
        self.throttle_finger = None;
        self.throttle = 0.0;
    }

    pub(super) fn begin_throttle(&mut self, id: u64, at: Vec2, size: Vec2) -> bool {
        let r = throttle_rect(size);
        if !r.contains(pos2(at.x, at.y)) {
            return false;
        }
        let val = throttle_value(r, at.y);
        self.throttle_finger = Some((id, val));
        self.throttle = val;
        true
    }

    pub(super) fn move_throttle(&mut self, id: u64, at: Vec2, size: Vec2) -> bool {
        if self.throttle_finger.is_some_and(|(fid, _)| fid == id) {
            let val = throttle_value(throttle_rect(size), at.y);
            self.throttle_finger = Some((id, val));
            self.throttle = val;
            return true;
        }
        false
    }

    pub(super) fn end_throttle(&mut self, id: u64) -> bool {
        if self.throttle_finger.is_some_and(|(fid, _)| fid == id) {
            self.clear();
            return true;
        }
        false
    }

    pub(super) fn active_throttle(&self) -> bool {
        self.throttle_finger.is_some()
    }
}

fn throttle_value(r: Rect, y: f32) -> f32 {
    let norm = ((r.center().y - y) / (r.height() * 0.5)).clamp(-1.0, 1.0);
    if norm.abs() < 0.08 {
        0.0
    } else {
        norm
    }
}

/// 绘制载具触屏驾驶控件（油门滑轨、转向键、模式专用键与离座键）。
pub(super) fn draw_vehicle_touch(
    painter: &Painter,
    size: Vec2,
    pal: &HudPalette,
    craft: Craft,
    vt: &VehicleTouch,
    pressed: &dyn Fn(VehicleBtn) -> bool,
) {
    // 左侧纵向油门滑块。
    let tr_rect = throttle_rect(size);
    let accent = if vt.active_throttle() {
        Some(pal.accent)
    } else {
        None
    };
    paint_hud_panel(painter, tr_rect, pal, 10.0, accent);
    let mid_y = tr_rect.center().y;
    painter.line_segment(
        [
            pos2(tr_rect.left() + 6.0, mid_y),
            pos2(tr_rect.right() - 6.0, mid_y),
        ],
        Stroke::new(1.0, pal.border_subtle),
    );
    let knob_y = mid_y - vt.throttle * (tr_rect.height() * 0.40);
    let knob = Rect::from_center_size(
        pos2(tr_rect.center().x, knob_y),
        vec2(tr_rect.width() - 10.0, 16.0),
    );
    painter.rect_filled(
        knob,
        6.0,
        if vt.active_throttle() {
            pal.accent
        } else {
            pal.surface_elevated
        },
    );
    painter.rect_stroke(
        knob,
        6.0,
        Stroke::new(
            1.5,
            if vt.active_throttle() {
                pal.text_primary
            } else {
                pal.border_focus
            },
        ),
        StrokeKind::Inside,
    );
    painter.text(
        pos2(tr_rect.center().x, tr_rect.top() + 8.0),
        Align2::CENTER_TOP,
        "+",
        semibold_font(painter.ctx(), 11.0),
        pal.text_secondary,
    );
    painter.text(
        pos2(tr_rect.center().x, tr_rect.bottom() - 8.0),
        Align2::CENTER_BOTTOM,
        "-",
        semibold_font(painter.ctx(), 11.0),
        pal.text_secondary,
    );

    // 转向 / 刹车或俯仰升降 / 离座胶囊按键。
    for (btn, rect) in vehicle_buttons(craft, size) {
        let on = pressed(btn);
        let danger = btn == VehicleBtn::Dismount;
        draw_vehicle_capsule(painter, rect, pal, on, danger, btn, craft);
    }
}

fn draw_vehicle_capsule(
    painter: &Painter,
    rect: Rect,
    pal: &HudPalette,
    on: bool,
    danger: bool,
    btn: VehicleBtn,
    craft: Craft,
) {
    let fill = if on { pal.accent_dim } else { pal.surface_hud };
    let border = if on {
        pal.accent
    } else if danger {
        pal.danger
    } else {
        pal.border_default
    };
    painter.rect_filled(rect, 12.0, fill);
    let inner = rect.shrink(1.0);
    painter.line_segment(
        [
            inner.left_top() + vec2(6.0, 0.0),
            inner.right_top() - vec2(6.0, 0.0),
        ],
        Stroke::new(1.0, pal.border_highlight),
    );
    painter.rect_stroke(
        rect,
        12.0,
        Stroke::new(if on { 2.0 } else { 1.2 }, border),
        StrokeKind::Inside,
    );
    let fg: Color32 = if on {
        pal.text_primary
    } else if danger {
        pal.danger
    } else {
        pal.text_primary
    };
    let c = rect.center();
    let stroke = Stroke::new(2.0, fg);
    let seg = |pts: &[[f32; 2]]| {
        Shape::line(
            pts.iter()
                .map(|q| Pos2::new(c.x + q[0], c.y + q[1]))
                .collect(),
            stroke,
        )
    };
    match btn {
        VehicleBtn::SteerLeft => {
            painter.add(seg(&[[5.0, -7.0], [-5.0, 0.0], [5.0, 7.0]]));
        }
        VehicleBtn::SteerRight => {
            painter.add(seg(&[[-5.0, -7.0], [5.0, 0.0], [-5.0, 7.0]]));
        }
        VehicleBtn::Primary => {
            let label = match craft {
                Craft::Car | Craft::Boat => tr("desk.touch.brake"),
                Craft::Lifter => tr("desk.touch.up"),
                Craft::Plane => tr("desk.touch.pitch_up"),
            };
            painter.text(
                c,
                Align2::CENTER_CENTER,
                label,
                semibold_font(painter.ctx(), 11.5),
                fg,
            );
        }
        VehicleBtn::Secondary => {
            let label = match craft {
                Craft::Lifter => tr("desk.touch.down"),
                Craft::Plane => tr("desk.touch.pitch_down"),
                Craft::Car | Craft::Boat => String::new(),
            };
            painter.text(
                c,
                Align2::CENTER_CENTER,
                label,
                semibold_font(painter.ctx(), 11.5),
                fg,
            );
        }
        VehicleBtn::Dismount => {
            painter.text(
                c,
                Align2::CENTER_CENTER,
                tr("desk.touch.leave"),
                semibold_font(painter.ctx(), 11.5),
                fg,
            );
        }
    }
}
