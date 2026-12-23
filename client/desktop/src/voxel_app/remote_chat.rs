//! 远端联机模式下的聊天与斜杠命令转发：所有聊天和服务端命令经 [`mw_net::NetSession`] 发往服务端，
//! 绝不走本地 `Overlay::submit` 分支或产生本地副作用。

use super::Play;
use mw_chat::{
    Cheat, Command, Coord as Coordinate, EditCmd, Kind, RingOp, Submitted, TimeOp, TpOther,
    TpTarget, WaypointOp,
};
use mw_net::{ChatKind, PlayerId, SessionEvent};
use mw_play::RemoteSculpt;
use mw_ui::i18n::{tr, tr_args};
use mw_world::{BlockRegistry, Coord};

impl Play {
    /// 聊天框每次打开时装一次补全用的名字，换语言后跟着换。
    pub(super) fn load_chat_names(&mut self) {
        self.overlay.chat.names = mw_chat::Names {
            items: mw_ui::i18n::item_names(self.vui.ui.items()),
            blocks: self.game.block_names(),
            players: std::mem::take(&mut self.overlay.chat.names.players),
        };
    }

    /// 将聊天框排队的联机领地命令（`/team`、`/claim`、`/unclaim`）经服务端命令通道原样发出。
    pub(super) fn forward_remote_claims(&mut self) {
        let Some(session) = self.net.as_ref() else {
            return;
        };
        for line in self.game.take_remote_lines() {
            session.send_server_command(line);
        }
        let points = self.overlay.waypoints.take_outbox();
        for line in self.overlay.take_remote_claims().into_iter().chain(points) {
            session.send_server_command(line);
        }
    }

    /// 远端模式（`self.net.is_some()`）下处理聊天框提交内容。
    pub(crate) fn submit_remote(&mut self, what: Submitted) {
        let Some(session) = self.net.as_ref() else {
            return;
        };
        match what {
            Submitted::Say(text) => session.send_chat(text),
            Submitted::Invalid(err) => self.overlay.say(Kind::Error, err),
            Submitted::Command(cmd) => match cmd {
                Command::Me(text) => session.send_chat_with_kind(ChatKind::Action, text),
                Command::ClearChat => self.overlay.chat.log.clear(),
                Command::Map => self.overlay.map.open = !self.overlay.map.open,
                Command::Minimap(want) => {
                    self.overlay.minimap = want.unwrap_or(!self.overlay.minimap);
                    let key = if self.overlay.minimap {
                        "desk.exec.minimap_on"
                    } else {
                        "desk.exec.minimap_off"
                    };
                    self.overlay.say(Kind::System, tr(key));
                }
                Command::SetBlock { at, block } => {
                    let here = self.game.player().body.pos;
                    let [x, y, z] = block_at(at, here.to_array());
                    match self.game.find_block(&block) {
                        Ok(id) => {
                            let def = self.game.registry().def(id);
                            let name = def.map_or("base:air", |d| d.name.as_str());
                            session.send_server_command(format!("/setblock {x} {y} {z} {name}"));
                        }
                        Err(why) => self.overlay.say(Kind::Error, why),
                    }
                }
                Command::Give { item, count } => {
                    // 中文名和简写在本地换成标准名再发，服务端只认标准名。
                    match self.vui.ui.find_item(&item) {
                        Ok(id) => {
                            let key = &self.vui.ui.items().get(id).key;
                            let name = mw_chat::names::standard_name(key);
                            session.send_server_command(format!("/give {name} {count}"));
                        }
                        Err(why) => self.overlay.say(Kind::Error, why),
                    }
                }
                Command::Tp(TpTarget::Coords(at)) => {
                    let here = self.game.player().body.pos;
                    let [x, y, z] = [
                        at[0].resolve(here.x),
                        at[1].resolve(here.y),
                        at[2].resolve(here.z),
                    ];
                    session.send_server_command(format!("/tp {x} {y} {z}"));
                }
                Command::Tp(TpTarget::Waypoint(name)) => {
                    session.send_server_command(format!("/tp {name}"));
                }
                Command::Kill => session.send_server_command("/kill"),
                // 落点按本机看到的环算，传送仍由服务端核对。
                Command::Ring(RingOp::Go) => match self.game.ring_landing() {
                    Some(at) => {
                        session.send_server_command(format!("/tp {} {} {}", at.x, at.y, at.z));
                    }
                    None => self.overlay.say(Kind::Error, tr("desk.exec.ring_none")),
                },
                Command::Vehicle(None) => {
                    let list = mw_play::spaces::PRESETS.join(" ");
                    let text = tr_args("desk.exec.vehicle_list", &[("list", &list)]);
                    self.overlay.say(Kind::System, text);
                }
                cmd @ Command::Vehicle(Some(_)) if cmd.cheat().is_none() => {
                    self.overlay.say(Kind::Error, tr("play.vehicle.unknown"));
                }
                Command::Dim(Some(id)) => session.send_server_command(format!("/dim {id}")),
                Command::Dim(None) => session.send_server_command("/dim".to_owned()),
                Command::Pos => {
                    let here = self.game.player().body.pos;
                    let c = mw_player::cell_at(here);
                    let yaw = self.game.player().look.yaw;
                    let text = tr_args(
                        "desk.exec.pos",
                        &[
                            ("x", &format!("{:.1}", here.x)),
                            ("y", &format!("{:.1}", here.y)),
                            ("z", &format!("{:.1}", here.z)),
                            ("bx", &c.x.to_string()),
                            ("by", &c.y.to_string()),
                            ("bz", &c.z.to_string()),
                            ("facing", &crate::overlay::facing(yaw)),
                        ],
                    );
                    self.overlay.say(Kind::System, text);
                }
                Command::Time(op) => {
                    let line = match op {
                        TimeOp::Set(t) => format!("/time set {}", t.0),
                        TimeOp::Add(d) => format!("/time add {d}"),
                        TimeOp::Query => "/time query".to_owned(),
                        TimeOp::Freeze(on) => {
                            format!("/time freeze {}", if on { "on" } else { "off" })
                        }
                    };
                    session.send_server_command(line);
                }
                Command::Weather(id) => {
                    session.send_server_command(format!("/weather {id}"));
                }
                Command::Waypoint(op) => {
                    let line = match op {
                        WaypointOp::Add(name) => format!("/waypoint add {name}"),
                        WaypointOp::Remove(name) => format!("/waypoint remove {name}"),
                        WaypointOp::List => "/waypoint list".to_owned(),
                    };
                    session.send_server_command(line);
                }
                Command::Dock(n) => {
                    let pick = n.map_or_else(String::new, |n| format!(" {n}"));
                    session.send_server_command(format!("/dock{pick}"));
                }
                Command::Forceload(op) => session.send_server_command(op.line()),
                Command::Edit(edit) => self.submit_remote_edit(edit),
                Command::Boxlist { import, name } => {
                    self.overlay.boxlist_command(import, &name, &mut self.game);
                }
                // 能不能用由服务端裁决，这里全部列出。
                Command::Help(name) => self.overlay.help(name.as_deref(), true),
                // 切换类指令在本机定好目标值再发。
                Command::Fly(want) => {
                    let on = want.unwrap_or(!self.game.flying());
                    session.send_server_command(Cheat::Fly(Some(on)).line());
                }
                Command::Gravity(want) => {
                    let old = want.unwrap_or(!self.game.old_gravity());
                    session.send_server_command(Cheat::Gravity(Some(old)).line());
                }
                Command::For { who, cmd } => self.submit_for(&who, *cmd),
                Command::TpOther { who, to } => {
                    let to = match to {
                        TpOther::Named(name) => name,
                        TpOther::Coords(at) => {
                            let here = self.game.player().body.pos.to_array();
                            let at: [f64; 3] =
                                std::array::from_fn(|k| at[k].resolve(f64::from(here[k])));
                            format!("{} {} {}", at[0], at[1], at[2])
                        }
                    };
                    session.send_server_command(format!("/tp {who} {to}"));
                }
                other => match other.cheat() {
                    Some(cheat) => session.send_server_command(cheat.line()),
                    None => self.overlay.say(
                        Kind::Error,
                        tr_args("desk.net.cmd_unsupported", &[("cmd", other.name())]),
                    ),
                },
            },
        }
    }

