//! 从 `remote_chat` 拆出：`submit_remote_edit`、`handle_remote_chat_event`、`display_remote_chat` 等。

use super::*;

/// `/setblock` 落在哪一格：相对坐标以脚下的格为基准。
pub(super) fn block_at(at: [Coordinate; 3], here: [f64; 3]) -> [Coord; 3] {
    std::array::from_fn(|k| at[k].resolve(here[k].floor()).floor() as Coord)
}

impl Play {
    /// `//` 命令：权杖在本机切换，其余交给服务端。
    pub(super) fn submit_remote_edit(&mut self, edit: EditCmd) {
        let here = self.game.player().body.pos.to_array();
        let origin = here.map(|v| v.floor() as Coord);
        let request = crate::overlay::sculpt_request(edit, origin);
        let line = match self.game.remote_sculpt(request) {
            RemoteSculpt::Local(Ok(done)) => return self.overlay.say(Kind::System, done),
            RemoteSculpt::Local(Err(why)) => return self.overlay.say(Kind::Error, why),
            RemoteSculpt::Send(line) => line,
        };
        let typed = || self.overlay.chat.line.last_submitted().map(str::to_owned);
        if let (Some(line), Some(session)) = (line.or_else(typed), self.net.as_ref()) {
            session.send_server_command(line);
        }
    }

    /// 处理后台联机线程收到的聊天广播、聊天错误和服务端命令回执事件。
    pub(in super::super) fn handle_remote_chat_event(&mut self, ev: SessionEvent) {
        match ev {
            SessionEvent::ChatMessage {
                sender, kind, text, ..
            } => self.display_remote_chat(sender, kind, text),
            SessionEvent::ChatErr { error } => {
                self.overlay.say(
                    Kind::Error,
                    tr_args("desk.net.chat_err", &[("error", &error)]),
                );
            }
            SessionEvent::ServerCommandResult { ok, message, .. } => {
                if !ok {
                    let message = crate::overlay::server_words(&message).unwrap_or(message);
                    self.overlay.say(Kind::Error, message.clone());
                    self.push_notice(tr_args("desk.net.cmd_err", &[("error", &message)]));
                // `/tick` 的回执不上聊天栏，屏幕角上已经写着停住了。
                } else if !message.starts_with("tick ")
                    && !self.overlay.apply_done(&message, &mut self.game)
                {
                    self.overlay.say(Kind::System, message);
                }
            }
            _ => {}
        }
    }

    pub(super) fn display_remote_chat(&mut self, sender: PlayerId, kind: ChatKind, text: String) {
        match kind {
            ChatKind::Say => {
                if let Some(shared) = mw_mod_waypoints::parse_share(&text) {
                    let line = self.overlay.format_shared_chat_line(sender.0, &shared);
                    self.overlay.receive_shared_waypoint(sender.0, shared);
                    self.overlay.say(Kind::System, line);
                    return;
                }
                let line = tr_args(
                    "desk.net.chat_line",
                    &[
                        ("name", &self.overlay.player_name(sender.0)),
                        ("text", &text),
                    ],
                );
                self.overlay.say(Kind::Player, line);
            }
            ChatKind::Action => {
                let line = tr_args(
                    "desk.net.chat_action",
                    &[
                        ("name", &self.overlay.player_name(sender.0)),
                        ("text", &text),
                    ],
                );
                self.overlay.say(Kind::Action, line);
            }
            // 别人对我下的指令：服务端发来指令结果，照自己下的处理。
            ChatKind::System => {
                let size = self.window.inner_size();
                let scale = self.window.scale_factor() as f32;
                let logical = (size.width as f32 / scale, size.height as f32 / scale);
                if self.overlay.handle_realm_relink_notice(&text) {
                    self.sync_cursor();
                    return;
                }
                if let Some((pos, view)) = parse_cartography_ui(&text) {
                    self.game.set_cartography_table_pos(Some(pos));
                    if self.vui.ui.ui.cartography_open() {
                        self.vui.ui.ui.set_cartography_view(view);
                    } else {
                        self.vui.ui.ui.open_cartography(view);
                        self.sync_cursor();
                    }
                    return;
                }
                if self.overlay.handle_factory_victory_notice(&text, logical)
                    || self.overlay.handle_edition_victory_notice(&text, logical)
                {
                    if self.overlay.victory_open() {
                        self.sync_cursor();
                    }
                    return;
                }
                if !self.overlay.apply_done(&text, &mut self.game) {
                    self.overlay.say(Kind::System, text);
                }
            }
        }
    }
}

fn parse_cartography_ui(text: &str) -> Option<([mw_world::Coord; 3], mw_ui::CartographyView)> {
    let raw = text.strip_prefix("cartography_ui:")?;
    let parts: Vec<&str> = raw.split('|').collect();
    if parts.len() != 11 {
        return None;
    }
    let pos = [
        parts[0].parse().ok()?,
        parts[1].parse().ok()?,
        parts[2].parse().ok()?,
    ];
    let map_id: u64 = parts[3].parse().ok()?;
    let view = mw_ui::CartographyView {
        map_id: (map_id > 0).then_some(map_id),
        scale: parts[4].parse().ok()?,
        locked: parts[5] == "1",
        banner_count: parts[6].parse().ok()?,
        explored_pixels: parts[7].parse().ok()?,
        has_paper: parts[8] == "1",
        has_empty_map: parts[9] == "1",
        has_glass_pane: parts[10] == "1",
    };
    Some((pos, view))
}
