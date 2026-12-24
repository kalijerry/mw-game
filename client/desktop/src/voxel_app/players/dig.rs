//! 同步本机与远端玩家正在挖掘的方块裂纹。

use super::Peers;
use crate::voxel_app::view;
use mw_graphics::Renderer;
use mw_net::{DigList, DigMark, NetSession};
use mw_play::VoxelGame;

impl Peers {
    /// 服务端发来的挖掘裂纹名单，整份替换。
    pub(in crate::voxel_app) fn set_digs(&mut self, list: DigList) {
        self.digs = list.into_iter().collect();
    }

    /// 当前可见的其他玩家挖掘裂纹。未连接时为空。
    pub(in crate::voxel_app) fn digs(&self) -> Vec<DigMark> {
        if !self.connected {
            return Vec::new();
        }
        self.digs.values().copied().collect()
    }

    /// 把本机这一帧的挖掘目标交给网络线程；未就绪或停挖时传 `None`。
    pub(in crate::voxel_app) fn send_dig(
        &self,
        game: &VoxelGame,
        session: Option<&NetSession>,
        mark: Option<DigMark>,
    ) {
        let Some(session) = session else {
            return;
        };
        if !self.connected || !game.remote_ready() {
            session.set_dig(None);
            return;
        }
        session.set_dig(mark);
    }

    /// 上报本机这一帧的挖掘目标，并返回供本帧绘制的远端挖掘裂纹副本。
    pub(in crate::voxel_app) fn sync_dig(
        &self,
        game: &VoxelGame,
        session: Option<&NetSession>,
        in_command: bool,
        out: &mw_play::FrameOutput,
    ) -> Vec<DigMark> {
        let mine = (!in_command).then(|| view::local_dig(out, game)).flatten();
        self.send_dig(game, session, mine);
        self.digs()
    }
}

/// 按当前模式把本机与远端玩家的裂纹一并交给渲染器。
pub(in crate::voxel_app) fn draw_cracks(
    gpu: &mut Renderer,
    game: &VoxelGame,
    out: &mw_play::FrameOutput,
    in_command: bool,
    others: &[DigMark],
) {
    if !in_command {
        gpu.add_turned(&view::space_marks(game));
        view::set_cracks(gpu, out, game, others);
    } else {
        view::clear_crack(gpu);
    }
}
