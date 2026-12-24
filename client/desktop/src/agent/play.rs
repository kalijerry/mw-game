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
mod agent_immediate;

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
}
