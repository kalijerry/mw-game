//! 联机载具和机器动静在会话和游戏之间的传递。
use super::Play;

impl Play {
    /// 每帧一次：把按键和手里已有的载具交给会话。
    pub(super) fn ask_vehicles(&self) {
        if let Some(session) = &self.net {
            session.ask_vehicles(self.game.vehicle_ask());
            session.steer(self.game.helm_ask());
        }
    }

    /// 到时间就问一次看得见的机器在不在转。
    #[cfg(feature = "factory")]
    pub(super) fn ask_motions(&mut self) {
        if let Some(session) = &self.net {
            if let Some(cells) = self.game.motion_ask(mw_net::MAX_MOTIONS) {
                session.ask_motions(cells);
            }
        }
    }
}
