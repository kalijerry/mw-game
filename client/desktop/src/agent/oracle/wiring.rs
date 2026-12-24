//! 预言机运行时接线：时钟模式解析、主循环状态同步、回放记录与日志采集。

use super::{oracle_hub, OracleHub};
use crate::agent::{self, replay};
use mw_playtest::ClockMode;
use serde_json::Value;
use softlock::SoftlockSample;
use std::ffi::OsString;
use std::time::{Duration, Instant};

use super::softlock;

/// 遥测卡顿与错误日志最小轮询间隔（仅用于节流，不写入回放）。
const TELEMETRY_POLL_INTERVAL: Duration = Duration::from_millis(250);
/// 崩溃报告目录扫描最小间隔（避免每帧访问文件系统）。
const CRASH_POLL_INTERVAL: Duration = Duration::from_secs(2);
/// 证据包默认导出的最近遥测日志条数上限。
const BUNDLE_LOG_LIMIT: usize = 256;

/// 纯函数解析 `--clock-mode=realtime|think-pause|think_pause`。
///
/// 未指定或值无效时默认返回 [`ClockMode::Realtime`]（与 `mw-playtest` 契约一致）。
pub fn parse_clock_mode_args(args: &[OsString]) -> (ClockMode, Option<String>) {
    let mut mode = ClockMode::Realtime;
    let mut invalid = None;
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].to_string_lossy();
        let raw = if let Some(val) = arg.strip_prefix("--clock-mode=") {
            Some(val.to_owned())
        } else if arg == "--clock-mode" {
            args.get(i + 1).map(|v| {
                i += 1;
                v.to_string_lossy().into_owned()
            })
        } else {
            None
        };
        if let Some(raw) = raw {
            match raw.trim().to_ascii_lowercase().as_str() {
                "realtime" => {
                    mode = ClockMode::Realtime;
                    invalid = None;
                }
                "think-pause" | "think_pause" => {
                    mode = ClockMode::ThinkPause;
                    invalid = None;
                }
                _ => {
                    mode = ClockMode::Realtime;
                    invalid = Some(raw);
                }
            }
        }
        i += 1;
    }
    (mode, invalid)
}

/// 解析启动参数并配置全局预言机的会话时钟模式。
pub fn configure_clock_mode(args: &[OsString]) {
    let (mode, invalid) = parse_clock_mode_args(args);
    if let Some(bad) = &invalid {
        eprintln!("无效的 --clock-mode={bad:?}，仅支持 realtime 或 think-pause；已回退到 realtime");
    }
    if let Ok(mut hub) = oracle_hub().lock() {
        hub.set_configured_clock_mode(mode);
    }
}

/// 读取当前全局预言机实际生效的时钟模式。
#[cfg(test)]
#[allow(dead_code)]
pub fn effective_clock_mode() -> ClockMode {
    oracle_hub()
        .lock()
        .map(|h| h.effective_clock_mode())
        .unwrap_or(ClockMode::Realtime)
}

fn sync_tap_sim_tick(sim_tick: u64) {
    if let Some(tap) = crate::sfx::tap::global_if_active() {
        tap.sync_sim_tick(sim_tick);
    }
}

fn poll_telemetry_throttled(hub: &mut OracleHub, now: Instant) {
    let due_tel = hub
        .last_tel_poll_at
        .is_none_or(|t| now.saturating_duration_since(t) >= TELEMETRY_POLL_INTERVAL);
    if !due_tel {
        return;
    }
    hub.last_tel_poll_at = Some(now);
    let Some(tel) = crate::probe::telemetry_hub() else {
        return;
    };
    let due_crash = hub
        .last_crash_poll_at
        .is_none_or(|t| now.saturating_duration_since(t) >= CRASH_POLL_INTERVAL);
    let crash = if due_crash {
        hub.last_crash_poll_at = Some(now);
        crate::diag::latest_crash_redacted_path()
    } else {
        None
    };
    hub.poll_telemetry(&tel, crash);
}

/// 从桌面 `Play` 视图提取只读软锁样本并同步预言机、音频拍号与遥测轮询。
pub fn sync_play_view(
    game: &mw_play::VoxelGame,
    ui: &crate::gameui::GameUi,
    overlay: &crate::overlay::Overlay,
    keys: &std::collections::HashSet<winit::keyboard::KeyCode>,
    force_realtime: bool,
) {
    use winit::keyboard::KeyCode as Key;
    let p = game.player();
    let head = mw_player::cell_at(p.camera().eye);
    let moving = !ui.open()
        && !ui.paused()
        && !overlay.chat.is_open()
        && keys
            .iter()
            .any(|k| matches!(k, Key::KeyW | Key::KeyA | Key::KeyS | Key::KeyD));
    let sample = SoftlockSample {
        moving,
        position: p.body.pos.to_array(),
        location: Some([head.x, head.y, head.z]),
        mailbox_pending: agent::mailbox_pending(),
        ..Default::default()
    };
    sync_play_session(game.global_time_ms(), force_realtime, sample);
}

