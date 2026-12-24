//! 从 `play` 拆出：`agent_immediate`、`agent_think_pause`。

use super::*;

impl Play {
    pub(super) fn agent_immediate(&mut self, req: &Value) -> (Value, bool) {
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
