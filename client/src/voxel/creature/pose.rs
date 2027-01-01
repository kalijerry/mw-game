//! 把动作套到关节上：每根骨头从站直到这一帧的变换。

use super::{Species, UNIT};
use crate::voxel::actor_anim::ActorAnim;
use glam::{Affine3A, Quat, Vec3};
use std::f32::consts::{PI, TAU};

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

/// 全部骨头，下标同 [`Bone`] 的值。
const EVERY: [Bone; BONES] = [
    Bone::Body,
    Bone::Head,
    Bone::Tail,
    Bone::LegFL,
    Bone::LegFR,
    Bone::LegBL,
    Bone::LegBR,
    Bone::WingL,
    Bone::WingR,
    Bone::Orbit,
];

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
        Species::Shocker => 11.,
        Species::Crawler => 10.,
        Species::Glider => 16.,
        Species::Blinker => 6.,
        Species::Wanderer | Species::Archer => 20.,
        Species::Trader => 20.,
        Species::PackBeast => 17.,
        // 野生动物只走材质包部件表，用不到内置值。
        Species::Wild(_) => 0.,
    }
}

/// 内置骨骼表（1/40 格），与程序内硬编码造型完全一致。
pub(super) fn builtin_bones(species: Species) -> [BoneSpec; BONES] {
    let (neck, tail, hip, front, back, wing_y) = match species {
        Species::Hound => ([27., -12.], [26., 12.], 18., -10., 10.5, 44.),
        Species::Dairy | Species::Mount => ([39., -22.], [41., 22.], 23., -17., 15., 44.),
        Species::Fowl => ([17., -6.], [15., 7.], 8., 0., 0., 16.),
        Species::Fleece => ([28., -16.], [25., 16.], 16., -9.75, 9.25, 44.),
        Species::Shocker => ([32., -14.], [27., 14.], 16., -8., 9., 44.),
        Species::Crawler => ([17., -12.], [12., 14.], 11., -10., 10., 44.),
        Species::Glider => ([35., -2.], [12., 8.], 10., 0., 0., 31.),
        Species::Blinker => ([33., 0.], [30., 3.], 6., -5., 0., 30.),
        Species::Wanderer => ([48., -1.], [30., 3.], 22., 0., 0., 44.),
        Species::Archer => ([46., 0.], [30., 3.], 22., 0., 0., 43.),
        Species::Trader => ([48., -1.], [30., 5.], 22., 0., 0., 43.),
        Species::PackBeast => ([36., -18.], [36., 21.], 22., -13., 13.5, 44.),
        Species::Wild(_) => ([0., 0.], [0., 0.], 0., 0., 0., 0.),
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

/// 一只生物这一帧的全部关节量，角度是弧度，升降是格。
pub(super) type Joints = [f32; JOINTS];
/// 关节量有几个，图形后端的 `shaders/creature_pose.wgsl` 按同样的个数收。
pub(super) const JOINTS: usize = 10;

/// 关节量的编号，从 1 数；[`moves`] 里取负号表示反着转，0 表示不动。
mod joint {
    pub const LOOK: i8 = 1;
    pub const NOD: i8 = 2;
    pub const WAG: i8 = 3;
    pub const DROOP: i8 = 4;
    /// 左前腿和右前腿，后腿取负，见 [`super::moves`]。
    pub const LEG_A: i8 = 5;
    pub const LEG_B: i8 = 6;
    pub const WING: i8 = 7;
    pub const SPIN: i8 = 8;
    /// 整个身子的升降，趴下时是负的。
    pub const SINK: i8 = 9;
    /// 浮件的升降，已含身子的。
    pub const HOVER: i8 = 10;
}

/// 整个身子升降的关节量编号，供远距简化模型复用。
pub(super) const SINK: i8 = joint::SINK;

/// 翅骨是左右扇的：走地鸟和家禽。其余种类的翅骨是手臂，前后摆；四足的翅骨上没有部件。
fn flaps(species: Species) -> bool {
    matches!(species, Species::Fowl | Species::Glider | Species::Wild(_))
}

/// 这根骨头取哪几个关节量：先绕 Z 再绕 X 再绕 Y 转，最后升降。
pub(super) fn moves(species: Species, bone: Bone) -> [i8; 4] {
    use joint::*;
    let wing = |side: i8| {
        if flaps(species) {
            [0, 0, side * WING, SINK]
        } else {
            [0, side * WING, 0, SINK]
        }
    };
    match bone {
        Bone::Body => [0, 0, 0, SINK],
        Bone::Head => [LOOK, NOD, 0, SINK],
        Bone::Tail => [WAG, DROOP, 0, SINK],
        // 站着时对角的两条腿同相；趴下时前腿前伸、后腿后收。两种姿势里后腿都和同侧前腿相反。
        Bone::LegFL => [0, LEG_A, 0, SINK],
        Bone::LegFR => [0, LEG_B, 0, SINK],
        Bone::LegBL => [0, -LEG_A, 0, SINK],
        Bone::LegBR => [0, -LEG_B, 0, SINK],
        Bone::WingL => wing(-1),
        Bone::WingR => wing(1),
        Bone::Orbit => [SPIN, 0, 0, HOVER],
    }
}

/// 同一个方向的 `[-PI, PI)` 以内的角度。显卡上的三角函数只在这一圈里准，钟走久了角度会很大。
pub(super) fn within_turn(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// 把动作换成关节量。
pub(super) fn joints(species: Species, lie_drop: f32, anim: &ActorAnim, down: bool) -> Joints {
    let (t, swing) = (anim.clock, if down { 0. } else { anim.leg });
    let (look, nod) = if down {
        (0., -0.35)
    } else {
        (anim.head_yaw, -anim.head_pitch)
    };
    // 走动和站着时尾巴都左右摇，走起来摇得快。
    let wag = if down {
        0.
    } else {
        (t * if swing.abs() > 0.05 { 9. } else { 4. }).sin() * 0.4
    };
    let legs = if down { [1.5; 2] } else { [swing, -swing] };
    // 翅膀与手臂：走动时扇或摆。
    let wing = if flaps(species) {
        swing.abs() * 1.2
    } else {
        // 直立的两种敌怪挥拳、拉弓也用这对手臂。
        let strike = match species {
            Species::Wanderer | Species::Archer => anim.arm,
            _ => 0.,
        };
        swing * 0.8 + (t * 1.7).sin() * 0.06 + strike
    };
    let sink = if down {
        -lie_drop * UNIT
    } else if species == Species::Glider {
        // 追击时随两翼拍动短扑，脚位仍由地面模拟决定。
        swing.abs() * 8. * UNIT
    } else {
        0.
    };
    let bob = (t * 2.).sin() * 2. * UNIT;
    let mut out = [
        look,
        nod,
        wag,
        -0.2,
        legs[0],
        legs[1],
        wing,
        within_turn(t * 1.4),
        sink,
        sink + bob,
    ];
    if !down {
        super::strike::apply(species, anim, &mut out);
    }
    out
}

/// 远距简化模型的关节量：不做三角函数运算，只保留倒地时的下沉量。
pub(super) fn simple_joints(lie_drop: f32, down: bool) -> Joints {
    let mut out = [0.0; JOINTS];
    if down {
        out[usize::from(SINK as u8) - 1] = -lie_drop * UNIT;
    }
    out
}

/// 编号 `code` 对应的关节量，负号反向。
fn picked(all: &Joints, code: i8) -> f32 {
    match code.unsigned_abs() {
        0 => 0.,
        k => all[usize::from(k) - 1] * f32::from(code.signum()),
    }
}

pub(super) fn skeleton_with(
    species: Species,
    bones: &[BoneSpec; BONES],
    order: &[usize; BONES],
    lie_drop: f32,
    anim: &ActorAnim,
    down: bool,
) -> PoseFrame {
    let all = joints(species, lie_drop, anim, down);
    let rise = |code| Affine3A::from_translation(Vec3::Y * picked(&all, code));
    let body = rise(joint::SINK);
    let bob = rise(joint::HOVER) * body.inverse();
    let rot = EVERY.map(|bone| {
        let [y, x, z] = [0, 1, 2].map(|axis| picked(&all, moves(species, bone)[axis]));
        Quat::from_rotation_y(y) * Quat::from_rotation_x(x) * Quat::from_rotation_z(z)
    });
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
