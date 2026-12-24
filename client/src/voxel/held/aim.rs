//! 弓弩的摆法：平时靠右下、小一些；拉开时箭杆指向准星，弓弦和弓臂让在准星右下。

use super::{GearKind, HandMotion};
use glam::{Mat3, Mat4, Quat, Vec3};

/// 箭指向视线上这么远的一点（视图空间，-Z 前）。
const FAR: f32 = 25.;

/// 一件弓弩的两个摆位。
struct Launcher {
    rest: Vec3,
    aim: Vec3,
    scale: f32,
    /// 平时的朝向：模型的 +Z 是箭头方向。
    idle: Quat,
    /// 瞄准时绕箭杆倒向右边多少弧度。
    cant: f32,
}

fn launcher(kind: GearKind) -> Option<Launcher> {
    use std::f32::consts::PI;
    match kind {
        // 侧过来一些，平时看得清弓臂的弯。
        GearKind::Bow => Some(Launcher {
            rest: Vec3::new(0.46, -0.34, -0.78),
            aim: Vec3::new(0.21, -0.19, -0.88),
            scale: 0.8,
            idle: Quat::from_rotation_z(-0.3) * Quat::from_rotation_y(PI - 0.75),
            cant: 0.38,
        }),
        GearKind::Crossbow => Some(Launcher {
            rest: Vec3::new(0.34, -0.33, -0.72),
            aim: Vec3::new(0.21, -0.27, -0.84),
            scale: 0.8,
            idle: Quat::from_rotation_y(PI - 0.2),
            cant: 0.,
        }),
        _ => None,
    }
}

/// 模型 +Z 对着 `ahead`、顶向右倒 `cant` 弧度的朝向。
fn pointing(ahead: Vec3, cant: f32) -> Quat {
    let up = Quat::from_axis_angle(ahead, cant) * Vec3::Y;
    let left = up.cross(ahead).normalize();
    Quat::from_mat3(&Mat3::from_cols(left, ahead.cross(left), ahead))
}

impl HandMotion {
    /// 拿着弓弩时的摆放 `(器具, 手臂)`；别的东西是 `None`，照 [`super::Pose::hand`] 摆。
    /// 在同一帧的 [`HandMotion::step`] 之后调。
    pub fn launcher(&self, kind: GearKind) -> Option<(Mat4, Mat4)> {
        let l = launcher(kind)?;
        let pull = self.pull();
        let at = l.rest.lerp(l.aim, pull);
        let ahead = (Vec3::new(0., 0., -FAR) - l.aim).normalize();
        let turn = l.idle.slerp(pointing(ahead, l.cant), pull);
        let (shift, yaw, pitch) = self.moves();
        let arm = Mat4::from_translation(at + shift)
            * Mat4::from_rotation_y(yaw)
            * Mat4::from_rotation_x(pitch);
        let gear = arm * Mat4::from_quat(turn) * Mat4::from_scale(Vec3::splat(l.scale));
        // 手臂细一些、压低一些，让出箭杆。
        let low = Mat4::from_translation(Vec3::Y * -0.015)
            * arm
            * Mat4::from_rotation_x(0.25)
            * Mat4::from_scale(Vec3::splat(0.85));
        Some((gear, low))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::held::{gear, Input};

    fn drawn(kind: GearKind, draw: f32) -> (Mat4, Mat4) {
        let mut m = HandMotion::default();
        let input = Input {
            draw,
            dt: 0.1,
            ..Input::default()
        };
        m.step(&input);
        m.step(&input);
        m.launcher(kind).unwrap()
    }

    /// 视图里的一点落在画面上哪里：横向按高度归一，0 是准星。
    fn seen(p: Vec3) -> [f32; 2] {
        let half = (68.0_f32 / 2.).to_radians().tan();
        [p.x / -p.z / half, p.y / -p.z / half]
    }

    #[test]
    fn a_drawn_arrow_points_at_the_crosshair() {
        for kind in [GearKind::Bow, GearKind::Crossbow] {
            let (place, _) = drawn(kind, 1.);
            let g = gear(kind, 1.);
            let tail = place.transform_point3(Vec3::from(g.nock.unwrap()));
            let tip = place.transform_point3(Vec3::from(g.muzzle.unwrap()));
            // 画面上从箭尾到箭尖的延长线过准星，箭尖离准星更近。
            let (a, b) = (seen(tail).into(), seen(tip).into());
            let (a, b): (glam::Vec2, glam::Vec2) = (a, b);
            assert!(b.length() < a.length(), "{kind:?} {a} {b}");
            let off = (b - a).normalize().perp_dot(-a).abs();
            assert!(off < 0.04, "{kind:?} {off}");
        }
    }

    #[test]
    fn nothing_of_the_bow_covers_the_crosshair() {
        for draw in [0., 0.5, 1.] {
            let (place, _) = drawn(GearKind::Bow, draw);
            for q in gear(GearKind::Bow, draw).quads {
                for p in q.pos {
                    let at = glam::Vec2::from(seen(place.transform_point3(Vec3::from(p))));
                    assert!(at.length() > 0.08, "draw {draw}: {at}");
                    // 平时收在右半屏。
                    assert!(draw > 0. || at.x > 0.25, "{at}");
                }
            }
        }
    }
}
