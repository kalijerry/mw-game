//! 调试器「弱网模拟」页面：经本机探针命令 `netsim.get` / `netsim.set` 实时启停和修改
//! 当前游戏客户端的延迟、丢包与限速参数，并提供常用线路预设（含跨国线路）。

use crate::state::State;
use crate::theme;
use egui::{Grid, RichText, Slider, Ui};
use serde_json::{json, Value};

/// 一条从游戏探针取回的线路预设。
#[derive(Clone, Debug)]
struct Preset {
    id: String,
    label: String,
    rtt_ms: u32,
    loss: f64,
    server_up_mbps: f64,
    client_up_mbps: f64,
}

/// 调试器侧缓存的弱网模拟状态与表单参数。
#[derive(Default)]
pub struct NetSim {
    pub loaded: bool,
    pub enabled: bool,
    pub rtt_ms: u32,
    /// 单向丢包百分比（0.0..=100.0，界面更直观）。
    pub loss_pct: f64,
    pub server_up_mbps: f64,
    pub client_up_mbps: f64,
    pub dropped: u64,
    pub server_bytes: u64,
    pub routed: bool,
    presets: Vec<Preset>,
    pub error: Option<String>,
}

impl NetSim {
    /// 向正在运行的游戏读取当前弱网模拟状态与预设清单。
    pub fn refresh(&mut self) {
        self.apply_reply(mw_telemetry::client::ask(json!({"cmd": "netsim.get"})));
    }

    /// 把当前表单参数发送给游戏并立即生效。
    pub fn send(&mut self) {
        self.send_req(json!({
            "cmd": "netsim.set",
            "enabled": self.enabled,
            "rtt_ms": self.rtt_ms,
            "loss": (self.loss_pct / 100.0).clamp(0.0, 1.0),
            "server_up_mbps": self.server_up_mbps.max(0.0),
            "client_up_mbps": self.client_up_mbps.max(0.0),
        }));
    }

    /// 一键应用预设（`"off"` 表示关闭模拟）。
    pub fn apply_preset(&mut self, id: &str) {
        self.send_req(json!({
            "cmd": "netsim.set",
            "preset": id,
        }));
    }

    fn send_req(&mut self, req: Value) {
        self.apply_reply(mw_telemetry::client::ask(req));
    }

