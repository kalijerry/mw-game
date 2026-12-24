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

    /// 处理 `agent.think_pause`：仅单机本地宿主调用现有 `LocalHost::set_paused`。
    pub(super) fn agent_think_pause(&mut self, req: &Value) -> Value {
        if let Err(e) =
            actuate::check_think_pause_target("play", self.host.is_some(), self.net.is_some())
        {
            return agent::err_json(e);
        }
        let paused = req.get("paused").and_then(Value::as_bool).unwrap_or(true);
        let (Some(host), Some(session)) = (&self.host, &self.net) else {
            return agent::err_json("仅单机本地宿主模式支持 agent.think_pause");
        };
        actuate::set_think_paused(paused);
        let keep_paused = paused || self.vui.ui.ui.pauses_game();
        host.set_paused(session, keep_paused);
        self.immediate = true;
        json!({
            "ok": true,
            "paused": keep_paused,
            "think_paused": paused,
        })
    }

    /// 根据命令类型启动一个跨帧代理任务。
    pub(super) fn start_deferred(
        &mut self,
        item: agent::DeferredReq,
        runner: &mut TaskRunner,
        actuate: &mut ActuateRunner,
    ) {
        if let Err(e) = profile::check_request(profile::active_profile(), &item.req) {
            item.send(agent::err_json(e));
            return;
        }
        let cmd = item
            .req
            .get("cmd")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let now = Instant::now();
        match cmd.as_str() {
            "agent.look_delta" => match actuate::parse_look_delta(&item.req) {
                Ok((d, _speed, ms, clamped)) => actuate.start(
                    ActiveActuate::LookDelta {
                        dyaw_deg: d.dyaw_deg,
                        dpitch_deg: d.dpitch_deg,
                        applied_yaw_deg: 0.0,
                        applied_pitch_deg: 0.0,
                        clamped,
                        elapsed: Duration::ZERO,
                        duration: Duration::from_millis(u64::from(ms)),
                        reply: item.reply,
                    },
                    now,
                ),
                Err(e) => item.send(agent::err_json(e)),
            },
            "agent.hold" => match actuate::parse_hold_plan(&item.req) {
                Ok(plan) => actuate.start(
                    ActiveActuate::Hold {
                        binds: plan.binds,
                        actions: plan.actions,
                        started: false,
                        release: plan.release,
                        elapsed: Duration::ZERO,
                        target: Duration::from_millis(u64::from(plan.duration_ms)),
                        reply: item.reply,
                    },
                    now,
                ),
                Err(e) => item.send(agent::err_json(e)),
            },
            "agent.drag" => match actuate::resolve_drag(&agent::ui_elements(), &item.req) {
                Ok((op, from, to)) => actuate.start(
                    ActiveActuate::Drag {
                        from,
                        to,
                        button: actuate::map_drag_button(op.button),
                        started: false,
                        elapsed: Duration::ZERO,
                        duration: Duration::from_millis(u64::from(op.duration_ms)),
                        reply: item.reply,
                    },
                    now,
                ),
                Err(e) => item.send(agent::err_json(e)),
            },
            "agent.screenshot" => {
                let path = parse_input::parse_screenshot_path(&item.req);
                self.immediate = true;
                agent::request_screenshot(path, item.reply);
            }
            "agent.frames" => match parse_input::parse_frames(&item.req) {
                Ok(n) => runner.start(
                    ActiveTask::Frames {
                        remaining: n,
                        total: n,
                        reply: item.reply,
                    },
                    now,
                ),
                Err(e) => item.send(agent::err_json(e)),
            },
            "agent.wait" => match parse::parse_wait(&item.req) {
                Ok(secs) => runner.start(
                    ActiveTask::Wait {
                        elapsed: Duration::ZERO,
                        target: Duration::from_secs_f32(secs),
                        events_from: agent::next_event_seq(),
                        reply: item.reply,
                    },
                    now,
                ),
                Err(e) => item.send(agent::err_json(e)),
            },
            "agent.act" => match parse::parse_act(&item.req) {
                Ok(req) => {
                    let target = Duration::from_secs_f32(req.seconds);
                    runner.start(
                        ActiveTask::Act {
                            req,
                            started: false,
                            elapsed: Duration::ZERO,
                            target,
                            events_from: agent::next_event_seq(),
                            reply: item.reply,
                        },
                        now,
                    );
                }
                Err(e) => item.send(agent::err_json(e)),
            },
            "agent.command" => self.start_agent_command(item, runner, now),
            "agent.action" => match world::parse_action(&item.req) {
                Ok(action) => {
                    let _ = agent::take_action_results();
                    self.game.queue_action(action);
                    self.immediate = true;
                    runner.start(
                        ActiveTask::ActionWait {
                            sent_frames: 0,
                            reply: item.reply,
                        },
                        now,
                    );
                }
                Err(e) => item.send(agent::err_json(e)),
            },
            "agent.interact" => {
                if profile::is_authentic() {
                    item.send(agent::err_json(
                        "authentic 模式禁止瞬时瞄准 agent.interact，请使用 agent.look_delta 瞄准后按键",
                    ));
                    return;
                }
                match parse::parse_interact(&item.req) {
                    Ok(pos) => {
                        let target = [
                            pos[0] as f64 + 0.5,
                            pos[1] as f64 + 0.5,
                            pos[2] as f64 + 0.5,
                        ];
                        self.apply_look_at(target);
                        self.ensure_play_focus();
                        runner.start(
                            ActiveTask::Interact {
                                sent_press: false,
                                frames_left: 2,
                                reply: item.reply,
                            },
                            now,
                        );
                    }
                    Err(e) => item.send(agent::err_json(e)),
                }
            }
            _ => item.send(agent::err_json(format!("未知延迟命令：{cmd}"))),
        }
    }

    fn start_agent_command(
        &mut self,
        item: agent::DeferredReq,
        runner: &mut TaskRunner,
        now: Instant,
    ) {
        let submitted = match command_wait::parse_submitted_command(&item.req) {
            Ok(s) => s,
            Err(e) => return item.send(agent::err_json(e)),
        };
        let recent_before = self.overlay.chat.log.recent(self.overlay.chat.log.len(), 0);
        let before = command_wait::ChatMark::capture(&recent_before);
        let remote = self.net.is_some();
        let silent_local = remote && command_wait::is_silent_local_remote_cmd(&submitted);
        if remote {
            self.submit_remote(submitted);
        } else {
            self.overlay
                .submit(submitted, &mut self.game, &mut self.vui.ui);
        }
        let recent = self.overlay.chat.log.recent(self.overlay.chat.log.len(), 0);
        let lines = before.collect_since(&recent);
        agent::sync_chat(self.game.global_time_ms(), &recent);
        if !remote || !lines.is_empty() || silent_local {
            return item.send(command_wait::command_reply_json(lines, remote));
        }
        self.immediate = true;
        runner.start(
            ActiveTask::CommandWait {
                before,
                elapsed: Duration::ZERO,
                target: command_wait::parse_command_timeout(&item.req),
                reply: item.reply,
            },
            now,
        );
    }
}