    /// `//` 命令：权杖在本机切换，其余交给服务端。
    fn submit_remote_edit(&mut self, edit: EditCmd) {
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
    pub(super) fn handle_remote_chat_event(&mut self, ev: SessionEvent) {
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

    fn display_remote_chat(&mut self, sender: PlayerId, kind: ChatKind, text: String) {
        match kind {
            ChatKind::Say => {
                let line = tr_args(
                    "desk.net.chat_line",
                    &[("id", &sender.0.to_string()), ("text", &text)],
                );
                self.overlay.say(Kind::Player, line);
            }
            ChatKind::Action => {
                let line = tr_args(
                    "desk.net.chat_action",
                    &[("id", &sender.0.to_string()), ("text", &text)],
                );
                self.overlay.say(Kind::Action, line);
            }
            // 别人对我下的指令：服务端发来指令结果，照自己下的处理。
            ChatKind::System => {
                if !self.overlay.apply_done(&text, &mut self.game) {
                    self.overlay.say(Kind::System, text);
                }
            }
        }
    }
}

/// `/setblock` 落在哪一格：相对坐标以脚下的格为基准。
fn block_at(at: [Coordinate; 3], here: [f64; 3]) -> [Coord; 3] {
    std::array::from_fn(|k| at[k].resolve(here[k].floor()).floor() as Coord)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_block_coordinates_are_sent_as_typed() {
        let parsed = mw_chat::parse("/setblock 5000000000 ~1 -3000000000 stone");
        let Ok(Command::SetBlock { at, .. }) = parsed else {
            panic!("{parsed:?}");
        };
        let got = block_at(at, [0.5, 64.0, 0.5]);
        assert_eq!(got, [5_000_000_000, 65, -3_000_000_000]);
    }
}