    fn apply_reply(&mut self, reply: Result<Value, String>) {
        let v = match reply {
            Ok(v) => v,
            Err(e) => {
                self.error = Some(e);
                return;
            }
        };
        if v.get("ok").and_then(Value::as_bool) != Some(true) {
            self.error = Some(
                v.get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("游戏没有回应弱网模拟请求")
                    .to_owned(),
            );
            return;
        }
        self.loaded = true;
        self.error = None;
        self.enabled = v.get("enabled").and_then(Value::as_bool).unwrap_or(false);
        self.rtt_ms = v.get("rtt_ms").and_then(Value::as_u64).unwrap_or(0) as u32;
        self.loss_pct = v.get("loss").and_then(Value::as_f64).unwrap_or(0.0) * 100.0;
        self.server_up_mbps = v
            .get("server_up_mbps")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        self.client_up_mbps = v
            .get("client_up_mbps")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        self.dropped = v.get("dropped").and_then(Value::as_u64).unwrap_or(0);
        self.server_bytes = v.get("server_bytes").and_then(Value::as_u64).unwrap_or(0);
        self.routed = v.get("routed").and_then(Value::as_bool).unwrap_or(false);
        if let Some(arr) = v.get("presets").and_then(Value::as_array) {
            self.presets = arr
                .iter()
                .filter_map(|p| {
                    Some(Preset {
                        id: p.get("id")?.as_str()?.to_owned(),
                        label: p.get("label")?.as_str()?.to_owned(),
                        rtt_ms: p.get("rtt_ms")?.as_u64()? as u32,
                        loss: p.get("loss")?.as_f64()?,
                        server_up_mbps: p.get("server_up_mbps")?.as_f64()?,
                        client_up_mbps: p.get("client_up_mbps")?.as_f64()?,
                    })
                })
                .collect();
        }
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.2} MiB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

pub fn show(ui: &mut Ui, state: &mut State) {
    let sim = &mut state.netsim;
    if !sim.loaded && sim.error.is_none() {
        sim.refresh();
    }
    ui.heading("弱网模拟");
    ui.weak("只影响本机客户端发起的联机连接（QUIC 与 TCP 均经本机回环转发生效），不影响服务端上的其他人。");
    ui.add_space(6.);

    let mut toggle = sim.enabled;
    ui.horizontal(|ui| {
        if ui
            .checkbox(&mut toggle, RichText::new("启用弱网模拟").strong())
            .changed()
        {
            sim.enabled = toggle;
            sim.send();
        }
        if ui.button("立即刷新状态").clicked() {
            sim.refresh();
        }
        if sim.enabled {
            ui.colored_label(theme::POWER, "模拟开启中（游戏画面右下角常驻提示）");
        } else {
            ui.colored_label(theme::LOGISTICS, "直连（未模拟）");
        }
    });

    if let Some(err) = &sim.error {
        ui.colored_label(theme::DANGER, err);
    }

    ui.separator();
    ui.strong("常用预设");
    let mut picked: Option<String> = None;
    ui.horizontal_wrapped(|ui| {
        if ui.selectable_label(!sim.enabled, "关闭（直连）").clicked() {
            picked = Some("off".to_owned());
        }
        for preset in &sim.presets {
            let active = sim.enabled
                && sim.rtt_ms == preset.rtt_ms
                && (sim.loss_pct - preset.loss * 100.0).abs() < 0.05
                && (sim.server_up_mbps - preset.server_up_mbps).abs() < 0.05
                && (sim.client_up_mbps - preset.client_up_mbps).abs() < 0.05;
            if ui.selectable_label(active, &preset.label).clicked() {
                picked = Some(preset.id.clone());
            }
        }
    });
    if let Some(id) = picked {
        sim.apply_preset(&id);
    }

    ui.separator();
    ui.strong("自定义参数");
    let mut changed = false;
    Grid::new("netsim_params")
        .num_columns(2)
        .spacing([14., 8.])
        .show(ui, |ui| {
            ui.label("往返时延 (RTT)");
            changed |= ui
                .add(Slider::new(&mut sim.rtt_ms, 0..=2000).suffix(" ms"))
                .changed();
            ui.end_row();

            ui.label("单向丢包率");
            changed |= ui
                .add(
                    Slider::new(&mut sim.loss_pct, 0.0..=50.0)
                        .step_by(0.1)
                        .suffix(" %"),
                )
                .changed();
            ui.end_row();

            ui.label("下行限速（服务端上行）");
            changed |= ui
                .add(
                    Slider::new(&mut sim.server_up_mbps, 0.0..=200.0)
                        .step_by(0.5)
                        .suffix(" Mbps (0=不限)"),
                )
                .changed();
            ui.end_row();

            ui.label("上行限速（客户端上行）");
            changed |= ui
                .add(
                    Slider::new(&mut sim.client_up_mbps, 0.0..=200.0)
                        .step_by(0.5)
                        .suffix(" Mbps (0=不限)"),
                )
                .changed();
            ui.end_row();
        });

    ui.add_space(6.);
    ui.horizontal(|ui| {
        if ui.button(RichText::new("应用参数").strong()).clicked() || changed {
            sim.send();
        }
        if ui.button("设为 250ms / 3% 丢包").clicked() {
            sim.enabled = true;
            sim.rtt_ms = 250;
            sim.loss_pct = 3.0;
            sim.send();
        }
    });

    ui.separator();
    ui.strong("代理状态");
    Grid::new("netsim_stats")
        .num_columns(2)
        .spacing([14., 4.])
        .show(ui, |ui| {
            ui.label("转发接入");
            ui.label(if sim.routed {
                RichText::new("已接入本机转发代理").color(theme::LOGISTICS)
            } else {
                RichText::new("尚未接入（进入联机世界并启用模拟后自动接入）")
                    .color(theme::TEXT_SECONDARY)
            });
            ui.end_row();

            ui.label("累计丢弃包/段");
            ui.monospace(sim.dropped.to_string());
            ui.end_row();

            ui.label("累计转发下行字节");
            ui.monospace(format_bytes(sim.server_bytes));
            ui.end_row();
        });
}
