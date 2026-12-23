//! 联机页交来的登录请求：支持按地址直连或按房间码（先打洞后中继），认证通过就进服，否则把原因显示在标题页。

use super::{super::shell::Launch, TitleScene};
use mw_ui::TitleAction;

impl TitleScene {
    pub(super) fn join(&mut self, action: TitleAction) -> Option<Launch> {
        let TitleAction::ConnectServer {
            addr,
            room_code,
            relay_addr,
            name,
            password,
            invite,
            register,
            mode,
        } = action
        else {
            return None;
        };
        match super::super::remote::enter(
            &addr,
            &room_code,
            &relay_addr,
            &name,
            &password,
            &invite,
            register,
            mode,
        ) {
            Ok((cfg, tunnel)) => Some(Launch::Remote(Box::new((cfg, tunnel)))),
            Err(err) => {
                self.push_toast(err, mw_ui::NoticeLevel::Error);
                None
            }
        }
    }
}
