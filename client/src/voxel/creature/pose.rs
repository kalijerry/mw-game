//! 把动作套到关节上：每根骨头从站直到这一帧的变换。

use super::{Species, UNIT};
use crate::voxel::actor_anim::ActorAnim;
use glam::{Affine3A, Quat, Vec3};

/// 生物骨架的骨头种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bone {
    Body,
    Head,
    Tail,
    LegFL,
    LegFR,
    LegBL,
    LegBR,
    WingL,
    WingR,
    /// 绕身子转的浮件。
    Orbit,
}

/// 生物骨架的骨头总数。
pub const BONES: usize = 10;

/// 全部骨头名称，下标同 [`Bone`]。
pub(super) const BONE_NAMES: [&str; BONES] = [
    "body", "head", "tail", "leg_fl", "leg_fr", "leg_bl", "leg_br", "wing_l", "wing_r", "orbit",
];

/// 一根骨头的父骨骼与转轴点（单位 1/40 格）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoneSpec {
    /// 父骨骼；根骨骼为 `None`。
    pub parent: Option<Bone>,
    /// 关节转轴点（1/40 格）。
    pub pivot: [f32; 3],
}

/// 默认拓扑序：根 `Body` 在最前，其余均挂在 `Body` 下。
pub(super) const DEFAULT_ORDER: [usize; BONES] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];

/// 一帧的骨头变换：最终矩阵、父矩阵和本骨旋转，方便部件覆盖独立转轴点。
pub(super) struct PoseFrame {
    pub world: [Affine3A; BONES],
    pub parent: [Affine3A; BONES],
    pub rot: [Quat; BONES],
}

/// 内置趴下时整个身子下降的距离（1/40 格）。
pub(super) fn builtin_lie(species: Species) -> f32 {
    match species {
        Species::Hound => 11.,
        Species::Dairy | Species::Mount => 17.,
        Species::Fowl => 6.,
        Species::Fleece => 11.5,
        Species::SnowElk => 19.,
        Species::Hare => 3.,
        Species::Boar => 8.,
        Species::Cavy => 5.5,
        Species::Shocker => 11.,
        Species::Blinker => 22.,
    }
}

/// 内置骨骼表（1/40 格），与程序内硬编码造型完全一致。
pub(super) fn builtin_bones(species: Species) -> [BoneSpec; BONES] {
    let (neck, tail, hip, front, back, wing_y) = match species {
        Species::Hound => ([27., -12.], [26., 12.], 18., -10., 10.5, 44.),
        Species::Dairy | Species::Mount => ([39., -22.], [41., 22.], 23., -17., 15., 44.),
        Species::Fowl => ([17., -6.], [15., 7.], 8., 0., 0., 16.),
        Species::Fleece => ([28., -16.], [25., 16.], 16., -9.75, 9.25, 44.),
        Species::SnowElk => ([34., -14.], [33., 14.], 23., -11., 11., 44.),
        Species::Hare => ([14., -7.], [13., 8.], 7., -5.5, 6., 44.),
        Species::Boar => ([21., -16.], [25., 16.], 12., -10.5, 10.5, 44.),
        Species::Cavy => ([19., -11.], [16., 14.], 9., -8., 8.5, 44.),
        Species::Shocker => ([34., -2.], [19., 10.], 15., -7., 7., 44.),
        Species::Blinker => ([47., 0.], [30., 3.], 26., 0., 0., 44.),
    };
    let b = |pivot| BoneSpec {
        parent: Some(Bone::Body),
        pivot,
    };
    [
        BoneSpec {
            parent: None,
            pivot: [0., 0., 0.],
        },
        b([0., neck[0], neck[1]]),
        b([0., tail[0], tail[1]]),
        b([0., hip, front]),
        b([0., hip, front]),
        b([0., hip, back]),
        b([0., hip, back]),
        b([-7., wing_y, 0.]),
        b([7., wing_y, 0.]),
        b([0., 0., 0.]),
    ]
}

/// 绕 `joint_units`（1/40 格）转 `q`。
pub(super) fn about(joint_units: [f32; 3], q: Quat) -> Affine3A {
    let joint = Vec3::from(joint_units) * UNIT;
    Affine3A::from_translation(joint) * Affine3A::from_quat(q) * Affine3A::from_translation(-joint)
}

fn bone_rotations(species: Species, anim: &ActorAnim, down: bool) -> [Quat; BONES] {
    let rx = Quat::from_rotation_x;
    let (t, swing) = (anim.clock, if down { 0. } else { anim.leg });
    let mut rot = [Quat::IDENTITY; BONES];
    let (look, nod) = if down {
        (0., -0.35)
    } else {
        (anim.head_yaw, -anim.head_pitch)
    };
    rot[Bone::Head as usize] = Quat::from_rotation_y(look) * rx(nod);
    // 走动和站着时尾巴都左右摇，走起来摇得快。
    let wag = if down {
        0.
    } else {
        (t * if swing.abs() > 0.05 { 9. } else { 4. }).sin() * 0.4
    };
    rot[Bone::Tail as usize] = Quat::from_rotation_y(wag) * rx(-0.2);
    // 对角的两条腿同相；趴下时前腿前伸、后腿后收。
    for (bone, angle, folded) in [
        (Bone::LegFL, swing, 1.5),
        (Bone::LegFR, -swing, 1.5),
        (Bone::LegBL, -swing, -1.5),
        (Bone::LegBR, swing, -1.5),
    ] {
        rot[bone as usize] = rx(if down { folded } else { angle });
    }
    // 翅膀与手臂：走动时扇或摆。
    for (bone, side) in [(Bone::WingL, -1.), (Bone::WingR, 1.)] {
        rot[bone as usize] = match species {
            Species::Fowl => Quat::from_rotation_z(side * swing.abs() * 1.2),
            _ => rx(side * swing * 0.8 + (t * 1.7).sin() * 0.06 * side),
        };
    }
    rot[Bone::Orbit as usize] = Quat::from_rotation_y(t * 1.4);
    rot
}

pub(super) fn skeleton_with(
    species: Species,
    bones: &[BoneSpec; BONES],
    order: &[usize; BONES],
    lie_drop: f32,
    anim: &ActorAnim,
    down: bool,
) -> PoseFrame {
    let body = if down {
        Affine3A::from_translation(Vec3::Y * -lie_drop * UNIT)
    } else {
        Affine3A::IDENTITY
    };
    let bob = Affine3A::from_translation(Vec3::Y * (anim.clock * 2.).sin() * 2. * UNIT);
    let rot = bone_rotations(species, anim, down);
    let mut world = [body; BONES];
    let mut parent = [body; BONES];
    for &idx in order {
        let spec = bones[idx];
        let mut base = match spec.parent {
            Some(p) => world[p as usize],
            None => body,
        };
        if idx == Bone::Orbit as usize {
            base = bob * base;
        }
        parent[idx] = base;
        world[idx] = base * about(spec.pivot, rot[idx]);
    }
    PoseFrame { world, parent, rot }
}
