//! 直接摆放玩家：传送、纠正位置、换坐标系和坐上载具。

use super::{Carried, Player};
use crate::cruise::Drive;
use glam::{DVec3, Vec3};

impl Player {
    /// 把玩家直接放到 `feet`（脚底中心），清掉速度。相机不做插值，直接跳过去。
    pub fn teleport(&mut self, feet: impl Into<DVec3>) {
        self.body.release_rope();
        let feet = feet.into();
        (self.body.pos, self.body.vel) = (feet, Vec3::ZERO);
        (self.body.apex_y, self.prev_pos) = (feet.y, feet);
        self.prev_eye = self.body.eye_height;
        self.ease.reset();
        self.cruise.reset();
        self.body.drive = Drive::default();
    }

    /// 把玩家挪到 `feet`，速度、下落起点和画面插值都跟着平移。用于纠正位置而不打断正在走的动作。
    pub fn shift(&mut self, feet: impl Into<DVec3>) {
        let feet = feet.into();
        let by = feet - self.body.pos;
        self.body.pos = feet;
        self.body.apex_y += by.y;
        self.prev_pos += by;
    }

    /// 上一个物理步的脚底位置。画面在它和当前位置之间插值。
    pub fn previous(&self) -> DVec3 {
        self.prev_pos
    }

    /// 换到另一套坐标里继续：位置、速度和视角一起换，插值、下落高度和按键状态接着算。
    pub fn carry(&mut self, to: Carried) {
        self.body.release_rope();
        self.body.apex_y += to.pos.y - self.body.pos.y;
        self.body.pos = to.pos;
        self.body.vel = to.vel;
        self.prev_pos = to.previous;
        self.look = to.look;
    }

    /// 坐到载具上（脚底位置、视点高度）或离开。坐着时身体跟着座位走，不受重力和移动输入影响；
    /// 宿主每帧用新位置再设一次。
    pub fn set_seat(&mut self, seat: Option<(DVec3, f32)>) {
        self.seat = seat;
        if let Some((feet, eye)) = seat {
            self.body.eye_height = eye;
            self.teleport(feet);
            let b = &mut self.body;
            (b.on_ground, b.in_liquid, b.head_in_liquid) = (true, false, false);
            (b.in_lava, b.head_in_lava) = (false, false);
            (b.crouching, b.sprinting, b.flying, b.fov_boost) = (false, false, false, 0.0);
            b.stop_crawling();
        }
    }
}
