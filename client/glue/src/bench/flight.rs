//! 将固定飞行轨迹接进与加载基准相同的进程内会话。

use super::{open_world, World};
use mw_play::{FrameOutput, Mode, VoxelGame};
use mw_player::{Carried, FrameInput};
use mw_stream::StreamConfig;
use std::path::Path;

/// 可逐帧指定飞行位姿的无图形基准会话。
pub struct FlightWorld(World);

impl FlightWorld {
    /// 用现有加载基准的宿主打开新的会话。
    pub fn open(dir: &Path, view: StreamConfig) -> Result<Self, String> {
        open_world(dir, view).map(Self)
    }

    /// 读取当前已装入客户端的世界和区块流状态。
    pub fn game(&self) -> &VoxelGame {
        &self.0.game
    }

    /// 通过真实服务端指令进入旁观模式，保证地形差异不改变路线。
    pub fn spectate(&self) {
        self.0.net.server_command("/gamemode spectator".into());
    }

    /// 收取权威快照、推进实际游戏帧并上报位姿。指定轨迹位姿时冻结角色物理。
    pub fn frame(&mut self, dt: f32, pose: Option<Carried>) -> Result<FrameOutput, String> {
        let World {
            net,
            game,
            items,
            inv,
            ..
        } = &mut self.0;
        let corrections = net.corrections;
        net.receive(game, items, inv);
        if let Some(reason) = &net.lost {
            return Err(format!("基准会话断开：{reason}"));
        }
        if pose.is_some() && (corrections != net.corrections || !game.remote_ready()) {
            return Err(format!(
                "权威服务未接受飞行轨迹，位置修正总数 {}",
                net.corrections
            ));
        }
        let step = if let Some(pose) = pose {
            if game.remote_mode() != Some(Mode::Spectator) {
                return Err("飞行轨迹需要权威旁观模式".into());
            }
            game.set_noclip(true);
            game.player_mut().carry(pose);
            0.0
        } else {
            dt
        };
        let out = game.frame(&FrameInput::default(), step);
        net.send(game, dt);
        Ok(out)
    }
}
