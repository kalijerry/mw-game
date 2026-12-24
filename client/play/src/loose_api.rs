//! 掉落物对外的接口：丢出手里的东西、看世界里的掉落物。

use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_mod_drops::ItemDrop;

impl VoxelGame {
    /// 按 Q：丢出手持格的一件，`whole` 为真（Ctrl+Q）丢出整组。返回是否丢出了东西。
    /// 扣料和落地都归服务端，这里只排一条丢出命令。
    pub fn throw_held(&mut self, s: &mut Survival<'_>, whole: bool) -> bool {
        if self.remote_edits.is_some() {
            return self.send_throw_held(s, whole);
        }
        false
    }

    /// 当前视线编成丢出请求用的两个角度。
    pub fn throw_aim(&self) -> [u16; 2] {
        let look = &self.player().look;
        crate::encode_aim(look.yaw, look.pitch)
    }

    /// 世界里全部的掉落物，渲染每帧读一次。
    pub fn loose_items(&self) -> impl Iterator<Item = &ItemDrop> {
        let local = self.dim.simulation.state().base.loose.all().iter();
        let remote = self
            .remote_life
            .iter()
            .flat_map(|s| s.drops.values().map(|(_, _, drop)| drop));
        local.chain(remote)
    }
}

impl VoxelGame {
    fn send_throw_held(&mut self, s: &Survival<'_>, whole: bool) -> bool {
        let Some(held) = s.inv.held() else {
            return false;
        };
        let aim = self.throw_aim();
        let count = if whole { held.count } else { 1 };
        self.push_remote_use(crate::RemoteCmd::Throw {
            from: crate::FROM_HELD,
            count,
            aim,
        });
        true
    }
}
