//! 同一片水域的格子输入。每次确认都重新查观察位和两个出口。

use super::{finish, Step};
use crate::{
    assembly::{Kit, Layout},
    mount::{Heading, Mount, Pose},
    sight::{gate, visible, Voxel},
    Aim, Cell, Device, Policy, Reject, Role, Seat, Select, Side, Training,
};

const TARGET: Cell = [12, 1, -16];
const LOW: Cell = [3, 1, -4];

/// 八发标准局的岸座。
pub const QUAY: Pose = Pose::Shore {
    origin: [0; 3],
    heading: Heading::North,
};

/// 在相同靶位放置不同的障碍物。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Obstacle {
    /// 开阔水面。
    Clear,
    /// 一格高的矮墙。
    Wall,
    /// 隔断目视的岛脊。
    Island,
    /// 货列经过时封锁轨道，不阻断高处目视。
    Train,
}

impl Obstacle {
    fn voxel(self, cell: Cell) -> Voxel {
        match self {
            Self::Wall if cell == LOW => Voxel::Solid,
            Self::Train if cell == LOW => Voxel::Forbidden,
            Self::Island
                if cell[2] == -8 && (0..=12).contains(&cell[0]) && (0..=6).contains(&cell[1]) =>
            {
                Voxel::Solid
            }
            _ => Voxel::Air,
        }
    }
}

/// 仰起车头一格，低口越过墙顶。
pub const TANK: Pose = Pose::Tank {
    origin: [0; 3],
    heading: Heading::North,
    pitch: 1,
};

/// 船左移四格、左舷升起，原来挡左侧的同一堵墙现在正对右口。
pub const SHIP: Pose = Pose::Ship {
    origin: [-4, 0, 0],
    heading: Heading::North,
    roll: -1,
};

pub(super) struct Station {
    kit: Kit,
    mount: Mount,
}

impl Station {
    pub(super) fn new(layout: Layout, pose: Pose) -> Result<(Self, Seat, Seat), Reject> {
        let mut kit = Kit::new();
        kit.build(layout).map_err(|_| Reject::InvalidSetup)?;
        let mut mount = Mount::new(kit.eight_rounds().map_err(|_| Reject::InvalidSetup)?);
        mount.install(pose).map_err(|_| Reject::InvalidSetup)?;
        let t = mount.attached_mut().ok_or(Reject::InvalidSetup)?;
        let observer = t.take_seat(Role::Observer);
        let gunner = t.take_seat(Role::Gunner);
        Ok((Self { kit, mount }, observer, gunner))
    }

    pub(super) fn refresh(
        &mut self,
        obstacle: Obstacle,
        manual: Option<Side>,
    ) -> Result<&mut Training, Reject> {
        let mut points = self.mount.points().ok_or(Reject::InvalidSetup)?;
        let t = self.mount.attached_mut().ok_or(Reject::InvalidSetup)?;
        if t.device() == Device::Handheld {
            // 手持练习器随人走到高处，只有一口，沿用左槽记账。
            points.left = points.eye;
        }
        let query = |cell| obstacle.voxel(cell);
        let seen = visible(points.eye, TARGET, query);
        let gates = [points.left, points.right].map(|p| gate(p, TARGET, query));
        self.kit
            .apply_gates(t, gates)
            .map_err(|_| Reject::InvalidSetup)?;
        t.set_target(Some(TARGET));
        t.observe(seen.then_some(TARGET));
        // 手瞄只看当前出口。高镜更新观察员的目视，不能刷新炮手直瞄。
        t.aim_at(manual.and_then(|side| {
            let point = match side {
                Side::Left => points.left,
                Side::Right => points.right,
            };
            visible(point, TARGET, query).then_some(TARGET)
        }));
        Ok(t)
    }
}

/// 另开一局，只试一次点名与逐口确认。每次调用都从同一箱器材与八发库存开始。
/// 看不见船时保留失观结果。点名和手瞄均不能跳过实际出口的检查。
pub fn trial(layout: Layout, pose: Pose, obstacle: Obstacle) -> Result<Step, Reject> {
    let (mut station, observer, gunner) = Station::new(layout, pose)?;
    let t = station.refresh(obstacle, None)?;
    let aim = match t.designate(observer) {
        Ok(mark) => Aim::Marked(mark),
        // 无人提供手瞄格。确认仍经过逐口检查，两侧都返回失观。
        Err(Reject::NoSight) => Aim::Direct,
        Err(e) => return Err(e),
    };
    let shot = t.fire(gunner, 1, aim, Select::Both, Policy::Ready);
    finish(t, Some(shot), None)
}
