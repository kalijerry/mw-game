//! 代理命令在 `Play` 场景内的主循环驱动与命令分发。

use crate::agent::{
    self,
    actuate::{self, ActuateRunner},
    command_wait, ego_state, oracle,
    parse::{self, LookReq},
    parse_input, profile,
    queue::{TaskRunner, TickStep},
    world,
};
use crate::voxel_app::Play;
use mw_ui::Action as UiBind;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use winit::event::Ime;
use winit::event_loop::ActiveEventLoop;

impl Play {
    /// 每帧在 `Play` 中驱动代理邮箱与跨帧任务（不阻塞渲染）。
    pub(crate) fn pump_agent(
        &mut self,
        events: &ActiveEventLoop,
        runner: &mut TaskRunner,
        actuate: &mut ActuateRunner,
    ) {
        if !agent::active() {
            return;
        }
        agent::sync_play_clock(self.net.is_some());
        oracle::sync_play_view(
            &self.game,
            &self.vui.ui,
            &self.overlay,
            &self.keys,
            self.net.is_some() && self.host.is_none(),
        );
        let size = self.window.inner_size();
        agent::set_window_size(size.width, size.height);
        agent::poll_shot_timeout();
        let recent = self.overlay.chat.log.recent(self.overlay.chat.log.len(), 0);
        agent::sync_chat(self.game.global_time_ms(), &recent);

        let mut pending_quit = false;
        agent::drain_mailbox(|req| {
            let started = Instant::now();
            let (resp, quit) = self.agent_immediate(req);
            oracle::record_replay_req(req, started.elapsed().as_micros() as u64);
            if quit {
                pending_quit = true;
            }
            resp
        });
        if pending_quit {
            self.save_on_exit();
            events.exit();
            return;
        }

        let now = Instant::now();
        self.step_actuate(now, actuate);
        match runner.tick(now) {
            TickStep::Pending => {}
            TickStep::StartAct => {
                if let Some(act) = runner.current_act().cloned() {
                    self.start_act_inputs(&act);
                }
            }
            TickStep::FinishAct {
                act,
                events_from,
                reply,
            } => {
                self.release_act_inputs(&act);
                let _ = reply.send(json!({
                    "ok": true,
                    "state": self.agent_state_payload(),
                    "events": self.agent_events_since(events_from),
                }));
            }
            TickStep::FinishWait { events_from, reply } => {
                let _ = reply.send(json!({
                    "ok": true,
                    "state": self.agent_state_payload(),
                    "events": self.agent_events_since(events_from),
                }));
            }
            TickStep::FinishFrames { total, reply } => {
                let _ = reply.send(json!({"ok": true, "frames": total}));
            }
            TickStep::PressInteract => {
                self.inject_bind(UiBind::Use, true);
                self.immediate = true;
            }
            TickStep::FinishInteract { reply } => {
                self.inject_bind(UiBind::Use, false);
                let _ = reply.send(json!({
                    "ok": true,
                    "screen": world::screen_name(&self.vui.ui, &self.overlay),
                }));
            }
            TickStep::PollAction { timed_out, reply } => {
                let results = agent::take_action_results();
                if let Some(last) = results.last() {
                    runner.finish_action_wait();
                    let resp = match &last.outcome {
                        Ok(out) => json!({
                            "ok": true,
                            "op": last.op,
                            "accepted": true,
                            "output_bytes": out.len(),
                            "handoff": last.handoff.map(|h| format!("{h:?}")),
                        }),
                        Err(e) => json!({
                            "ok": true,
                            "op": last.op,
                            "accepted": false,
                            "reject": format!("{e:?}"),
                        }),
                    };
                    let _ = reply.send(resp);
                } else if timed_out {
                    let _ = reply.send(agent::err_json("等待 ActionResult 超时"));
                }
            }
            TickStep::PollCommand {
                timed_out,
                before,
                reply,
            } => {
                let mark = before.as_ref().or_else(|| runner.current_command_mark());
                let recent = self.overlay.chat.log.recent(self.overlay.chat.log.len(), 0);
                let lines = mark.map(|m| m.collect_since(&recent)).unwrap_or_default();
                match command_wait::resolve_command_poll(lines, timed_out) {
                    command_wait::PollOutcome::Pending => {}
                    command_wait::PollOutcome::Reply(resp) => {
                        agent::sync_chat(self.game.global_time_ms(), &recent);
                        runner.finish_command_wait();
                        let _ = reply.send(resp);
                    }
                    command_wait::PollOutcome::Timeout(resp) => {
                        agent::sync_chat(self.game.global_time_ms(), &recent);
                        let _ = reply.send(resp);
                    }
                }
            }
        }

        if !runner.busy() && !actuate.busy() {
            if let Some(deferred) = agent::pop_deferred() {
                let started = Instant::now();
                let req = deferred.req.clone();
                self.start_deferred(deferred, runner, actuate);
                oracle::record_replay_req(&req, started.elapsed().as_micros() as u64);
            }
        }
    }

