//! 一种生物常驻显存的模型：站直不动时的盒子，和每个顶点跟着哪些关节量走。

use super::pose::{moves, Bone, BONES};
use super::{CreatureSkin, UNIT};
use crate::voxel::figure::push_box;
use crate::voxel::mesh::MeshPart;
use glam::{Affine3A, Vec3};

/// 一个 [`ShapeJoint`] 上传时的字节数。
pub const JOINT_BYTES: usize = 16;

/// 一个顶点怎么动。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeJoint {
    /// 转轴点，格。
    pub pivot: [f32; 3],
    /// 绕 Y、X、Z 转和升降各取第几个关节量，从 1 数；负的反着转，0 不动。
    pub moves: [i8; 4],
}

impl ShapeJoint {
    /// 上传布局：转轴点三个小端单精度浮点，再是四个编号。
    pub fn to_bytes(&self) -> [u8; JOINT_BYTES] {
        let mut out = [0; JOINT_BYTES];
        for (slot, v) in out.chunks_exact_mut(4).zip(self.pivot) {
            slot.copy_from_slice(&v.to_le_bytes());
        }
        out[12..].copy_from_slice(&self.moves.map(|m| m as u8));
        out
    }
}

/// 一种造型。`joints` 和 `mesh` 的顶点一一对应；网格里的光照不作数，按每只给。
#[derive(Clone, Debug, Default)]
pub struct CreatureShape {
    pub mesh: MeshPart,
    pub joints: Vec<ShapeJoint>,
}

impl CreatureShape {
    /// 一层关节以内的造型才行：骨头都直接挂在身子上。更深的返回空，由调用方逐顶点算。
    pub(super) fn of(skin: &CreatureSkin) -> Option<Self> {
        let bones = skin.bones();
        let shallow = (0..BONES).all(|i| match bones[i].parent {
            None => true,
            Some(parent) => i != Bone::Body as usize && parent == Bone::Body,
        });
        if !shallow {
            return None;
        }
        let mut out = Self::default();
        skin.each_piece(|part| {
            let at = Affine3A::from_translation(part.centre);
            push_box(&mut out.mesh, at, part.half, &part.look, [0; 2]);
            let pivot = part.pivot.unwrap_or(bones[part.bone as usize].pivot);
            let joint = ShapeJoint {
                pivot: pivot.map(|v| v * UNIT),
                moves: moves(skin.species, part.bone),
            };
            out.joints.resize(out.mesh.vertices.len(), joint);
        });
        Some(out)
    }

    /// 不论什么姿势，离脚底最远能伸到哪，格；不含升降。
    pub(super) fn reach(&self) -> f32 {
        let each = self.mesh.vertices.iter().zip(&self.joints);
        each.map(|(v, j)| {
            let pivot = Vec3::from(j.pivot);
            pivot.length() + Vec3::from(v.pos).distance(pivot)
        })
        .fold(0., f32::max)
    }
}
