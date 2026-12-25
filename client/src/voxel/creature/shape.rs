//! 一种生物常驻显存的模型：站直不动时的盒子，和每个顶点跟着哪些关节量走。

use super::pose::{self, moves, Bone, BONES};
use super::{CreatureSkin, UNIT};
use crate::voxel::figure::{push_box, Skin};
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

/// 远距简化模型的一组包围盒（头或躯干）。
struct GroupBox {
    lo: Vec3,
    hi: Vec3,
    volume: f32,
    tiles: [u16; 6],
    glow: bool,
}

impl GroupBox {
    fn include(&mut self, lo: Vec3, hi: Vec3, volume: f32, tiles: [u16; 6], glow: bool) {
        self.lo = self.lo.min(lo);
        self.hi = self.hi.max(hi);
        if volume > self.volume {
            self.volume = volume;
            self.tiles = tiles;
            self.glow = glow;
        }
    }

    fn emit(&self, out: &mut CreatureShape) {
        let look = Skin {
            tiles: self.tiles,
            glow: self.glow,
            uv: None,
        };
        let at = Affine3A::from_translation((self.lo + self.hi) * 0.5);
        push_box(&mut out.mesh, at, (self.hi - self.lo) * 0.5, &look, [0; 2]);
        let joint = ShapeJoint {
            pivot: [0.0; 3],
            moves: [0, 0, 0, pose::SINK],
        };
        out.joints.resize(out.mesh.vertices.len(), joint);
    }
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

    /// 远距简化模型：合并成最多两个包围盒（头和其余部分），只随倒地下沉。
    /// 若原本就更简单或同样简单，返回 `None`，直接复用原造型。
    pub(super) fn simple(skin: &CreatureSkin, full_indices_len: usize) -> Option<Self> {
        let mut head: Option<GroupBox> = None;
        let mut body: Option<GroupBox> = None;
        skin.each_piece(|part| {
            let lo = part.centre - part.half;
            let hi = part.centre + part.half;
            let volume = part.half.x * part.half.y * part.half.z;
            let slot = if part.bone == Bone::Head {
                &mut head
            } else {
                &mut body
            };
            match slot {
                Some(group) => group.include(lo, hi, volume, part.look.tiles, part.look.glow),
                None => {
                    *slot = Some(GroupBox {
                        lo,
                        hi,
                        volume,
                        tiles: part.look.tiles,
                        glow: part.look.glow,
                    });
                }
            }
        });
        let mut out = Self::default();
        if let Some(group) = &body {
            group.emit(&mut out);
        }
        if let Some(group) = &head {
            group.emit(&mut out);
        }
        if out.mesh.indices.is_empty() || out.mesh.indices.len() >= full_indices_len {
            return None;
        }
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
