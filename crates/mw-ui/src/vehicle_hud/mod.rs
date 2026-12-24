//! 模块化四模载具驾驶舱平视 HUD：纯数据视图模型与 `DrawList` 矢量图元布局。
//!
//! 极低遮挡的舱内平视设计：细线标尺 + `surface.hud` 半透明微胶囊，不压准星与前方航道；
//! 可选物理遥测字段全部以 `Option` 优雅降级，未驾驶载具时宿主不调用、零占位。

mod boat;
mod car;
mod core;
mod lifter;
mod plane;
#[cfg(test)]
mod tests;

pub use core::center_chip_rect;

use crate::anim::AlertPulse;
use crate::draw::{Color, DrawList, Rect};
use crate::keybinds::pad_adapter::InputPromptMode;
use crate::measure::TextMeasure;
use crate::skin::Look;
use crate::tokens::Radius;

/// 五大物理中心 3D 叠加层图例（颜色与桌面端 `debug_marks.rs` 一一对应）。
pub const CENTER_LEGEND: [(&str, u32); 5] = [
    ("CoM", 0xffd23c),
    ("CoL", 0x38d8ff),
    ("CoT", 0xff7a28),
    ("CoB", 0x3ce682),
    ("CoD", 0xe058ff),
];

/// 载具四模仪表类型。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VehicleMode {
    Car,
    #[default]
    Boat,
    Lifter,
    Plane,
}

/// 五枚对接装卸微指示灯状态（仅在任一灯点亮时渲染）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DockLights {
    pub loads: bool,
    pub unloads: bool,
    pub fills: bool,
    pub drains: bool,
    pub power: bool,
}

impl DockLights {
    /// 是否有任一对接口正在工作中。
    pub fn any(self) -> bool {
        self.loads || self.unloads || self.fills || self.drains || self.power
    }
}

/// 固定翼飞机地面起飞阶段动态引导。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VehicleTakeoffHint {
    pub pull_up: bool,
    pub need_speed: f32,
}

/// 可选物理遥测与姿态输入（缺失时对应仪表位自动隐藏或降级为基本速度/高度）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VehicleTelemetryInput {
    pub ias: Option<f32>,
    pub tas: Option<f32>,
    pub aoa_deg: Option<f32>,
    pub rho_pct: Option<f32>,
    pub altitude: Option<f32>,
    pub static_margin: Option<f32>,
    pub draft: Option<f32>,
    pub freeboard: Option<f32>,
    pub displacement: Option<f32>,
    pub flood_pct: Option<f32>,
    pub gm_transverse: Option<f32>,
    pub heat: Option<f32>,
    pub buoyant: Option<f32>,
    pub mass: Option<f32>,
    pub drag: Option<f32>,
    pub pitch_deg: Option<f32>,
    pub roll_deg: Option<f32>,
    pub heading_deg: Option<f32>,
    pub climb_rate: Option<f32>,
    pub stall_warn: bool,
    pub capsize_warn: bool,
    pub hull_damaged: bool,
}

/// 底部精简键位提示单条数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VehicleKeyPrompt {
    pub key: String,
    pub label: String,
}

/// 完整驾驶舱平视 HUD 视图模型（纯只读数据）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleHudModel {
    pub mode: VehicleMode,
    pub speed: f32,
    pub height: Option<f32>,
    pub power_pct: Option<u8>,
    pub takeoff: Option<VehicleTakeoffHint>,
    pub dock: DockLights,
    pub tel: VehicleTelemetryInput,
    pub key_prompts: Vec<VehicleKeyPrompt>,
    pub show_key_prompts: bool,
    pub input_mode: InputPromptMode,
    pub centers_on: bool,
    pub reduced_motion: bool,
    pub phase_sec: f32,
    pub labels: VehicleHudLabels,
}

/// 已本地化的驾驶舱短标签集合（无硬编码界面文本）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VehicleHudLabels {
    pub speed_unit: String,
    pub alt_label: String,
    pub power_label: String,
    pub heat_label: String,
    pub buoy_label: String,
    pub flood_label: String,
    pub draft_label: String,
    pub freeboard_label: String,
    pub aoa_label: String,
    pub stall_warn: String,
    pub capsize_warn: String,
    pub hull_warn: String,
    pub pull_up: String,
    pub accelerate: String,
    pub dock_loads: String,
    pub dock_unloads: String,
    pub dock_fills: String,
    pub dock_drains: String,
    pub dock_power: String,
    pub traction_ok: String,
    pub brake_idle: String,
    pub wet_label: String,
    pub centers_title: String,
}

