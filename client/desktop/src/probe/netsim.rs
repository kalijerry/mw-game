//! 桌面端弱网模拟接线：探针命令（`netsim.get` / `netsim.set`）、共享控制句柄与角落常驻提示。
//!
//! 仅影响本进程发起的远端连接，不影响服务端或其他玩家；未开启时只做一次原子读。

use egui::{Align2, Area, Color32, CornerRadius, Frame, Id, Margin, Order, RichText, Stroke};
use mw_net::netsim::{self, Config, Control, Line};
use mw_telemetry::control::Extension;
use mw_ui::i18n::tr_args;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

/// 弱网模拟探针命令前缀。
pub const CMD_PREFIX_NETSIM: &str = "netsim.";

static CONTROL: OnceLock<Control> = OnceLock::new();
static ROUTED: AtomicBool = AtomicBool::new(false);

/// 获取进程级共享弱网控制句柄（按需创建，默认关闭）。
pub fn control() -> Control {
    CONTROL.get_or_init(Control::default).clone()
}

/// 仅供 `voxel_app/remote.rs` 连接远端服务器时传入；探针未启用时返回 `None`，保持零额外开销。
pub fn active_control() -> Option<Control> {
    super::get().map(|_| control())
}

/// 关闭弱网模拟（开发者工具关闭时自动恢复直连）。
pub fn disable() {
    if let Some(ctrl) = CONTROL.get() {
        let mut cfg = ctrl.get();
        cfg.enabled = false;
        ctrl.set(cfg);
    }
}

/// 每帧更新当前会话是否已接入本机弱网转发代理，供调试器回显状态。
pub fn note_session(net: Option<&mw_net::NetSession>) {
    let routed = net.is_some_and(mw_net::NetSession::netsim_routed);
    ROUTED.store(routed, Ordering::Relaxed);
}

fn presets_json() -> Value {
    let items: Vec<Value> = netsim::PRESETS
        .iter()
        .map(|p| {
            json!({
                "id": p.id,
                "label": p.label,
                "rtt_ms": p.line.rtt_ms,
                "loss": p.line.loss,
                "server_up_mbps": p.line.server_up_mbps,
                "client_up_mbps": p.line.client_up_mbps,
            })
        })
        .collect();
    Value::Array(items)
}

fn status_json(ctrl: &Control) -> Value {
    let cfg = ctrl.get();
    json!({
        "ok": true,
        "enabled": cfg.enabled,
        "rtt_ms": cfg.line.rtt_ms,
        "loss": cfg.line.loss,
        "server_up_mbps": cfg.line.server_up_mbps,
        "client_up_mbps": cfg.line.client_up_mbps,
        "dropped": ctrl.dropped(),
        "server_bytes": ctrl.server_bytes(),
        "routed": ROUTED.load(Ordering::Relaxed),
        "presets": presets_json(),
    })
}

fn apply_request(ctrl: &Control, req: &Value) -> Value {
    let mut cfg = ctrl.get();
    if let Some(id) = req.get("preset").and_then(Value::as_str) {
        if id == "off" {
            cfg.enabled = false;
        } else if let Some(preset) = netsim::find_preset(id) {
            cfg.enabled = true;
            cfg.line = preset.line;
        } else {
            return json!({"ok": false, "error": format!("未知预设：{id}")});
        }
    }
    if let Some(enabled) = req.get("enabled").and_then(Value::as_bool) {
        cfg.enabled = enabled;
    }
    if let Some(rtt) = req.get("rtt_ms").and_then(Value::as_u64) {
        cfg.line.rtt_ms = rtt.min(u64::from(netsim::MAX_RTT_MS)) as u32;
    }
    if let Some(loss) = req.get("loss").and_then(Value::as_f64) {
        cfg.line.loss = loss;
    }
    if let Some(down) = req.get("server_up_mbps").and_then(Value::as_f64) {
        cfg.line.server_up_mbps = down;
    }
    if let Some(up) = req.get("client_up_mbps").and_then(Value::as_f64) {
        cfg.line.client_up_mbps = up;
    }
    cfg = Config {
        enabled: cfg.enabled,
        line: Line {
            rtt_ms: cfg.line.rtt_ms,
            loss: cfg.line.loss,
            server_up_mbps: cfg.line.server_up_mbps,
            client_up_mbps: cfg.line.client_up_mbps,
        }
        .sanitized(),
    };
    ctrl.set(cfg);
    status_json(ctrl)
}

