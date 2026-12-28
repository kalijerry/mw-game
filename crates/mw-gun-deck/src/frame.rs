//! 炮手的意图和权威快照。座圈在附着空间内，飞弹和落点在维度世界里。

use mw_gunnery::{Caliber, Facing, Flight, Mount, Pose};
use mw_world::Coord;

/// 对哪一座炮下令。由宿主核实玩家、距离、权限和实际炮塔。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GunOrder {
    /// 附着空间。
    pub space: u32,
    /// 座圈。
    pub ring: [Coord; 3],
    /// 操作。
    pub action: GunAction,
}

/// 只能请求操作，不能指定弹道或命中结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GunAction {
    /// 目标角度，单位毫度。
    Aim {
        /// 相对炮管静止方向的回转角。
        yaw: i32,
        /// 仰角。
        pitch: i32,
    },
    /// 从背包中选择弹种，开火成功时才实际消耗。
    Load {
        /// 真为高爆弹，假为穿甲弹。
        he: bool,
    },
    /// 退弹。
    Unload,
    /// 按实际角度开火。
    Fire,
}

/// 同一维度在某一步的舰炮全量快照。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GunFrame {
    /// 维度名。
    pub dim: String,
    /// 游戏时间对应的舰炮步数。
    pub step: u64,
    /// 附近的炮塔。
    pub turrets: Vec<GunState>,
    /// 在飞的炮弹。
    pub shells: Vec<Shot>,
    /// 最近的落点，可能在多帧中重复。
    pub events: Vec<Strike>,
}

/// 一座炮塔的实况。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GunState {
    /// 附着空间。
    pub space: u32,
    /// 座圈。
    pub ring: [Coord; 3],
    /// 回转角，毫度。
    pub yaw: i32,
    /// 仰角，毫度。
    pub pitch: i32,
    /// 0 空膛、1 穿甲、2 高爆。
    pub breech: u8,
    /// 剩余装填步数。
    pub left: u32,
    /// 是否为重炮。
    pub heavy: bool,
    /// 炮管静止方位，毫度。
    pub facing: i32,
    /// 炮管节数。
    pub barrel: u32,
}

impl GunState {
    /// 按当前附着空间姿态预画，和实际开火共用出膛点、初速和随船速度。
    #[must_use]
    pub fn launch(&self, pose: Pose) -> Option<Flight> {
        let caliber = if self.heavy {
            Caliber::Heavy
        } else {
            Caliber::Light
        };
        let facing = [Facing::PosX, Facing::PosZ, Facing::NegX, Facing::NegZ]
            .into_iter()
            .find(|f| f.yaw() == self.facing)?;
        let mount = Mount::preview(caliber, facing, self.barrel)?;
        let spec = caliber.spec();
        if !(-spec.half_arc..=spec.half_arc).contains(&self.yaw)
            || !(spec.min_pitch..=spec.max_pitch).contains(&self.pitch)
        {
            return None;
        }
        let pose = pose.carry(&Pose {
            at: self.ring.map(|v| v as f64),
            ..Pose::REST
        });
        Some(mount.launch(pose, self.yaw, self.pitch))
    }
}

/// 在飞炮弹。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shot {
    /// 本次运行中递增的炮弹编号。
    pub id: u64,
    /// 世界位置。
    pub at: [f64; 3],
    /// 世界速度，格每秒。
    pub velocity: [f64; 3],
    /// 是否为重炮弹。
    pub heavy: bool,
}

/// 按炮弹编号和种类去重的落点。穿甲弹入水后还可命中。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Strike {
    /// 炮弹编号。
    pub id: u64,
    /// 结算步数。
    pub step: u64,
    /// 世界位置。
    pub at: [f64; 3],
    /// 0 落水、1 地形、2 船体。
    pub kind: u8,
    /// 命中船体时的附着空间，其余为零。
    pub space: u32,
}