/// 在 `Play` 主循环泵中同步预言机时钟、实际 `clock_mode`、软锁与遥测状态。
pub fn sync_play_session(game_time_ms: u64, force_realtime: bool, mut sample: SoftlockSample) {
    let elapsed_ms = agent::effective_time_ms(game_time_ms);
    let sim_tick = elapsed_ms / 50;
    let now = Instant::now();
    if let Ok(mut hub) = oracle_hub().lock() {
        let frame_index = hub.frame_index;
        hub.set_force_realtime(force_realtime);
        hub.set_clock(sim_tick, frame_index, elapsed_ms);
        sample.sim_tick = sim_tick;
        sample.frame_index = frame_index;
        sample.elapsed_ms = elapsed_ms;
        hub.observe_softlock(&sample);
        poll_telemetry_throttled(&mut hub, now);
    }
    sync_tap_sim_tick(sim_tick);
}

/// 在 `Play` 每渲染一帧时推进 `frame_index` 并同步真实 `sim_tick` 到音效旁路。
pub fn advance_play_frame(game_time_ms: u64) {
    if !agent::active() {
        return;
    }
    let elapsed_ms = agent::effective_time_ms(game_time_ms);
    let sim_tick = elapsed_ms / 50;
    if let Ok(mut hub) = oracle_hub().lock() {
        let next_frame = hub.frame_index.saturating_add(1);
        hub.set_clock(sim_tick, next_frame, elapsed_ms);
    }
    sync_tap_sim_tick(sim_tick);
}

/// 在标题、性能测试或加载界面同步非游玩上下文并轮询遥测/加载超时。
pub fn poll_non_play(screen: &str, loading: bool, elapsed_ms: u64, mailbox_pending: usize) {
    let now = Instant::now();
    if let Ok(mut hub) = oracle_hub().lock() {
        let frame_index = hub.frame_index;
        hub.set_force_realtime(screen == "perf");
        hub.set_clock(0, frame_index, elapsed_ms);
        if loading {
            let sample = SoftlockSample {
                sim_tick: 0,
                frame_index,
                elapsed_ms,
                loading: true,
                mailbox_pending,
                ..Default::default()
            };
            hub.observe_softlock(&sample);
        }
        poll_telemetry_throttled(&mut hub, now);
    }
    sync_tap_sim_tick(0);
}

/// 判断命令是否属于应写入回放环的动作/输入请求（跳过高频只读轮询）。
pub fn is_recorded_cmd(cmd: &str) -> bool {
    matches!(
        cmd,
        "agent.key"
            | "agent.mouse"
            | "agent.text"
            | "agent.widget_act"
            | "agent.think_pause"
            | "agent.look"
            | "agent.look_delta"
            | "agent.hold"
            | "agent.drag"
            | "agent.window_click"
            | "agent.save"
            | "agent.quit"
            | "agent.screenshot"
            | "agent.frames"
            | "agent.wait"
            | "agent.act"
            | "agent.command"
            | "agent.action"
            | "agent.interact"
            | "agent.spawn_actor"
            | "agent.set_blocks"
    )
}

/// 剥离请求体中的 `cmd` 字段，构造可写入回放记录的 `args`。
pub(super) fn extract_replay_args(req: &Value) -> Option<Value> {
    let obj = req.as_object()?;
    let mut cleaned = serde_json::Map::new();
    for (k, v) in obj {
        if k != "cmd" {
            cleaned.insert(k.clone(), v.clone());
        }
    }
    (!cleaned.is_empty()).then_some(Value::Object(cleaned))
}

/// 记录一条代理动作/输入命令到全局回放环，复用预言机当前权威时钟。
pub fn record_replay_req(req: &Value, duration_us: u64) {
    let Some(cmd) = req.get("cmd").and_then(Value::as_str) else {
        return;
    };
    if !is_recorded_cmd(cmd) {
        return;
    }
    let (sim_tick, frame_index, elapsed_ms) = super::current_clock();
    let args = extract_replay_args(req);
    replay::record_global_input(sim_tick, frame_index, elapsed_ms, duration_us, cmd, args);
}

/// 从全局遥测中枢收集最近日志行（写出证据包时由 `bundle.rs` 统一脱敏）。
pub fn collect_recent_logs() -> Vec<String> {
    crate::probe::telemetry_hub()
        .map(|tel| {
            tel.recent_logs(BUNDLE_LOG_LIMIT)
                .into_iter()
                .map(|e| {
                    format!(
                        "[t={}ms] [{}] {}: {}",
                        e.t_ms,
                        e.level.name(),
                        e.target,
                        e.message
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}
