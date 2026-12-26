//! 训练架格点姿态与换装。由场景拿当前出口查遮挡，不参与载具求解。

use crate::{Cell, Gate, Impact, Reject, Role, Side, Training};
use mw_coord::{Coord, HORIZONTAL_LIMIT};

/// 水平朝向，北为世界负纵轴，东为正横轴。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heading {
    /// 朝北。
    North,
    /// 朝东。
    East,
    /// 朝南。
    South,
    /// 朝西。
    West,
}

/// 安装基准为左座脚。俯仰、横摇只表示训练场的一格偏移。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pose {
    /// 岸座。
    Shore {
        /// 安装格。
        origin: Cell,
        /// 正前方。
        heading: Heading,
    },
    /// 坡道战车。
    Tank {
        /// 安装格。
        origin: Cell,
        /// 正前方。
        heading: Heading,
        /// 抬头为一，低头为负一，平地为零。
        pitch: i8,
    },
    /// 横摇甲板。
    Ship {
        /// 安装格。
        origin: Cell,
        /// 正前方。
        heading: Heading,
        /// 右舷升为一，左舷升为负一，平稳为零。
        roll: i8,
    },
}

/// 本次查线的三个世界格。单口设备只取左口与观察位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Points {
    /// 左侧低口。
    pub left: Cell,
    /// 右侧高口。
    pub right: Cell,
    /// 高位观察眼。
    pub eye: Cell,
}

/// 换装或变姿未提交，原状态保持不变。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MountError {
    /// 姿态档位超过一格。
    InvalidTilt,
    /// 安装点或采样点越过世界水平边界或坐标溢出。
    OutOfBounds,
    /// 未安装或换了平台种类，须重新安装和领席。
    InstallRequired,
}

fn checked([x, y, z]: Cell) -> Result<Cell, MountError> {
    let range = -HORIZONTAL_LIMIT..=HORIZONTAL_LIMIT;
    if range.contains(&x) && range.contains(&z) {
        Ok([x, y, z])
    } else {
        Err(MountError::OutOfBounds)
    }
}

impl Pose {
    /// 只转局部偏移，再逐轴相加。战车两口随车头升降，高镜向后偏；
    /// 船上两口反向升降，高镜向低舷偏。岸座不倾斜。
    pub fn points(self) -> Result<Points, MountError> {
        let (origin, heading, pitch, roll) = match self {
            Self::Shore { origin, heading } => (origin, heading, 0, 0),
            Self::Tank {
                origin,
                heading,
                pitch,
            } => (origin, heading, pitch, 0),
            Self::Ship {
                origin,
                heading,
                roll,
            } => (origin, heading, 0, roll),
        };
        if !(-1..=1).contains(&pitch) || !(-1..=1).contains(&roll) {
            return Err(MountError::InvalidTilt);
        }
        let [x, y, z] = checked(origin)?;
        let point = |right: Coord, up: Coord, forward: Coord| {
            let (dx, dz) = match heading {
                Heading::North => (right, -forward),
                Heading::East => (forward, right),
                Heading::South => (-right, forward),
                Heading::West => (-forward, -right),
            };
            checked([
                x.checked_add(dx).ok_or(MountError::OutOfBounds)?,
                y.checked_add(up).ok_or(MountError::OutOfBounds)?,
                z.checked_add(dz).ok_or(MountError::OutOfBounds)?,
            ])
        };
        let pitch = Coord::from(pitch);
        let roll = Coord::from(roll);
        Ok(Points {
            left: point(0, 1 + pitch - roll, 0)?,
            right: point(4, 2 + pitch + roll, 0)?,
            eye: point(-roll, 5 - roll, -pitch)?,
        })
    }
}

/// 一个架始终持有原局。换位不重建弹箱、冷却或在飞记录。
#[derive(Debug)]
pub struct Mount {
    training: Training,
    installed: Option<(Pose, Points)>,
}

impl Mount {
    /// 接收一局并撤去旧控制，等待安装。
    pub fn new(training: Training) -> Self {
        let mut mount = Self {
            training,
            installed: None,
        };
        mount.detach();
        mount
    }

    /// 安装或交接，即使原地重装也须重新领席、观测和逐口检查。
    pub fn install(&mut self, pose: Pose) -> Result<Points, MountError> {
        let points = pose.points()?;
        self.detach();
        self.installed = Some((pose, points));
        Ok(points)
    }

    /// 同一载具运动时保留席位与请求序号。换车、换船或移装必须调用
    /// [Self::install]，由场景区分同类载具的身份。
    pub fn update_pose(&mut self, pose: Pose) -> Result<Points, MountError> {
        let (old, points) = self.installed.ok_or(MountError::InstallRequired)?;
        if old == pose {
            return Ok(points);
        }
        let same_platform = match (old, pose) {
            (Pose::Shore { origin: a, .. }, Pose::Shore { origin: b, .. }) => a == b,
            (Pose::Tank { .. }, Pose::Tank { .. }) | (Pose::Ship { .. }, Pose::Ship { .. }) => true,
            _ => false,
        };
        if !same_platform {
            return Err(MountError::InstallRequired);
        }
        let points = pose.points()?;
        self.invalidate_sight();
        self.installed = Some((pose, points));
        Ok(points)
    }

    fn invalidate_sight(&mut self) {
        self.training.observe(None);
        self.training.aim_at(None);
        for side in [Side::Left, Side::Right] {
            self.training.set_gate(side, Gate::Forbidden);
        }
    }

    /// 拆座清空占席与观测。已经出膛的弹继续按原局判靶。
    pub fn detach(&mut self) {
        self.installed = None;
        self.training.replace_seat(Role::Observer, None);
        self.training.replace_seat(Role::Gunner, None);
        self.invalidate_sight();
    }

    /// 当前可用的采样格，拆座后为空。
    pub fn points(&self) -> Option<Points> {
        self.installed.map(|(_, points)| points)
    }

    /// 查账与查询现有训练状态。
    pub fn training(&self) -> &Training {
        &self.training
    }

    /// 仅装好时可操作。权威场景负责用最新采样格更新目视与各口许可。
    pub fn attached_mut(&mut self) -> Option<&mut Training> {
        self.installed.as_ref()?;
        Some(&mut self.training)
    }

    /// 拆座期间也允许靶船移动。
    pub fn set_target(&mut self, target: Option<Cell>) {
        self.training.set_target(target);
    }

    /// 拆座期间仍可推进在飞弹，推进本身不会触发新发射。
    pub fn advance_to(&mut self, tick: u64) -> Result<Vec<Impact>, Reject> {
        self.training.advance_to(tick)
    }
}
