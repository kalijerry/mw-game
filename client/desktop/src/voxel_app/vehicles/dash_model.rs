//! 将 `mw_play::Dash` 映射为 `mw_ui::vehicle_hud::VehicleHudModel`（只读遥测与优雅降级）。
use super::super::Play;
use mw_play::{Craft, Dash, DashHint};
use mw_ui::i18n::tr;
use mw_ui::keybinds::pad_adapter::InputPromptMode;
use mw_ui::vehicle_hud::{
    DockLights, VehicleHudLabels, VehicleHudModel, VehicleKeyPrompt, VehicleMode,
    VehicleTakeoffHint, VehicleTelemetryInput,
};
use mw_ui::Action;

/// 海平面参考空气密度（与决策 0013 基准一致）。
const RHO_SEA_LEVEL: f32 = 0.026;
/// 轻微破损阈值（用于车体受损告警芯片）。
const DAMAGE_FLOOD_EPS: f32 = 0.05;

pub(super) fn localized_labels() -> VehicleHudLabels {
    VehicleHudLabels {
        speed_unit: tr("desk.vhud.unit_speed"),
        alt_label: tr("desk.vhud.alt"),
        power_label: tr("desk.vhud.power"),
        heat_label: tr("desk.vhud.heat"),
        buoy_label: tr("desk.vhud.buoy"),
        flood_label: tr("desk.vhud.flood"),
        draft_label: tr("desk.vhud.draft"),
        freeboard_label: tr("desk.vhud.freeboard"),
        aoa_label: tr("desk.vhud.aoa"),
        stall_warn: tr("desk.dash.warn_stall"),
        capsize_warn: tr("desk.vhud.capsize_short"),
        hull_warn: tr("desk.vhud.hull_warn"),
        pull_up: tr("desk.vhud.pull_up"),
        accelerate: tr("desk.vhud.accelerate"),
        dock_loads: tr("desk.vhud.dock_ld"),
        dock_unloads: tr("desk.vhud.dock_ul"),
        dock_fills: tr("desk.vhud.dock_fl"),
        dock_drains: tr("desk.vhud.dock_dr"),
        dock_power: tr("desk.vhud.dock_pw"),
        traction_ok: tr("desk.vhud.traction"),
        brake_idle: tr("desk.vhud.brake_idle"),
        wet_label: tr("desk.vhud.wet"),
        centers_title: "F3+M".into(),
    }
}

/// 纯函数转换（便于无 GPU 单测验证降级与四模映射）。
pub(in crate::voxel_app) fn build_vehicle_hud(
    dash: &Dash,
    key_prompts: Vec<VehicleKeyPrompt>,
    show_key_prompts: bool,
    input_mode: InputPromptMode,
    centers_on: bool,
    reduced_motion: bool,
    phase_sec: f32,
) -> VehicleHudModel {
    let mode = match dash.craft {
        Craft::Car => VehicleMode::Car,
        Craft::Boat => VehicleMode::Boat,
        Craft::Lifter => VehicleMode::Lifter,
        Craft::Plane => VehicleMode::Plane,
    };
    let takeoff = dash.hint.map(|h| match h {
        DashHint::PullUp => VehicleTakeoffHint {
            pull_up: true,
            need_speed: 0.0,
        },
        DashHint::Faster(need_speed) => VehicleTakeoffHint {
            pull_up: false,
            need_speed,
        },
    });
    let dock = DockLights {
        loads: dash.gauge.loads,
        unloads: dash.gauge.unloads,
        fills: dash.gauge.fills,
        drains: dash.gauge.drains,
        power: dash.gauge.plugged,
    };
    let mut tel = VehicleTelemetryInput::default();
    if let Some(t) = &dash.telemetry {
        tel.ias = Some(t.ias);
        tel.tas = Some(t.tas);
        tel.aoa_deg = Some(t.aoa_deg);
        tel.rho_pct = Some((t.rho_air / RHO_SEA_LEVEL * 100.0).clamp(0.0, 999.0));
        tel.altitude = Some(t.altitude);
        tel.static_margin = Some(t.static_margin);
        tel.draft = Some(t.draft);
        tel.freeboard = Some(t.freeboard);
        tel.displacement = Some(t.displacement);
        tel.flood_pct = Some(t.flood_pct);
        tel.gm_transverse = Some(t.gm_transverse);
        tel.heat = Some(t.heat);
        tel.buoyant = Some(t.buoyant);
        tel.mass = Some(t.mass);
        tel.drag = Some(t.total_drag);
        tel.stall_warn = t.stall_warn;
        tel.capsize_warn = t.capsize_warn;
        tel.hull_damaged = t.flood_pct >= DAMAGE_FLOOD_EPS;
    }
    if let Some(att) = &dash.attitude {
        tel.pitch_deg = Some(att.pitch_deg);
        tel.roll_deg = Some(att.roll_deg);
        tel.heading_deg = Some(att.heading_deg);
        tel.climb_rate = Some(att.climb_rate);
    }
    VehicleHudModel {
        mode,
        speed: dash.speed,
        height: dash.height,
        power_pct: dash.gauge.power,
        takeoff,
        dock,
        tel,
        key_prompts,
        show_key_prompts,
        input_mode,
        centers_on,
        reduced_motion,
        phase_sec,
        labels: localized_labels(),
    }
}

impl Play {
    /// 组装当前帧驾驶舱平视 HUD 视图模型；未驾驶载具时返回 `None`（零绘制、零占位）。
    pub(in crate::voxel_app) fn vehicle_hud_model(&self) -> Option<VehicleHudModel> {
        let dash = self.game.vehicle_dash()?;
        let settings = &self.vui.ui.ui.settings;
        let mode = self.pad.prompt_mode();
        let key = |a| mode.action_label(a, &settings.keys, &settings.pad_binds);
        let (up, down) = match dash.craft {
            Craft::Car | Craft::Boat => ("desk.dash.brake", None),
            Craft::Lifter => ("desk.dash.up", Some("desk.dash.down")),
            Craft::Plane => ("desk.dash.nose_up", Some("desk.dash.nose_down")),
        };
        let mut prompts = vec![
            VehicleKeyPrompt {
                key: format!("{}/{}", key(Action::Forward), key(Action::Back)),
                label: tr("desk.dash.go"),
            },
            VehicleKeyPrompt {
                key: format!("{}/{}", key(Action::Left), key(Action::Right)),
                label: tr("desk.dash.turn"),
            },
            VehicleKeyPrompt {
                key: key(Action::Jump),
                label: tr(up),
            },
        ];
        if let Some(d) = down {
            prompts.push(VehicleKeyPrompt {
                key: key(Action::Sprint),
                label: tr(d),
            });
        }
        prompts.push(VehicleKeyPrompt {
            key: key(Action::Sneak),
            label: tr("desk.dash.leave"),
        });
        Some(build_vehicle_hud(
            &dash,
            prompts,
            !self.touch.seen(),
            mode,
            self.overlay.show_centers,
            settings.accessibility.reduced_motion,
            self.start.elapsed().as_secs_f32(),
        ))
    }
}
