//! 局内造型分享、接收与屏蔽的本地快捷命令（`//outfit share|receive|block|unblock`）。
use super::Play;

impl Play {
    /// 拦截 `//outfit` 本地命令，不发给聊天频道，也不泄露屏蔽名单给远端。
    pub(super) fn try_outfit_chat(&mut self, submitted: &mw_chat::Submitted) -> bool {
        if !matches!(submitted, mw_chat::Submitted::Invalid(_)) {
            return false;
        }
        let Some(raw) = self
            .overlay
            .chat
            .line
            .last_submitted()
            .map(str::trim)
            .map(str::to_owned)
        else {
            return false;
        };
        let parts: Vec<&str> = raw.split_ascii_whitespace().collect();
        let Some((&cmd, rest)) = parts.split_first() else {
            return false;
        };
        if !cmd.eq_ignore_ascii_case("//outfit") {
            return false;
        }
        match rest {
            ["share", "on"] => {
                let local_id = self.moving.current_outfit_id().to_owned();
                self.peers
                    .set_share_outfit(true, &self.game, &local_id, self.net.as_ref());
                self.push_notice("已开启本服造型分享".to_string());
                true
            }
            ["share", "off"] => {
                let local_id = self.moving.current_outfit_id().to_owned();
                self.peers
                    .set_share_outfit(false, &self.game, &local_id, self.net.as_ref());
                self.push_notice("已关闭本服造型分享".to_string());
                true
            }
            ["receive", "on"] => {
                let _ = self.peers.set_receive_outfits(true, self.net.as_ref());
                self.push_notice("已开启远端造型接收".to_string());
                true
            }
            ["receive", "off"] => {
                for id in self.peers.set_receive_outfits(false, self.net.as_ref()) {
                    self.moving.clear_remote_outfit_history(id);
                }
                self.push_notice("已关闭远端造型接收".to_string());
                true
            }
            ["block", raw_id] => {
                let Ok(id) = raw_id.parse::<u64>() else {
                    return false;
                };
                if self.peers.block_outfit_player(id) {
                    self.moving.clear_remote_outfit_history(id);
                }
                self.push_notice(format!("已屏蔽玩家 {id} 的远端造型"));
                true
            }
            ["unblock", raw_id] => {
                let Ok(id) = raw_id.parse::<u64>() else {
                    return false;
                };
                let _ = self.peers.unblock_outfit_player(id, self.net.as_ref());
                self.push_notice(format!("已解除屏蔽玩家 {id} 的远端造型"));
                true
            }
            _ => false,
        }
    }
}