impl Default for VehicleHudLabels {
    fn default() -> Self {
        Self {
            speed_unit: "m/s".into(),
            alt_label: "ALT".into(),
            power_label: "PWR".into(),
            heat_label: "HEAT".into(),
            buoy_label: "BUOY".into(),
            flood_label: "FLD".into(),
            draft_label: "DRF".into(),
            freeboard_label: "FRB".into(),
            aoa_label: "AoA".into(),
            stall_warn: "STALL".into(),
            capsize_warn: "CAPSIZE".into(),
            hull_warn: "DAMAGE".into(),
            pull_up: "PULL UP".into(),
            accelerate: "ACCEL".into(),
            dock_loads: "LD".into(),
            dock_unloads: "UL".into(),
            dock_fills: "FL".into(),
            dock_drains: "DR".into(),
            dock_power: "PW".into(),
            traction_ok: "TRAC".into(),
            brake_idle: "HOLD".into(),
            wet_label: "WET".into(),
            centers_title: "F3+M".into(),
        }
    }
}

pub(super) fn radius_r1(look: Look) -> crate::draw::Corners {
    if look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    }
}

fn chip_with_skin(out: &mut DrawList, rect: Rect, accent: Option<Color>, skin_key: &'static str) {
    let t = *out.look.tokens();
    let r = radius_r1(out.look);
    out.skin(skin_key, rect, |out| {
        out.fill_rounded(rect, r, t.surface_hud);
        if out.look != Look::Classic {
            out.highlight_edge(rect, r, t.border_highlight);
        }
        out.frame_rounded(rect, r, accent.unwrap_or(t.border_default), 1.0);
    });
}

pub(super) fn hud_chip(out: &mut DrawList, rect: Rect, accent: Option<Color>) {
    chip_with_skin(out, rect, accent, "panel_hud");
}

pub(super) fn cockpit_chip(out: &mut DrawList, rect: Rect, accent: Option<Color>) {
    chip_with_skin(out, rect, accent, "panel_cockpit");
}

pub(super) fn draw_bar(out: &mut DrawList, rect: Rect, frac: f32, fg: Color, tick_at: Option<f32>) {
    let t = *out.look.tokens();
    let r = radius_r1(out.look);
    out.skin("bar_bg", rect, |out| {
        out.fill_rounded(rect, r, t.surface_recessed);
        out.frame_rounded(rect, r, t.border_subtle, 1.0);
    });
    let p = if frac.is_finite() {
        frac.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if p > 0.0 && rect.w > 2.0 && rect.h > 2.0 {
        let fill = Rect::new(rect.x + 1.0, rect.y + 1.0, (rect.w - 2.0) * p, rect.h - 2.0);
        out.fill_rounded(fill, r, fg);
    }
    if let Some(mark) = tick_at.filter(|v| (0.0..=1.0).contains(v)) {
        let x = rect.x + rect.w * mark;
        out.polyline(
            vec![[x, rect.y - 2.0], [x, rect.bottom() + 2.0]],
            t.text_primary,
            1.5,
            false,
        );
    }
}

pub(super) fn pulse_alpha(model: &VehicleHudModel, base: u8, min: u8) -> u8 {
    if model.reduced_motion {
        return base;
    }
    let mut pulse = AlertPulse::default();
    pulse.set_active(true);
    let _ = pulse.step(model.phase_sec.rem_euclid(1.2), false);
    let factor = pulse.alpha(false);
    let norm = ((factor - 0.45) / 0.55).clamp(0.0, 1.0);
    (min as f32 + (base as f32 - min as f32) * norm).round() as u8
}

/// 绘制完整四模驾驶舱平视 HUD，并返回各占用区块矩形（供 `Stage` 防撞核验）。
pub fn draw_vehicle_hud(
    out: &mut DrawList,
    screen: Rect,
    hotbar_top: f32,
    model: &VehicleHudModel,
    measure: &dyn TextMeasure,
) -> Vec<Rect> {
    if screen.w < 200.0 || screen.h < 140.0 {
        return Vec::new();
    }
    let mut rects = Vec::new();
    let mut y_cursor = (hotbar_top - 8.0).min(screen.bottom() - 12.0);

    if let Some(strip) = core::draw_key_strip(out, screen, y_cursor, model, measure) {
        y_cursor = strip.y - 6.0;
        rects.push(strip);
    }
    let sp = core::draw_speed_power(out, screen, y_cursor, model);
    y_cursor = sp.y - 6.0;
    rects.push(sp);
    if let Some(dock) = core::draw_dock_lights(out, screen, y_cursor, model) {
        y_cursor = dock.y - 6.0;
        rects.push(dock);
    }
    match model.mode {
        VehicleMode::Plane => rects.extend(plane::draw_plane(out, screen, y_cursor, model)),
        VehicleMode::Lifter => rects.extend(lifter::draw_lifter(out, screen, y_cursor, model)),
        VehicleMode::Boat => rects.extend(boat::draw_boat(out, screen, y_cursor, model)),
        VehicleMode::Car => rects.extend(car::draw_car(out, screen, y_cursor, model)),
    }
    rects.extend(core::draw_damage_and_centers(
        out, screen, hotbar_top, model,
    ));
    rects
}
