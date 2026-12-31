//! 联机时指定别的玩家的指令。

use super::Play;
use mw_chat::{Command, Kind};

impl Play {
    /// 对指定玩家的指令：拼成服务端的写法发出去。
    pub(super) fn submit_for(&mut self, who: &str, cmd: Command) {
        let line = match cmd {
            Command::Give { item, count, tags } => match self.vui.ui.find_item(&item) {
                Ok(id) => {
                    let name = mw_chat::names::standard_name(&self.vui.ui.items().get(id).key);
                    let tail = if tags.is_empty() {
                        String::new()
                    } else {
                        format!(" {}", tags.join(" "))
                    };
                    format!("/give {who} {name} {count}{tail}")
                }
                Err(why) => return self.overlay.say(Kind::Error, why),
            },
            Command::Kill => format!("/kill {who}"),
            Command::Heal(n) => {
                let amount = n.map_or_else(String::new, |n| format!(" {n}"));
                format!("/heal {who}{amount}")
            }
            cmd => match cmd.cheat() {
                Some(cheat) => format!("{} {who}", cheat.line()),
                None => return,
            },
        };
        if let Some(session) = &self.net {
            session.send_server_command(line);
        }
    }
}
