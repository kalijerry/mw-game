//! `Overlay` 面向宿主的联机延迟、方位条与社交面板读写接口（从 `net_draw.rs` 拆出）。

use super::super::Overlay;
use super::{NetHudState, SocialCmd};

impl Overlay {
    /// 更新本机测得的往返延迟，供 `Tab` 在线玩家表展示。
    pub fn set_net_rtt(&mut self, rtt_ms: u32) {
        self.net
            .get_or_insert_with(NetHudState::connecting)
            .self_rtt_ms = Some(rtt_ms);
    }

    /// 刷新方位指示条的服务端规则开关、本地设置开关与采样列表。
    pub fn set_locator(
        &mut self,
        enabled: bool,
        show_setting: bool,
        samples: Vec<mw_ui::locator_bar::LocatorSample>,
    ) {
        let state = self.net.get_or_insert_with(NetHudState::connecting);
        state.locator_enabled = enabled;
        state.show_locator_bar = show_setting;
        state.locator_samples = samples;
    }

    /// 社交（好友与邀请码）面板是否处于打开状态。
    pub fn social_open(&self) -> bool {
        self.net.as_ref().is_some_and(|n| n.social_open())
    }

    /// 关闭社交面板。
    pub fn close_social(&self) {
        if let Some(net) = &self.net {
            net.social.borrow_mut().open = false;
        }
    }

    /// 载入最新好友列表并打开社交面板。
    pub fn open_social_with(&mut self, friends: mw_ui::social::FriendBook) {
        let state = self.net.get_or_insert_with(NetHudState::connecting);
        let mut social = state.social.borrow_mut();
        social.friends = friends;
        social.friends.sync_online(&self.chat.names.players);
        social.error = None;
        social.open = true;
    }

    /// 取出社交面板待处理的按钮动作。
    pub fn take_social_cmds(&self) -> Vec<SocialCmd> {
        self.net
            .as_ref()
            .map(|n| std::mem::take(&mut n.social.borrow_mut().pending))
            .unwrap_or_default()
    }

    /// 替换社交面板中的好友列表并清空新增输入框。
    pub fn set_social_friends(&self, friends: mw_ui::social::FriendBook) {
        if let Some(net) = &self.net {
            let mut s = net.social.borrow_mut();
            s.friends = friends;
            s.friends.sync_online(&self.chat.names.players);
            s.draft_friend.clear();
        }
    }

    /// 设置社交面板中的错误提示。
    pub fn set_social_error(&self, error: Option<String>) {
        if let Some(net) = &self.net {
            net.social.borrow_mut().error = error;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_ui::social::FriendBook;

    #[test]
    fn friends_follow_roster_events_and_edits_without_a_host_query() {
        let mut overlay = Overlay::new(None);
        let mut book = FriendBook::default();
        book.add("Lin", "").unwrap();
        let counts = |o: &Overlay| o.net.as_ref().unwrap().social.borrow().friends.counts();

        overlay.set_net_roster(7, vec![(2, "lin".into()), (3, String::new())]);
        assert_eq!(overlay.chat.names.players, ["lin"]);
        overlay.open_social_with(book.clone());
        assert_eq!(counts(&overlay), (1, 1));

        // 场景修订号不变也可能有人进出。编辑好友应立即用已有名单。
        overlay.set_net_roster(7, vec![(4, "小溪".into())]);
        assert_eq!(counts(&overlay), (0, 1));
        book.add("小溪", "").unwrap();
        overlay.set_social_friends(book.clone());
        assert_eq!(counts(&overlay), (1, 2));

        overlay.close_social();
        overlay.set_net_roster(7, vec![]);
        overlay.open_social_with(book);
        assert_eq!(counts(&overlay), (0, 2));
    }
}
