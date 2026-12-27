//! 联机每帧要发给会话的东西。
use super::Play;

impl Play {
    /// 进场指令只发一次。服务端认了本机位置之后才能调用。
    pub(in crate::voxel_app) fn send_entry_commands(&mut self) {
        let Some(session) = self.net.as_ref() else {
            return;
        };
        for line in self.entry_commands.drain(..) {
            session.send_server_command(line);
        }
    }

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
