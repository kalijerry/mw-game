//! 梯子：身体在可攀爬格里时不再下坠，跳跃或顶着墙走向上爬，潜行停住，否则慢慢滑下。

use crate::body::Body;
use crate::cell::{cell_at, CellVec};
use crate::collide::Aabb;
use crate::config::PlayerConfig;
use crate::input::MoveInput;
use crate::voxel::VoxelView;
use glam::{DVec3, Vec2, Vec3};

/// 机器上的梯子离身体多近算抓得住，格。走过平台边缘时来得及抓住，不会直接掉下去。
const GRASP: f64 = 0.3;

/// 身体 `body` 是否够得着梯子：脚或腰所在的格可攀爬，或身体贴着机器上的梯子。
pub fn ladder_at<V: VoxelView + ?Sized>(v: &V, body: &Aabb) -> bool {
    let feet = DVec3::new(
        (body.min.x + body.max.x) / 2.0,
        body.min.y,
        (body.min.z + body.max.z) / 2.0,
    );
    let top = (body.max.y - 0.1).max(body.min.y + 0.1);
    let whole = [feet.y + 0.1, feet.y + 1.0, top]
        .iter()
        .any(|&y| v.climbable(cell_at(DVec3::new(feet.x, y, feet.z))));
    whole || touches(v, body)
}

fn touches<V: VoxelView + ?Sized>(v: &V, body: &Aabb) -> bool {
    let reach = DVec3::new(GRASP, 0.0, GRASP);
    let near = Aabb {
        min: body.min - reach,
        max: body.max + reach,
    };
    let (lo, hi) = (cell_at(near.min), cell_at(near.max));
    let mut cells = (lo.x..=hi.x).flat_map(|x| {
        (lo.y..=hi.y).flat_map(move |y| (lo.z..=hi.z).map(move |z| CellVec::new(x, y, z)))
    });
    cells.any(|c| {
        let boxes = v.climb_boxes(c).into_iter();
        boxes
            .map(|b| b.translated(c.as_dvec3()))
            .any(|b| near.min.cmplt(b.max).all() && near.max.cmpgt(b.min).all())
    })
}

impl Body {
    /// 是否正抓着梯子。给自己推进身体的步进（舱内、大环）用：站在地上时只有顶着梯子走或跳才算抓住。
    pub fn on_ladder<V: VoxelView + ?Sized>(
        &self,
        v: &V,
        c: &PlayerConfig,
        i: &MoveInput,
        standing: bool,
    ) -> bool {
        (!standing || self.pushing || i.jump) && ladder_at(v, &self.aabb(c))
    }

    /// 抓着梯子时这一步的速度。`wish` 是水平想走的速度，`pulled` 表示有力往脚下拉；
    /// 失重时不会自己往下滑。
    pub fn ladder_velocity(
        &self,
        c: &PlayerConfig,
        i: &MoveInput,
        wish: Vec2,
        pulled: bool,
        dt: f32,
    ) -> Vec3 {
        let rate = if wish == Vec2::ZERO {
            c.ground_friction
        } else {
            c.ground_accel
        };
        let flat = Vec2::new(self.vel.x, self.vel.z);
        let gap = wish - flat;
        let flat = flat + gap.clamp_length_max(rate * dt);
        let want = match speed(c, i, self.pushing) {
            down if down < 0.0 && !pulled => 0.0,
            want => want,
        };
        let grabbed = self.vel.y.max(-c.climb_speed);
        let change = c.climb_accel * dt;
        let up = grabbed + (want - grabbed).clamp(-change, change);
        Vec3::new(flat.x, up, flat.y)
    }

    /// 记下这一步想走却被挡住，下一步据此往上爬。
    pub fn note_pushing(&mut self, pushing: bool) {
        self.pushing = pushing;
    }
}

/// 梯子上的竖直速度；`pushing` 表示上一步想走但被挡住了。
pub(crate) fn speed(c: &PlayerConfig, i: &MoveInput, pushing: bool) -> f32 {
    if i.jump || pushing {
        c.climb_speed
    } else if i.sneak {
        0.0
    } else {
        -c.climb_speed
    }
}
