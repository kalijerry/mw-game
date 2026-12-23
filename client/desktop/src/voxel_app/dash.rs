//! 坐在载具上时屏幕下方的几行字：告警、起飞提示、遥测、速度和高度、按键提示。
use super::Play;
use crate::overlay::{DashLine, DashTone};
use mw_play::{Craft, Dash, DashHint, DashTelemetry, Gauge};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::Action;

/// 海平面参考空气密度（与决策 0013 基准一致，用于显示百分比）。
const RHO_SEA_LEVEL: f32 = 0.026;
/// 严重进水告警阈值（0..=1）。
const FLOOD_ALERT: f32 = 0.25;

/// 电动机电不够时的一行。
fn power_line(gauge: Gauge) -> Option<DashLine> {
    let text = match gauge.power? {
        0 => tr("desk.dash.no_power").to_owned(),
        share => tr_args("desk.dash.low_power", &[("share", &share.to_string())]),
    };
    Some(DashLine::with_tone(text, DashTone::Caution))
}

/// 对接上了的一行：在装货、卸货、加液、抽液还是通着电。
fn dock_line(gauge: Gauge) -> Option<DashLine> {
    let parts = [
        (gauge.loads, "desk.dash.dock_loads"),
        (gauge.unloads, "desk.dash.dock_unloads"),
        (gauge.fills, "desk.dash.dock_fills"),
        (gauge.drains, "desk.dash.dock_drains"),
        (gauge.plugged, "desk.dash.dock_power"),
    ];
    let lit: Vec<_> = parts.iter().filter(|p| p.0).map(|p| tr(p.1)).collect();
    let what = lit.join(" · ");
    (!lit.is_empty()).then(|| {
        DashLine::with_tone(
            tr_args("desk.dash.docked", &[("what", &what)]),
            DashTone::Normal,
        )
    })
}

/// 按载具类型生成紧凑物理告警行（失速、倾覆、严重进水）。
pub(super) fn warning_lines(craft: Craft, tel: &DashTelemetry) -> Vec<DashLine> {
    let mut out = Vec::new();
    if craft == Craft::Plane && tel.stall_warn {
        out.push(DashLine::with_tone(
            tr("desk.dash.warn_stall"),
            DashTone::Alert,
        ));
    }
    if craft == Craft::Boat {
        if tel.capsize_warn {
            out.push(DashLine::with_tone(
                tr_args(
                    "desk.dash.warn_capsize",
                    &[("gm", &format!("{:.2}", tel.gm_transverse))],
                ),
                DashTone::Alert,
            ));
        } else if tel.flood_pct >= FLOOD_ALERT {
            out.push(DashLine::with_tone(
                tr_args(
                    "desk.dash.warn_flood",
                    &[("pct", &format!("{:.0}", tel.flood_pct * 100.0))],
                ),
                DashTone::Caution,
            ));
        }
    }
    out
}

/// 按载具类型格式化单行紧凑遥测读数。
pub(super) fn telemetry_line(craft: Craft, tel: &DashTelemetry) -> DashLine {
    let rho_pct = (tel.rho_air / RHO_SEA_LEVEL * 100.0).clamp(0.0, 999.0);
    let text = match craft {
        Craft::Plane => tr_args(
            "desk.dash.tel_plane",
            &[
                ("ias", &format!("{:.1}", tel.ias)),
                ("tas", &format!("{:.1}", tel.tas)),
                ("aoa", &format!("{:.1}", tel.aoa_deg)),
                ("rho", &format!("{rho_pct:.0}")),
                ("alt", &format!("{:.0}", tel.altitude)),
                ("margin", &format!("{:+.2}", tel.static_margin)),
            ],
        ),
        Craft::Lifter => tr_args(
            "desk.dash.tel_lifter",
            &[
                ("alt", &format!("{:.0}", tel.altitude)),
                ("rho", &format!("{rho_pct:.0}")),
                ("heat", &format!("{:.0}", tel.heat * 100.0)),
                ("buoy", &format!("{:.2}", tel.buoyant)),
            ],
        ),
        Craft::Boat => tr_args(
            "desk.dash.tel_boat",
            &[
                ("draft", &format!("{:.2}", tel.draft)),
                ("freeboard", &format!("{:.2}", tel.freeboard)),
                ("disp", &format!("{:.0}", tel.displacement)),
                ("flood", &format!("{:.0}", tel.flood_pct * 100.0)),
                ("gm", &format!("{:.2}", tel.gm_transverse)),
            ],
        ),
        Craft::Car => {
            if tel.displacement > 0.1 {
                tr_args(
                    "desk.dash.tel_car_wet",
                    &[
                        ("mass", &format!("{:.1}", tel.mass)),
                        ("disp", &format!("{:.1}", tel.displacement)),
                        ("drag", &format!("{:.0}", tel.total_drag)),
                    ],
                )
            } else {
                tr_args(
                    "desk.dash.tel_car",
                    &[
                        ("mass", &format!("{:.1}", tel.mass)),
                        ("drag", &format!("{:.0}", tel.total_drag)),
                    ],
                )
            }
        }
    };
    DashLine::with_tone(text, DashTone::Telemetry)
}

