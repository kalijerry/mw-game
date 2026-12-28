//! 开火：检查炮膛和本船遮挡，把膛里的弹变成在飞的炮弹。

use crate::angle::direction;
use crate::flight::Flight;
use crate::gunnery::{Breech, Gunnery, Shell, ShellId, TurretId};
use crate::march::march;
use crate::point::WorldPoint;
use crate::scene::Hull;
use mw_coord::Coord;

/// 炮口前多远内有本船方块就不许开火。
const INTERLOCK: f64 = 96.0;

/// 开不了火的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FireError {
    /// 没有这座炮塔。
    NoTurret,
    /// 给的不是炮塔所在的船。
    WrongHull,
    /// 没装填好。
    NotLoaded,
    /// 炮管前方是本船的方块。
    Blocked,
}

impl Gunnery {
    /// 按炮塔此刻的实际角度开火（不必等转到位）。
    ///
    /// # Errors
    ///
    /// 未装填或被本船挡住时返回 [`FireError`]，弹仍留在膛里。
    pub fn fire(&mut self, id: TurretId, hull: &dyn Hull) -> Result<ShellId, FireError> {
        let turret = self.turrets.get_mut(&id).ok_or(FireError::NoTurret)?;
        if turret.hull != hull.id() {
            return Err(FireError::WrongHull);
        }
        let (Breech::Loaded(_), Some(round)) = (turret.breech, turret.chambered()) else {
            return Err(FireError::NotLoaded);
        };
        let mount = turret.mount;
        let dir = direction(mount.facing().yaw() + turret.yaw, turret.pitch);
        let pivot = mount.pivot();
        let ahead = dir.map(|d| d * INTERLOCK);
        if march(pivot, ahead, |c| !mount.owns(c) && hull.solid(c)).is_some() {
            return Err(FireError::Blocked);
        }
        let flight = mount.launch(hull.pose(self.step), turret.yaw, turret.pitch);
        turret.breech = Breech::Empty;
        let shell = ShellId(self.next_shell);
        self.next_shell += 1;
        self.shells.insert(
            shell,
            Shell {
                round,
                owner: hull.id(),
                flight,
                age: 0,
                clear: false,
                water_left: None,
            },
        );
        Ok(shell)
    }
}

impl crate::Mount {
    /// 按船体姿态、相对回转角和仰角得到初始弹道，供实射和预画共用。
    #[must_use]
    pub fn launch(self, pose: crate::Pose, yaw: crate::Angle, pitch: crate::Angle) -> Flight {
        let dir = direction(self.facing().yaw() + yaw, pitch);
        let pivot = self.pivot();
        let muzzle = [0, 1, 2].map(|a| pivot[a] + dir[a] * self.reach());
        let arm = pose.way_out(muzzle);
        let speed = self.muzzle_speed();
        let out = pose.way_out(dir);
        // 船的平移和转动带给炮弹的速度，只用相对原点的力臂算，远处不丢精度。
        let carried = [0, 1, 2].map(|a| {
            let (b, c) = ((a + 1) % 3, (a + 2) % 3);
            pose.velocity[a] + pose.spin[b] * arm[c] - pose.spin[c] * arm[b]
        });
        let origin = WorldPoint::new(
            pose.at.map(|v| v.floor() as Coord),
            pose.at.map(|v| v - v.floor()),
        );
        Flight {
            at: origin.moved(arm),
            velocity: [0, 1, 2].map(|a| out[a] * speed + carried[a]),
        }
    }
}
