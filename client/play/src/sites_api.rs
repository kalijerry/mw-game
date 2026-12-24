//! 站点宿主的客户端入口：按位置给站点发命令、读视图。窗口与样板场景都经这里，不直接碰工厂状态。
use crate::game::VoxelGame;
use mw_world::BlockPos;

impl VoxelGame {
    /// 发一条玩家意图（研究登记、解锁）。`held` 按格号给出本机背包里的物品键。
    /// 联机时只把意图发给服务端并返回 `None`，结论走聊天栏；单机就地按同一份翻译执行。
    pub fn player_intent(
        &mut self,
        system: &str,
        verb: &str,
        arg: &str,
        held: impl Fn(u16) -> Option<String>,
    ) -> Result<Option<Vec<u8>>, String> {
        if self.remote_edits.is_some() {
            self.push_remote_use(crate::RemoteCmd::Intent {
                system: system.into(),
                verb: verb.into(),
                arg: arg.into(),
            });
            return Ok(None);
        }
        let (target, text) = mw_packs::translate_intent(system, verb, arg, held)?;
        self.site_system_command(target, crate::actions::LOCAL_PLAYER, &text)
            .map(Some)
    }
}

impl VoxelGame {
    pub fn arm_card(&self, pos: BlockPos) -> Option<(bool, Option<&'static str>)> {
        let factory = self.dim.simulation.state().factory.as_ref()?;
        mw_packs::arm_card(factory.sites.as_ref()?.sim(), [pos.x, pos.y, pos.z])
    }
}

impl VoxelGame {
    pub fn charger_stock(&mut self, pos: BlockPos) -> Option<[u32; 4]> {
        let f = self
            .dim
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)?
            .factory
            .as_mut()?;
        mw_packs::charger_stock(f.sites.as_ref()?.sim(), [pos.x, pos.y, pos.z])
    }
}

impl VoxelGame {
    pub fn site_system_command(
        &mut self,
        target: &str,
        player: u64,
        text: &str,
    ) -> Result<Vec<u8>, String> {
        let sites = self
            .dim
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)
            .and_then(|s| s.factory.as_mut())
            .and_then(|f| f.sites.as_mut())
            .ok_or("站点宿主未装配")?;
        sites.system_command(target, player, text)
    }
}