    fn agent_immediate(&mut self, req: &Value) -> (Value, bool) {
        if let Err(e) = profile::check_request(profile::active_profile(), req) {
            return (agent::err_json(e), false);
        }
        let cmd = req.get("cmd").and_then(Value::as_str).unwrap_or("");
        let resp = match cmd {
            "agent.state" => self.agent_state_payload(),
            "agent.ego_state" => ego_state::ego_state_json(
                &self.game,
                &self.vui.ui,
                &self.overlay,
                self.locked,
                !self.locked,
                profile::active_profile(),
            ),
            "agent.widget_act" => self.inject_widget_act(req),
            "agent.think_pause" => self.agent_think_pause(req),
            "agent.inventory" => {
                let mut v = world::inventory_json(&self.vui.ui);
                if let Some(obj) = v.as_object_mut() {
                    crate::agent::scene::append_extra_inv(obj, &self.vui.ui);
                }
                v
            }
            "agent.actors" => crate::agent::scene::actors_json(&self.game, req),
            "agent.drops" => crate::agent::scene::drops_json(&self.game, &self.vui.ui, req),
            "agent.spawn_actor" => {
                crate::agent::scene::spawn_actor_json(&mut self.game, self.net.as_ref(), req)
            }
            "agent.set_blocks" => {
                crate::agent::scene::set_blocks_json(&mut self.game, self.net.as_ref(), req)
            }
            "agent.trials" => crate::agent::scene::trials_json(),
            "agent.look" => match parse::parse_look(req) {
                Ok(LookReq::Angles { yaw, pitch }) => {
                    let look = &mut self.game.player_mut().look;
                    look.yaw = yaw;
                    look.pitch = pitch.clamp(-1.55, 1.55);
                    self.immediate = true;
                    json!({"ok": true, "yaw": look.yaw, "pitch": look.pitch})
                }
                Ok(LookReq::At(at)) => {
                    let (yaw, pitch) = self.apply_look_at(at);
                    json!({"ok": true, "yaw": yaw, "pitch": pitch})
                }
                Err(e) => agent::err_json(e),
            },
            "agent.blocks" => match parse::parse_blocks(req) {
                Ok(r) => world::blocks_json(&self.game, r),
                Err(e) => agent::err_json(e),
            },
            "agent.find" => match parse::parse_find(req) {
                Ok(r) => world::find_json(&self.game, &r),
                Err(e) => agent::err_json(e),
            },
            "agent.window" => world::window_json(&self.vui.ui, &self.overlay),
            "agent.window_click" => self.agent_window_click(req),
            "agent.events" => {
                json!({"ok": true, "events": self.agent_events_since(parse::parse_events(req))})
            }
            "agent.save" => {
                self.save();
                json!({"ok": true})
            }
            "agent.quit" => return (json!({"ok": true, "quitting": true}), true),
            "agent.key" => match parse_input::parse_key_req(req) {
                Ok(kr) => {
                    self.inject_key(&kr);
                    json!({"ok": true})
                }
                Err(e) => agent::err_json(e),
            },
            "agent.mouse" => match parse_input::parse_mouse_req(req) {
                Ok(mr) => {
                    self.inject_mouse(&mr);
                    json!({"ok": true})
                }
                Err(e) => agent::err_json(e),
            },
            "agent.text" => match parse_input::parse_text_req(req) {
                Ok(t) => {
                    self.ime_event(Ime::Commit(t.clone()));
                    agent::push_egui_event(egui::Event::Text(t));
                    self.immediate = true;
                    json!({"ok": true})
                }
                Err(e) => agent::err_json(e),
            },
            "agent.ui" => json!({
                "ok": true,
                "screen": world::screen_name(&self.vui.ui, &self.overlay),
                "elements": agent::ui_snapshot(),
            }),
            other => agent::err_json(format!("未知代理命令：{other}")),
        };
        (resp, false)
    }

    fn agent_think_pause(&mut self, req: &Value) -> Value {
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
        if keep_paused {
            let _ = session
                .sync_wildlife_now()
                .recv_timeout(Duration::from_millis(200));
            self.sync_paused_clock();
        }
        self.immediate = true;
        let phase = if self.overlay.clock.is_day() {
            "day"
        } else {
            "night"
        };
        actuate::think_pause_reply(
            keep_paused,
            paused,
            agent::effective_time_ms(self.game.global_time_ms()) / 50,
            self.overlay.clock.fraction(),
            &self.overlay.clock.text(),
            phase,
        )
    }
}
