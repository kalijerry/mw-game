//! 好友列表持久化与房主临时房间邀请码面板联动（零外部中心账号平台）。

use super::Play;
use crate::overlay::SocialCmd;
use mw_ui::i18n::{tr, tr_args};
use mw_ui::social::{FriendBook, InviteView};
use std::path::PathBuf;

/// 本地好友列表文件路径，与设置文件同目录。
fn friends_file() -> Option<PathBuf> {
    Some(crate::storage::directory().ok()?.join("friends.txt"))
}

fn load_friends() -> FriendBook {
    friends_file()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|raw| FriendBook::decode_text(&raw))
        .unwrap_or_default()
}

fn save_friends(book: &FriendBook) -> Result<(), String> {
    let path = friends_file().ok_or_else(|| "storage directory unavailable".to_owned())?;
    std::fs::write(path, book.encode_text()).map_err(|e| e.to_string())
}

impl Play {
    /// 每帧同步好友在线状态、房主邀请码列表并执行面板按钮动作。
    pub(super) fn sync_social(&mut self) {
        let Some(net) = self.overlay.net.as_mut() else {
            return;
        };
        let mut social = net.social.borrow_mut();
        if social.friends.entries().is_empty()
            && !social.open
            && self.overlay.chat.names.players.is_empty()
        {
            return;
        }
        let mut online_names: Vec<String> = net
            .players
            .iter()
            .map(|(_, n)| n.clone())
            .filter(|n| !n.is_empty())
            .collect();
        if let Some(host) = &self.host {
            online_names.extend(host.lan_players());
        }
        social.friends.sync_online(&online_names);
        social.is_host = self.host.is_some();
        social.lan_open = self.host.as_ref().is_some_and(|h| h.lan_port().is_some());
        social.invites = self
            .host
            .as_mut()
            .map(|h| {
                h.active_invites()
                    .into_iter()
                    .map(|(rec, remaining_secs)| InviteView {
                        code: rec.code,
                        remaining_secs,
                        uses_left: rec.uses_left,
                    })
                    .collect()
            })
            .unwrap_or_default();
        drop(social);

        let cmds = self.overlay.take_social_cmds();
        for cmd in cmds {
            self.run_social_cmd(cmd);
        }
    }

    /// 打开好友与邀请码面板时先刷新本地好友文件。
    pub(super) fn open_social_panel(&mut self) {
        let loaded = load_friends();
        self.overlay.open_social_with(loaded);
        self.sync_cursor();
    }

    fn run_social_cmd(&mut self, cmd: SocialCmd) {
        match cmd {
            SocialCmd::AddFriend(name) => {
                let mut book = load_friends();
                match book.add(&name, "") {
                    Ok(_) => {
                        if let Err(e) = save_friends(&book) {
                            self.overlay.set_social_error(Some(e));
                        } else {
                            self.overlay.set_social_friends(book);
                            self.overlay.set_social_error(None);
                        }
                    }
                    Err(key) => self.overlay.set_social_error(Some(tr(key))),
                }
            }
            SocialCmd::RemoveFriend(name) => {
                let mut book = load_friends();
                if book.remove(&name) {
                    if let Err(e) = save_friends(&book) {
                        self.overlay.set_social_error(Some(e));
                    } else {
                        self.overlay.set_social_friends(book);
                    }
                }
            }
            SocialCmd::GenerateInvite => {
                let Some(host) = &mut self.host else {
                    return;
                };
                match host.generate_invite() {
                    Ok(rec) => {
                        self.overlay.clipboard = Some(rec.code.clone());
                        self.push_notice(tr_args(
                            "ui.social.invite_copied",
                            &[("code", &rec.code)],
                        ));
                        self.overlay.set_social_error(None);
                    }
                    Err(_) => {
                        self.overlay
                            .set_social_error(Some(tr("ui.social.invite_full")));
                    }
                }
            }
            SocialCmd::RevokeInvite(code) => {
                if let Some(host) = &mut self.host {
                    if host.revoke_invite(&code) {
                        self.push_notice(tr("ui.social.invite_revoked"));
                    }
                }
            }
            SocialCmd::RevokeAllInvites => {
                if let Some(host) = &mut self.host {
                    host.revoke_all_invites();
                    self.push_notice(tr("ui.social.invite_revoked_all"));
                }
            }
            SocialCmd::CopyText(code) => {
                self.overlay.clipboard = Some(code.clone());
                self.push_notice(tr_args("ui.social.invite_copied", &[("code", &code)]));
            }
        }
    }
}