struct NetsimExt;

impl Extension for NetsimExt {
    fn tools(&self) -> Value {
        json!([
            {
                "name": "netsim.get",
                "title": "读取弱网模拟状态",
                "description": "返回当前弱网模拟开关、参数、计数与常用预设。",
                "inputSchema": {"type": "object", "properties": {}},
                "readOnly": true
            },
            {
                "name": "netsim.set",
                "title": "设置弱网模拟参数",
                "description": "运行时启停并修改当前客户端连接的延迟、丢包与限速。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "preset": {"type": "string"},
                        "enabled": {"type": "boolean"},
                        "rtt_ms": {"type": "integer"},
                        "loss": {"type": "number"},
                        "server_up_mbps": {"type": "number"},
                        "client_up_mbps": {"type": "number"}
                    }
                },
                "readOnly": false
            }
        ])
    }

    fn handle(&self, req: &Value) -> Option<Value> {
        let cmd = req.get("cmd").and_then(Value::as_str)?;
        let ctrl = control();
        match cmd {
            "netsim.get" => Some(status_json(&ctrl)),
            "netsim.set" => Some(apply_request(&ctrl, req)),
            _ => None,
        }
    }
}

/// 返回供探针挂载的 `netsim.*` 扩展实现。
pub fn extension() -> Arc<dyn Extension> {
    Arc::new(NetsimExt)
}

fn badge_text(line: Line) -> String {
    let rtt = line.rtt_ms.to_string();
    let loss = format!("{:.1}", line.loss * 100.0);
    if line.server_up_mbps > 0.0 || line.client_up_mbps > 0.0 {
        let down = format!("{:.1}", line.server_up_mbps);
        let up = format!("{:.1}", line.client_up_mbps);
        tr_args(
            "desk.net.netsim_badge_cap",
            &[("rtt", &rtt), ("loss", &loss), ("down", &down), ("up", &up)],
        )
    } else {
        tr_args("desk.net.netsim_badge", &[("rtt", &rtt), ("loss", &loss)])
    }
}

/// 当弱网模拟开启时，在画面右下角常驻提示（未开启时只做一次原子读）。
pub fn draw_badge(ctx: &egui::Context) {
    let Some(ctrl) = CONTROL.get() else {
        return;
    };
    if !ctrl.is_enabled() {
        return;
    }
    let line = ctrl.get().line;
    let text = badge_text(line);
    let warn = Color32::from_rgb(0xE8, 0xB9, 0x3C);
    let bg = Color32::from_rgba_unmultiplied(0x17, 0x20, 0x27, 0xDC);
    Area::new(Id::new("mw-netsim-badge"))
        .anchor(Align2::RIGHT_BOTTOM, [-12.0, -40.0])
        .order(Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            Frame::new()
                .fill(bg)
                .stroke(Stroke::new(1.0, warn))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("●").color(warn).size(11.0));
                        ui.label(RichText::new(text).color(warn).monospace().size(11.5));
                    });
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_apply_request_sets_preset_overrides_and_disables() {
        let ctrl = Control::default();
        let reply = apply_request(&ctrl, &json!({"preset": "weak"}));
        assert_eq!(reply["ok"], true);
        assert_eq!(reply["enabled"], true);
        assert_eq!(reply["rtt_ms"], 250);
        assert!((reply["loss"].as_f64().unwrap() - 0.03).abs() < 1e-6);

        let reply = apply_request(&ctrl, &json!({"rtt_ms": 120, "loss": 0.01}));
        assert_eq!(reply["enabled"], true);
        assert_eq!(reply["rtt_ms"], 120);
        assert!((reply["loss"].as_f64().unwrap() - 0.01).abs() < 1e-6);

        let bad = apply_request(&ctrl, &json!({"preset": "unknown"}));
        assert_eq!(bad["ok"], false);

        let off = apply_request(&ctrl, &json!({"preset": "off"}));
        assert_eq!(off["enabled"], false);
        assert!(!ctrl.is_enabled());
    }
}
