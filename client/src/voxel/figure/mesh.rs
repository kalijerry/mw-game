//! 把姿势套到骨架上，拼成网格。

use super::gait::Pose;
use super::pack::FigureModel;
use super::style::{builtin_bones, Bone, BoneSpec, Style, DEFAULT_ORDER, TILE_NAMES, UNIT};
use super::{Dresser, FigurePart, Outfit, Person};
use crate::voxel::drops::{push_quads, DropShape, FACES};
use crate::voxel::held::{self, Quad};
use crate::voxel::mesh::{ChunkMesh, MeshPart};
use crate::voxel::vertex::{flags, turned_normal, ChunkVertex, FINE_UV_STEPS};
use crate::voxel::CHUNK;
use glam::{Affine3A, DVec3, Quat, Vec3};
use std::collections::BTreeMap;
use std::f32::consts::PI;
use std::sync::Arc;

/// 一个要画的人。
#[derive(Clone, Debug)]
pub struct FigureDraw {
    pub person: Person,
    pub pose: Pose,
    pub style: Style,
    /// 按 [`TILE_NAMES`] 顺序的驻留贴图槽。
    pub tiles: [u16; TILE_NAMES.len()],
    /// 所在位置的方块光与天光，0..=255。
    pub block_light: u8,
    pub sky_light: u8,
    /// 手持物品按图标挤出的轮廓（[`held::slab`]），手坐标系；拿方块时不用。
    pub held_outline: Vec<Quad>,
    /// 同上，左手那件的轮廓。
    pub off_outline: Vec<Quad>,
    /// 来自材质包的部件表覆写；为 `None` 时使用内置表。
    pub model: Option<Arc<FigureModel>>,
    /// 衣橱造型，共享定义；运动历史归各自的穿着者。
    pub outfit: Option<Arc<Outfit>>,
}

/// 一只方块的六面贴图，顺序同 [`FACES`]：+X、-X、+Y、-Y、+Z（背后）、-Z（正面）。
pub(in crate::voxel) struct Skin {
    pub tiles: [u16; 6],
    pub glow: bool,
    pub uv: Option<[f32; 4]>,
}

