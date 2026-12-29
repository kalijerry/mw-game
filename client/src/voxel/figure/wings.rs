//! 人物背负气动滑翔翼的双翼三角翼展几何拼装。
//!
//! 未滑翔时贴合背部斜向收拢；滑翔态时沿左右张开形成明显翼展轮廓，随躯干骨架联动。

use super::mesh::{push_box, PoseFrame, Skin};
use super::style::{Bone, UNIT};
use crate::voxel::mesh::MeshPart;
use glam::{Affine3A, Quat, Vec3};

/// 在人物背部绘制左右对称的气动滑翔翼。
pub(super) fn push_wings(
    out: &mut MeshPart,
    root: Affine3A,
    frame: &PoseFrame,
    tile: Option<u16>,
    gliding: bool,
    light: [u8; 2],
) {
    let Some(tile) = tile else { return };
    let skin = Skin {
        tiles: [tile; 6],
        glow: false,
        uv: None,
    };
    let torso = root * frame.world[Bone::Torso as usize];
    for side in [-1.0_f32, 1.0] {
        let (pivot, spread, sweep_y, pitch_x, inner_len, tip_len) = if gliding {
            (
                Vec3::new(side * 4.0, 52.0, 5.8) * UNIT,
                side * -0.18,
                side * -0.26,
                0.08,
                16.0,
                12.0,
            )
        } else {
            (
                Vec3::new(side * 3.2, 52.5, 5.6) * UNIT,
                side * -1.24,
                side * -0.12,
                0.22,
                11.0,
                7.0,
            )
        };
        let rot = Quat::from_rotation_x(pitch_x)
            * Quat::from_rotation_y(sweep_y)
            * Quat::from_rotation_z(spread);
        let wing_root = torso * Affine3A::from_rotation_translation(rot, pivot);
        let inner_half = Vec3::new(inner_len, 1.0, 5.2) * UNIT;
        push_box(
            out,
            wing_root * Affine3A::from_translation(Vec3::new(side * inner_len, 0.0, 2.0) * UNIT),
            inner_half,
            &skin,
            light,
        );
        let tip_half = Vec3::new(tip_len, 0.8, 3.4) * UNIT;
        let tip_at = wing_root
            * Affine3A::from_rotation_translation(
                Quat::from_rotation_y(side * -0.28),
                Vec3::new(side * (inner_len * 2.0 + tip_len * 0.6), 0.0, 4.4) * UNIT,
            );
        push_box(out, tip_at, tip_half, &skin, light);
    }
}

#[cfg(test)]
mod tests {
    use crate::voxel::figure::{figure_meshes, FigureDraw, Person, Pose, Style};
    use glam::Vec3;

    fn wing_mesh(tile: Option<u16>, gliding: bool) -> crate::voxel::mesh::MeshPart {
        let mut person = Person::standing(7, Vec3::ZERO, 0.0);
        person.wing_tile = tile;
        person.gliding = gliding;
        let draw = FigureDraw {
            person,
            pose: Pose::default(),
            style: Style::Ranger,
            tiles: std::array::from_fn(|i| i as u16 + 1),
            block_light: 0,
            sky_light: 255,
            held_outline: Vec::new(),
            off_outline: Vec::new(),
            model: None,
            outfit: None,
        };
        figure_meshes(&[draw], 1).pop().unwrap().opaque
    }

    #[test]
    fn gliding_wings_span_wider_than_folded_wings() {
        let bare = wing_mesh(None, false);
        let folded = wing_mesh(Some(95), false);
        let open = wing_mesh(Some(95), true);
        assert!(folded.vertices.len() > bare.vertices.len());
        let span = |m: &crate::voxel::mesh::MeshPart| {
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for v in m.vertices.iter().filter(|v| v.tile == 95) {
                lo = lo.min(v.pos[0]);
                hi = hi.max(v.pos[0]);
            }
            hi - lo
        };
        assert!(span(&open) > span(&folded) * 1.5);
    }
}
