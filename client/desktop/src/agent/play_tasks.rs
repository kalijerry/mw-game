//! `Play` 场景下跨帧代理任务的启动与状态转换。

use crate::agent::{
    self,
    actuate::{self, ActiveActuate, ActuateRunner, ActuateStep},
    command_wait, ego_state, parse, parse_input, profile,
    queue::{ActiveTask, TaskRunner},
    world,
};
use crate::voxel_app::Play;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
mod start_deferred;

impl Play {
    pub(super) fn agent_state_payload(&self) -> Value {
        if profile::is_authentic() {
            return ego_state::ego_state_json(
                &self.game,
                &self.vui.ui,
                &self.overlay,
                self.locked,
                !self.locked,
                profile::AgentProfile::Authentic,
            );
        }
        let mut v = world::state_json(&self.game, &self.vui.ui, &self.overlay);
        if let Some(obj) = v.as_object_mut() {
            crate::agent::scene::append_extra_state(
                obj,
                &self.game,
                self.net.is_some(),
                self.particles.active_count(),
            );
        }
        v
    }

    pub(super) fn agent_events_since(&self, since: u64) -> Vec<Value> {
        profile::sanitize_events(
            agent::events_since(since),
            profile::active_profile(),
            ego_state::coords_visible(&self.overlay),
        )
    }

    /// 推进单帧平滑操作原语（视角增量、有界持续输入、有界拖拽）。
    pub(super) fn step_actuate(&mut self, now: Instant, actuate: &mut ActuateRunner) {
        match actuate.tick(now) {
            ActuateStep::Idle => {}
            ActuateStep::ApplyLook {
                dyaw_rad,
                dpitch_rad,
                done,
            } => {
                self.apply_look_delta(dyaw_rad, dpitch_rad);
                if let Some((reply, resp)) = done {
                    let _ = reply.send(resp);
                }
            }
            ActuateStep::BindInputs { binds, down, done } => {
                self.ensure_play_focus();
                for bind in binds {
                    self.inject_bind(bind, down);
                }
                self.immediate = true;
                if let Some((reply, resp)) = done {
                    let _ = reply.send(resp);
                }
            }
            ActuateStep::PointerStep { req, done } => {
                self.inject_mouse(&req);
                if let Some((reply, resp)) = done {
                    let _ = reply.send(resp);
                }
            }
        }
    }
}
