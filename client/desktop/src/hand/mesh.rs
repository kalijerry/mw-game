//! 把手坐标系里的东西摆到视图空间，拼成渲染器要的顶点。

use super::assets::Thing;
use glam::{Mat3, Mat4, Vec3};
use mw_graphics::viewmodel::{HandVertex, FLAME_IMAGE};
use mw_scene::voxel::held::{self, Quad};

/// 手里东西上的火苗。`up` 是世界的上方在视图里的方向。
pub(super) fn flames(
    out: &mut Vec<HandVertex>,
    thing: &Thing,
    place: Mat4,
    up: Vec3,
    sway: &mut held::Sway,
    dt: f32,
) {
    let Some((first, _)) = thing.flames.first() else {
        return;
    };
    let bend = sway.step(place.transform_point3(Vec3::from(first.foot)), up, dt);
    for (order, (flame, tone)) in thing.flames.iter().enumerate() {
        for q in flame.cards(place, up, bend, order) {
            for k in [0, 1, 2, 0, 2, 3] {
                out.push(HandVertex {
                    pos: q.pos[k],
                    normal: *tone,
                    uv: q.uv[k],
                    image: FLAME_IMAGE,
                });
            }
        }
    }
}

/// 把手坐标系的面摆到视图空间，贴图编号加上 `first`。
pub(super) fn push(out: &mut Vec<HandVertex>, quads: &[Quad], place: Mat4, first: u32) {
    let turn = Mat3::from_mat4(place);
    for q in quads {
        let normal = (turn * Vec3::from(q.normal)).normalize_or_zero().to_array();
        for k in [0, 1, 2, 0, 2, 3] {
            out.push(HandVertex {
                pos: place.transform_point3(Vec3::from(q.pos[k])).to_array(),
                normal,
                uv: q.uv[k],
                image: u32::from(q.image) + first,
            });
        }
    }
}
