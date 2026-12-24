//! 站点宿主的客户端入口：按位置给站点发命令、读视图。窗口与样板场景都经这里，不直接碰工厂状态。
use crate::game::VoxelGame;

impl VoxelGame {
    /// 发一条玩家意图（研究登记、解锁）。联机时只把意图发给服务端并返回 `None`，结论走聊天栏。
    pub fn player_intent(
        &mut self,
        system: &str,
        verb: &str,
        arg: &str,
    ) -> Result<Option<Vec<u8>>, String> {
        if self.remote_edits.is_some() {
            self.push_remote_use(crate::RemoteCmd::Intent {
                system: system.into(),
                verb: verb.into(),
                arg: arg.into(),
            });
            return Ok(None);
        }
        Err("站点宿主未装配".into())
    }
}
