//! 决策结果。

use mw_gunnery::{Ammo, Angle, CommandError, FireError, Gunnery, Hull, ShellId, TurretId};

/// 车钟。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Telegraph {
    /// 倒车。
    Astern,
    /// 停车。
    #[default]
    Stop,
    /// 慢进。
    Slow,
    /// 半速。
    Half,
    /// 全速。
    Full,
}

impl Telegraph {
    /// 按剩余动力限制前进车钟。动力不足慢进时仍可用最低一档。
    pub(crate) fn limited(self, mobility: f64) -> Self {
        match self {
            Self::Stop | Self::Astern => self,
            _ if mobility <= 0.0 => Self::Stop,
            _ if mobility < 0.65 => Self::Slow,
            Self::Full if mobility < 1.0 => Self::Half,
            _ => self,
        }
    }

    /// 对应的油门，`-1` 到 `1`。
    #[must_use]
    pub const fn throttle(self) -> f32 {
        match self {
            Self::Astern => -0.5,
            Self::Stop => 0.0,
            Self::Slow => 0.35,
            Self::Half => 0.65,
            Self::Full => 1.0,
        }
    }
}

/// 对一座炮塔的指令。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GunOrder {
    /// 开火。
    Fire(TurretId),
    /// 装填。
    Load(TurretId, Ammo),
    /// 退弹换弹种。
    Unload(TurretId),
    /// 转向。
    Aim {
        /// 炮塔。
        turret: TurretId,
        /// 相对静止朝向的回转角。
        yaw: Angle,
        /// 仰角。
        pitch: Angle,
    },
}

/// 一次决策。车钟和舵保持到下一次决策；炮塔指令只执行一次。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Orders {
    /// 车钟。
    pub telegraph: Telegraph,
    /// 舵，`-1`（左满舵）到 `1`（右满舵）。
    pub rudder: f32,
    /// 按顺序执行的炮塔指令。
    pub guns: Vec<GunOrder>,
}

impl Orders {
    /// 按顺序交给舰炮规则，返回打出去的弹。被拒的指令（例如炮口被本舰挡住）跳过。
    pub fn man_guns(&self, gunnery: &mut Gunnery, hull: &dyn Hull) -> Vec<(TurretId, ShellId)> {
        let mut fired = Vec::new();
        for order in &self.guns {
            // 指令是照本次看到的炮塔现状给的，被拒说明现状已经变了，下次决策自然改正。
            let _: Result<(), CommandError> = match *order {
                GunOrder::Fire(id) => {
                    let shot: Result<ShellId, FireError> = gunnery.fire(id, hull);
                    fired.extend(shot.ok().map(|shell| (id, shell)));
                    Ok(())
                }
                GunOrder::Load(id, ammo) => gunnery.load(id, ammo),
                GunOrder::Unload(id) => gunnery.unload(id),
                GunOrder::Aim { turret, yaw, pitch } => gunnery.aim(turret, yaw, pitch),
            };
        }
        fired
    }
}
