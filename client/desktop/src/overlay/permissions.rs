//! 能不能用作弊类命令和飞行。

use super::Overlay;

impl Overlay {
    /// 当前是否允许作弊类命令和飞行：创造模式，或作弊开关打开。
    pub fn may_cheat(&self, creative: bool) -> bool {
        creative || self.cheats
    }

    /// 每帧一次：按当前权限同步飞行许可、旁观穿墙和聊天补全范围。
    pub fn sync_permissions(&mut self, game: &mut mw_play::VoxelGame, creative: bool) {
        let ok = self.may_cheat(creative);
        let spectator = game.remote_mode() == Some(crate::survival::Mode::Spectator)
            || self.death_ui.mode.get() == crate::survival::Mode::Spectator;
        game.set_noclip(spectator);
        game.allow_flight(ok || self.remote_fly || game.omni_flight() || spectator);
        game.set_sculpt_allowed(ok && !spectator);
        // 联机时能不能用由服务端判，补全不藏。
        self.chat.restrict_privileged = !ok && self.net.is_none();
    }
}
