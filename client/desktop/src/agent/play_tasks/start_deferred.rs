//! 从 `play_tasks` 拆出：`start_deferred`、`start_agent_command`、`agent_window_click`。

use super::*;

impl Play {
    /// 根据命令类型启动一个跨帧代理任务。
    pub(in super::super) fn start_deferred(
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

    pub(super) fn start_agent_command(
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

    pub(in super::super) fn agent_window_click(&mut self, req: &Value) -> Value {
        let click = match parse::parse_window_click(req) {
            Ok(c) => c,
            Err(e) => return agent::err_json(e),
        };
        let Some(slot) = click.slot else {
            return agent::err_json("桌面端 window_click 需要指定 slot");
        };
        self.game.queue_action(mw_play::Action::Inv(mw_play::InvOp {
            kind: if click.shift { 2 } else { 0 },
            slot,
            slot2: slot,
            button: click.button,
        }));
        self.immediate = true;
        json!({"ok": true, "queued": true, "slot": slot})
    }
}
