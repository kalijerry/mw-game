//! 一发炮弹的运动：重力加阻力，固定步长。服务端结算和客户端预画用同一套。

use crate::point::WorldPoint;
use crate::spec::STEP_HZ;

/// 重力加速度（格每二次方秒）。
const GRAVITY: f64 = 9.8;

/// 炮弹此刻的位置和速度。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    /// 位置。
    pub at: WorldPoint,
    /// 速度（格每秒）。
    pub velocity: [f64; 3],
}

impl Flight {
    /// 走一步，返回这一步走过的位移。`drag` 取 `CaliberSpec::drag`。
    pub fn step(&mut self, drag: f64) -> [f64; 3] {
        let dt = 1.0 / f64::from(STEP_HZ);
        let keep = 1.0 - drag * dt;
        self.velocity = self.velocity.map(|v| v * keep);
        self.velocity[1] -= GRAVITY * dt;
        let by = self.velocity.map(|v| v * dt);
        self.at = self.at.moved(by);
        by
    }
}