pub(in crate::voxel) fn push_box(
    out: &mut MeshPart,
    at: Affine3A,
    half: Vec3,
    skin: &Skin,
    light: [u8; 2],
) {
    const FULL_UV: [[u8; 2]; 4] = [[0, 1], [1, 1], [1, 0], [0, 0]];
    let (uvs, uv_flag) = match skin.uv {
        Some([u0, v0, u1, v1]) => {
            let s = |t: f32| (t * FINE_UV_STEPS).round() as u8;
            (
                [
                    [s(u0), s(v1)],
                    [s(u1), s(v1)],
                    [s(u1), s(v0)],
                    [s(u0), s(v0)],
                ],
                flags::FINE_UV,
            )
        }
        None => (FULL_UV, 0),
    };
    let face_flags = uv_flag | if skin.glow { flags::EMISSIVE } else { 0 };
    for (face, (n, r, u)) in FACES.iter().enumerate() {
        let (n, r, u) = (Vec3::from(*n), Vec3::from(*r), Vec3::from(*u));
        let normal = turned_normal(at.transform_vector3(n));
        let base = out.vertices.len() as u32;
        for (k, (sr, su)) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
            .into_iter()
            .enumerate()
        {
            let corner = (n + r * sr + u * su) * half;
            out.vertices.push(ChunkVertex {
                pos: at.transform_point3(corner).to_array(),
                normal,
                u: uvs[k][0],
                v: uvs[k][1],
                tile: skin.tiles[face],
                block_light: if skin.glow { 255 } else { light[0] },
                sky_light: light[1],
                ao: 0,
                flags: face_flags,
            });
        }
        out.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

/// 绕 `joint_units`（1/40 格）转 `q`。
fn about(joint_units: [f32; 3], q: Quat) -> Affine3A {
    let joint = Vec3::from(joint_units) * UNIT;
    Affine3A::from_translation(joint) * Affine3A::from_quat(q) * Affine3A::from_translation(-joint)
}

pub(super) struct PoseFrame {
    pub(super) world: [Affine3A; Bone::COUNT],
    parent: [Affine3A; Bone::COUNT],
    rot: [Quat; Bone::COUNT],
}

fn bone_rotations(pose: &Pose) -> [Quat; Bone::COUNT] {
    let x = Quat::from_rotation_x;
    let mut rot = [Quat::IDENTITY; Bone::COUNT];
    rot[Bone::Hips as usize] = x(pose.prone);
    rot[Bone::Torso as usize] = x(pose.lean);
    rot[Bone::Head as usize] = Quat::from_rotation_y(-pose.head[0]) * x(pose.head[1]);
    for (i, side) in [-1.0_f32, 1.0].into_iter().enumerate() {
        rot[Bone::ArmL as usize + i] =
            Quat::from_rotation_z(side * pose.spread[i]) * x(pose.shoulder[i]);
        rot[Bone::ForeL as usize + i] = x(pose.elbow[i]);
        rot[Bone::ThighL as usize + i] = x(pose.hip[i]);
        rot[Bone::ShinL as usize + i] = x(pose.knee[i]);
    }
    rot
}

/// 每根骨头从站直到当前姿势的变换，按拓扑序计算，下标同 [`Bone`]。
fn skeleton_with(
    pose: &Pose,
    bones: &[BoneSpec; Bone::COUNT],
    order: &[usize; Bone::COUNT],
) -> PoseFrame {
    let drop = Affine3A::from_translation(Vec3::Y * -pose.drop);
    let rot = bone_rotations(pose);
    let mut world = [drop; Bone::COUNT];
    let mut parent = [drop; Bone::COUNT];
    for &idx in order {
        let spec = bones[idx];
        let base = match spec.parent {
            Some(p) => world[p as usize],
            None => drop,
        };
        parent[idx] = base;
        world[idx] = base * about(spec.pivot, rot[idx]);
    }
    PoseFrame { world, parent, rot }
}

/// 手里的东西。模型与第一人称的手共用 [`held`]：原点在握点，+Y 向上，+Z 朝前。
/// `side` 是握点在身体哪一侧：1 右手，-1 左手。
fn push_held(
    out: &mut MeshPart,
    forearm: Affine3A,
    (shape, outline, side): (Option<DropShape>, &[Quad], f32),
    draw: f32,
    light: [u8; 2],
) {
    let Some(shape) = shape else { return };
    let (tiles, quads) = match shape {
        DropShape::Cube { tiles } => (tiles, held::cube()),
        DropShape::Sprite { tile } => ([tile; 6], outline.to_vec()),
        DropShape::Gear { kind, tiles } => {
            let [a, b, c, e, f] = tiles;
            ([a, b, c, e, f, f], held::gear(kind, draw).quads)
        }
    };
    // 手坐标系朝 +Z，人朝 -Z，转半圈接在前臂末端。
    let grip = Affine3A::from_rotation_translation(
        Quat::from_rotation_y(PI),
        Vec3::new(11.8 * side, 29.5, -2.) * UNIT,
    );
    push_quads(out, forearm * grip, &quads, &tiles, light);
}

fn push_part(out: &mut MeshPart, transform: Affine3A, part: &FigurePart, d: &FigureDraw) {
    let (lo, hi) = (Vec3::from(part.lo) * UNIT, Vec3::from(part.hi) * UNIT);
    let at = transform * Affine3A::from_translation((lo + hi) / 2.);
    let skin = Skin {
        tiles: part.faces.map(|t| d.tiles[t as usize]),
        glow: part.glow,
        uv: part.uv,
    };
    push_box(out, at, (hi - lo) / 2., &skin, [d.block_light, d.sky_light]);
}

fn body(out: &mut MeshPart, root: Affine3A, d: &FigureDraw, frame: &PoseFrame) {
    if let Some(model) = d.model.as_deref() {
        for part in &model.parts {
            let idx = part.bone as usize;
            let bone_tf = match part.pivot {
                Some(pivot) => frame.parent[idx] * about(pivot, frame.rot[idx]),
                None => frame.world[idx],
            };
            push_part(out, root * bone_tf, part, d);
        }
    } else {
        let light = [d.block_light, d.sky_light];
        for part in d.style.parts() {
            let (lo, hi) = (Vec3::from(part.lo) * UNIT, Vec3::from(part.hi) * UNIT);
            let tile = |t: super::style::Tile| d.tiles[t as usize];
            let mut tiles = [tile(part.all); 6];
            for (face, own) in [(2, part.top), (4, part.back), (5, part.front)] {
                if let Some(t) = own {
                    tiles[face] = tile(t);
                }
            }
            let at =
                root * frame.world[part.bone as usize] * Affine3A::from_translation((lo + hi) / 2.);
            let skin = Skin {
                tiles,
                glow: part.glow,
                uv: None,
            };
            push_box(out, at, (hi - lo) / 2., &skin, light);
        }
    }
}

fn push_figure(out: &mut MeshPart, feet: Vec3, d: &FigureDraw, motion: &mut Dresser, dt: f32) {
    let p = &d.person;
    let facing = p.turn * Quat::from_rotation_y(-d.pose.yaw);
    let root = Affine3A::from_rotation_translation(facing, feet);
    let frame = match d.model.as_deref() {
        Some(model) => skeleton_with(&d.pose, &model.bones, &model.order),
        None => skeleton_with(&d.pose, &builtin_bones(), &DEFAULT_ORDER),
    };
    if !d.outfit.as_ref().is_some_and(|item| item.replace) {
        body(out, root, d, &frame);
    }
    if let Some(item) = &d.outfit {
        let worn = motion.pose(item, p, dt, facing, &frame);
        for (anchor, part) in &item.parts {
            push_part(out, root * worn.transform(*anchor, &frame), part, d);
        }
    }
    let light = [d.block_light, d.sky_light];
    super::armor::push_armor(out, root, &frame, p.armor, light);
    super::wings::push_wings(out, root, &frame, p.wing_tile, p.gliding, light);
    let right = (p.held, d.held_outline.as_slice(), 1.);
    let forearm = root * frame.world[Bone::ForeR as usize];
    push_held(out, forearm, right, p.draw, light);
    // 左手的东西不跟着右手拉弓。
    let left = (p.off, d.off_outline.as_slice(), -1.);
    push_held(
        out,
        root * frame.world[Bone::ForeL as usize],
        left,
        0.,
        light,
    );
}

/// 所有人的静帧网格，按所在区块分组；连续动画使用 [`Dresser::meshes`]。
pub fn figure_meshes(figures: &[FigureDraw], revision: u64) -> Vec<ChunkMesh> {
    assemble(figures, revision, &mut Dresser::default(), 0.)
}

pub(super) fn assemble(
    figures: &[FigureDraw],
    revision: u64,
    motion: &mut Dresser,
    dt: f32,
) -> Vec<ChunkMesh> {
    let mut by_chunk: BTreeMap<[i64; 3], ChunkMesh> = BTreeMap::new();
    for d in figures {
        let key = d
            .person
            .feet
            .to_array()
            .map(|v| (v / f64::from(CHUNK)).floor() as i64);
        let origin = DVec3::from(key.map(|k| (k * i64::from(CHUNK)) as f64));
        let mesh = by_chunk.entry(key).or_insert_with(|| ChunkMesh {
            key,
            revision,
            ..ChunkMesh::default()
        });
        push_figure(
            &mut mesh.opaque,
            (d.person.feet - origin).as_vec3(),
            d,
            motion,
            dt,
        );
    }
    by_chunk.into_values().collect()
}

#[cfg(test)]
mod tests;
