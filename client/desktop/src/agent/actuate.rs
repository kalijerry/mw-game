//! 受限操作原语执行器：平滑角增量、有界持续输入、有界拖拽与单机思考暂停状态。

#[cfg(test)]
mod conventions_tests;
mod hold;
mod parse;
mod runner;
#[cfg(test)]
mod tests;

use super::parse_input::MouseReq;
#[cfg(test)]
pub use hold::parse_hold;
pub use hold::{format_hold_action, parse_hold_plan};
use mw_ui::Action as UiBind;
pub use parse::{
    map_drag_button, parse_look_delta, parse_widget_key, resolve_drag, resolve_widget_action,
    widget_mouse_requests,
};
#[cfg(test)]
pub use parse::{MAX_LOOK_DELTA_DEG, MAX_LOOK_SPEED_DEG_PER_SEC};
#[cfg(test)]
use serde_json::json;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use winit::event::MouseButton;

static THINK_PAUSED: AtomicBool = AtomicBool::new(false);

/// 当前是否处于单机代理思考暂停状态。
pub fn is_think_paused() -> bool {
    THINK_PAUSED.load(Ordering::Acquire)
}

/// 更新单机代理思考暂停标志。
pub fn set_think_paused(paused: bool) {
    THINK_PAUSED.store(paused, Ordering::Release);
}

/// 校验思考暂停调用环境（仅允许单机本地宿主游玩局）。
pub fn check_think_pause_target(
    screen: &str,
    has_local_host: bool,
    has_net_session: bool,
) -> Result<(), String> {
    if screen == "perf" {
        return Err("性能测试模式禁止使用 agent.think_pause".into());
    }
    if screen != "playing" && screen != "play" {
        return Err(format!("当前处于 {screen} 界面，不支持 agent.think_pause"));
    }
    if !has_local_host && has_net_session {
        return Err("远端联机模式禁止使用 agent.think_pause".into());
    }
    if !has_local_host {
        return Err("仅单机本地宿主模式支持 agent.think_pause".into());
    }
    Ok(())
}

/// 构造 `agent.think_pause` 应答载荷（附带当前生效/冻结时刻快照）。
pub fn think_pause_reply(
    paused: bool,
    think_paused: bool,
    sim_tick: u64,
    day_fraction: f32,
    clock_text: &str,
    day_phase: &str,
) -> Value {
    serde_json::json!({
        "ok": true,
        "paused": paused,
        "think_paused": think_paused,
        "sim_tick": sim_tick,
        "day_fraction": day_fraction,
        "clock_text": clock_text,
        "day_phase": day_phase,
    })
}

/// 跨帧平滑原语执行槽。
pub enum ActiveActuate {
    /// 平滑限速视角旋转。
    LookDelta {
        dyaw_deg: f32,
        dpitch_deg: f32,
        applied_yaw_deg: f32,
        applied_pitch_deg: f32,
        clamped: bool,
        elapsed: Duration,
        duration: Duration,
        reply: mpsc::Sender<Value>,
    },
    /// 有界持续绑定输入（支持单个或并发组合动作）。
    Hold {
        binds: Vec<UiBind>,
        actions: Vec<String>,
        started: bool,
        release: bool,
        elapsed: Duration,
        target: Duration,
        reply: mpsc::Sender<Value>,
    },
    /// 有界拖拽操作。
    Drag {
        from: [f32; 2],
        to: [f32; 2],
        button: (MouseButton, egui::PointerButton),
        started: bool,
        elapsed: Duration,
        duration: Duration,
        reply: mpsc::Sender<Value>,
    },
}

/// 平滑原语单步结果。
pub enum ActuateStep {
    /// 无事可做。
    Idle,
    /// 本帧应向玩家朝向追加的增量（弧度）。
    ApplyLook {
        dyaw_rad: f32,
        dpitch_rad: f32,
        done: Option<(mpsc::Sender<Value>, Value)>,
    },
    /// 按下或松开一个或多个并发绑定动作。
    BindInputs {
        binds: Vec<UiBind>,
        down: bool,
        done: Option<(mpsc::Sender<Value>, Value)>,
    },
    /// 注入拖拽指针事件。
    PointerStep {
        req: MouseReq,
        done: Option<(mpsc::Sender<Value>, Value)>,
    },
}

/// 管理单条跨帧平滑原语（不阻塞渲染）。
#[derive(Default)]
pub struct ActuateRunner {
    active: Option<ActiveActuate>,
    last_tick: Option<Instant>,
}

impl ActuateRunner {
    /// 当前是否忙。
    pub fn busy(&self) -> bool {
        self.active.is_some()
    }

    /// 安装新的原语任务。
    pub fn start(&mut self, task: ActiveActuate, now: Instant) {
        self.active = Some(task);
        self.last_tick = Some(now);
    }

    /// 取消当前原语任务并回复错误。
    pub fn cancel(&mut self, reason: &str) {
        let Some(task) = self.active.take() else {
            return;
        };
        let err = super::err_json(reason);
        match task {
            ActiveActuate::LookDelta { reply, .. }
            | ActiveActuate::Hold { reply, .. }
            | ActiveActuate::Drag { reply, .. } => {
                let _ = reply.send(err);
            }
        }
    }
}