/// 组装完整仪表盘文字行（便于无 GPU 单测覆盖）。
pub(super) fn format_dash(
    dash: &Dash,
    key_line: Option<String>,
    up_key: &str,
    fwd_key: &str,
) -> Vec<DashLine> {
    let mut lines = Vec::new();
    if let Some(tel) = &dash.telemetry {
        lines.extend(warning_lines(dash.craft, tel));
    }
    if let Some(hint) = dash.hint {
        let text = match hint {
            DashHint::PullUp => tr_args("desk.dash.pull_up", &[("key", up_key)]),
            DashHint::Faster(need) => tr_args(
                "desk.dash.faster",
                &[("key", fwd_key), ("speed", &format!("{need:.0}"))],
            ),
        };
        lines.push(DashLine::with_tone(text, DashTone::Caution));
    }
    lines.extend(power_line(dash.gauge));
    lines.extend(dock_line(dash.gauge));
    if let Some(tel) = &dash.telemetry {
        lines.push(telemetry_line(dash.craft, tel));
    }
    let speed = format!("{:.0}", dash.speed);
    let motion = match dash.height {
        Some(h) => tr_args(
            "desk.dash.speed_height",
            &[("speed", &speed), ("height", &format!("{h:.0}"))],
        ),
        None => tr_args("desk.dash.speed", &[("speed", &speed)]),
    };
    lines.push(DashLine::normal(motion));
    if let Some(keys) = key_line {
        lines.push(DashLine::normal(keys));
    }
    lines
}

/// F3 面板里显示的载具诊断信息（无载具时为空）。
pub(super) fn debug_vehicle_lines(craft: Craft, tel: &DashTelemetry) -> Vec<String> {
    let craft_name = tr(match craft {
        Craft::Plane => "desk.flow.craft_plane",
        Craft::Lifter => "desk.flow.craft_lifter",
        Craft::Boat => "desk.flow.craft_boat",
        Craft::Car => "desk.flow.craft_car",
    });
    let lw = if tel.weight > 1e-3 {
        format!("{:.2}", tel.total_lift / tel.weight)
    } else {
        "—".into()
    };
    let td = if tel.total_drag > 1e-3 {
        format!("{:.2}", tel.total_thrust / tel.total_drag)
    } else {
        "—".into()
    };
    let mut lines = vec![
        tr_args(
            "desk.flow.vehicle_aero",
            &[
                ("craft", &craft_name),
                ("ias", &format!("{:.1}", tel.ias)),
                ("tas", &format!("{:.1}", tel.tas)),
                ("aoa", &format!("{:.1}", tel.aoa_deg)),
                ("rho", &format!("{:.4}", tel.rho_air)),
                ("margin", &format!("{:+.2}", tel.static_margin)),
                ("lw", &lw),
                ("td", &td),
            ],
        ),
        tr_args(
            "desk.flow.vehicle_hydro",
            &[
                ("draft", &format!("{:.2}", tel.draft)),
                ("freeboard", &format!("{:.2}", tel.freeboard)),
                ("disp", &format!("{:.1}", tel.displacement)),
                ("flood", &format!("{:.1}", tel.flood_pct * 100.0)),
                ("gmt", &format!("{:.2}", tel.gm_transverse)),
                ("gml", &format!("{:.2}", tel.gm_longitudinal)),
            ],
        ),
    ];
    let mut warns = Vec::new();
    if tel.stall_warn {
        warns.push(tr("desk.flow.vehicle_warn_stall"));
    }
    if tel.capsize_warn {
        warns.push(tr("desk.flow.vehicle_warn_capsize"));
    }
    if !warns.is_empty() {
        lines.push(warns.join(" · "));
    }
    lines
}

impl Play {
    /// 没坐在载具上时是空的。
    pub(super) fn dash_lines(&self) -> Vec<DashLine> {
        let Some(dash) = self.game.vehicle_dash() else {
            return Vec::new();
        };
        let settings = &self.vui.ui.ui.settings;
        let mode = self.pad.prompt_mode();
        let key = |a| mode.action_label(a, &settings.keys, &settings.pad_binds);
        // 用触屏时按钮就在屏幕上，不提示键盘按键。
        let key_line = (!self.touch.seen()).then(|| {
            let (up, down) = match dash.craft {
                Craft::Car | Craft::Boat => ("desk.dash.brake", None),
                Craft::Lifter => ("desk.dash.up", Some("desk.dash.down")),
                Craft::Plane => ("desk.dash.nose_up", Some("desk.dash.nose_down")),
            };
            let pair = |a, b| format!("{} {}", key(a), key(b));
            let mut parts = vec![
                format!(
                    "{} {}",
                    pair(Action::Forward, Action::Back),
                    tr("desk.dash.go")
                ),
                format!(
                    "{} {}",
                    pair(Action::Left, Action::Right),
                    tr("desk.dash.turn")
                ),
                format!("{} {}", key(Action::Jump), tr(up)),
            ];
            if let Some(down) = down {
                parts.push(format!("{} {}", key(Action::Sprint), tr(down)));
            }
            parts.push(format!("{} {}", key(Action::Sneak), tr("desk.dash.leave")));
            parts.join(" · ")
        });
        format_dash(&dash, key_line, &key(Action::Jump), &key(Action::Forward))
    }
}
