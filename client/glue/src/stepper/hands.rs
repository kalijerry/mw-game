//! 手上的动作：准星对准、朝前走、右键、按住左键挖。

use super::{Stepper, PATIENCE};
use glam::{DVec3, Vec2, Vec3};
use mw_player::FrameInput;
use std::time::Instant;

impl Stepper {
    /// 准星移到相对出生点的一点上。
    pub fn aim(&mut self, rel: [f32; 3]) {
        let [x, y, z] = self.origin;
        let corner = DVec3::new(x as f64, y as f64, z as f64);
        let point = corner + Vec3::from_array(rel).as_dvec3();
        for _ in 0..4 {
            let player = self.game.player();
            let to = (point - self.eye).as_vec3();
            let yaw = to.x.atan2(-to.z);
            let pitch = to.y.atan2(to.x.hypot(to.z));
            let turn = std::f32::consts::TAU;
            let dyaw = (yaw - player.look.yaw + turn / 2.).rem_euclid(turn) - turn / 2.;
            let delta = Vec2::new(dyaw, player.look.pitch - pitch) / player.cfg.sensitivity;
            self.frame(FrameInput {
                mouse_delta: delta,
                ..Default::default()
            });
        }
    }

    /// 朝视线方向走 `n` 帧。
    pub fn walk(&mut self, n: usize) {
        let mut ahead = FrameInput::default();
        ahead.movement.forward = 1.;
        for _ in 0..n {
            self.frame(ahead);
        }
    }

    /// 右键点一下，等回话。
    pub fn click(&mut self) -> Result<(), String> {
        self.frame(FrameInput {
            use_pressed: true,
            use_held: true,
            ..Default::default()
        });
        self.settle()
    }

    /// 按住左键直到相对出生点的那一格空了。
    pub fn dig(&mut self, rel: [i32; 3]) -> Result<(), String> {
        let pos = self.at(rel[0], rel[1], rel[2]);
        let deadline = Instant::now() + PATIENCE;
        while self.game.block(pos) != Some(mw_world::AIR) {
            if Instant::now() >= deadline {
                return Err("cannot dig the block".into());
            }
            self.frame(FrameInput {
                attack_held: true,
                ..Default::default()
            });
        }
        self.settle()
    }
}
