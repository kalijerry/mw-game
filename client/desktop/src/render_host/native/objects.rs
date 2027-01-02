//! 每个实例 80 字节。先用双精度减去邻近原点，视点平移留给着色器。
use super::{
    geometry::{Geometry, Shape},
    world::World,
};
use glam::{DMat4, DVec3, Quat, Vec3};
use mw_scene::{
    scene::{Cube, Frame},
    voxel::{parts::PartFrame, vertex::ChunkVertex, ChunkMesh, MeshPart, Placement},
};
use std::sync::OnceLock;

pub(super) type Row = [u32; 20];

fn object(rows: [[f32; 4]; 3], shape: Shape, flags: u32, bounds: [f32; 4]) -> Row {
    let mut ret = [0; 20];
    for (line, out) in rows.into_iter().zip(ret.chunks_exact_mut(4)) {
        out.copy_from_slice(&line.map(f32::to_bits));
    }
    ret[12..16].copy_from_slice(&bounds.map(f32::to_bits));
    ret[16..].copy_from_slice(&shape.fields(flags));
    ret
}

fn relative(key: [i64; 3], place: Placement, eye: DVec3) -> DMat4 {
    let at = place.at - eye + place.turn * DVec3::from(key.map(|n| n as f64 * 16.));
    DMat4::from_rotation_translation(place.turn, at)
}
fn matrix_rows(m: DMat4) -> [[f32; 4]; 3] {
    std::array::from_fn(|i| m.row(i).as_vec4().to_array())
}

#[derive(Default)]
pub(super) struct Draws {
    pub rows: Vec<Row>,
    pub lamps: Vec<[f32; 4]>,
    glass: Vec<(f32, Row)>,
    eye: Option<DVec3>,
    anchor: DVec3,
    pub shift: Vec3,
    nearby: Vec<(Vec3, f32, [f32; 4])>,
    fixed: usize,
    sorted: Vec<(f32, Row)>,
    moving: Vec<(MeshPart, Shape)>,
    unit: Option<Shape>,
    parts: Vec<Option<Shape>>,
    pub machines: PartFrame,
    pub dynamic: Vec<ChunkMesh>,
    pub marks: Vec<(Cube, Quat)>,
}

impl Draws {
    fn add(&mut self, m: DMat4, shapes: [Shape; 2]) {
        let center = m.transform_point3(DVec3::splat(8.)).as_vec3();
        let bounds = center.extend(14.1).to_array();
        for (i, s) in shapes.into_iter().enumerate() {
            if s.index.len == 0 {
                continue;
            }
            let row = object(matrix_rows(m), s, 0, bounds);
            if i == 0 {
                self.rows.push(row);
            } else {
                self.glass.push((center.length_squared(), row));
            }
        }
    }

    fn rebuild(&mut self, world: &mut World) {
        self.rows.clear();
        self.glass.clear();
        self.nearby.clear();
        for (&(id, key), res) in &world.meshes {
            let placement = match id {
                None => Placement::REST,
                Some(id) => match world.spaces.get(&id) {
                    Some(Some(p)) => *p,
                    _ => continue,
                },
            };
            let m = relative(key, placement, self.anchor);
            self.add(m, res.parts);
            if res.lamps.is_empty() || m.w_axis.truncate().length_squared() > 96. * 96. {
                continue;
            }
            for lamp in &res.lamps {
                let p = m.transform_point3(Vec3::from(lamp.at).as_dvec3()).as_vec3();
                if lamp.level != 0 && p.length_squared() < 64. * 64. {
                    let rgb = Vec3::from(lamp.color.map(f32::from)) / 255.;
                    self.nearby
                        .push((p, f32::from(lamp.level), rgb.extend(1.).to_array()));
                }
            }
        }
        near_first(&mut self.rows);
        self.fixed = self.rows.len();
        world.dirty = false;
    }

    fn fixed(&mut self, world: &mut World, eye: DVec3) {
        self.rows.truncate(self.fixed);
        if !world.dirty && self.eye == Some(eye) {
            return;
        }
        // 一个区块边长以内的平移只改相机常量，常驻实例保持不变。
        let rebase = self.eye.is_none() || eye.distance_squared(self.anchor) > 16. * 16.;
        if rebase {
            self.anchor = eye;
        }
        self.eye = Some(eye);
        self.shift = (self.anchor - eye).as_vec3();
        if rebase || world.dirty {
            self.rebuild(world);
        }
        self.lamps.clear();
        let distance = |p: Vec3| (p + self.shift).length_squared();
        self.nearby
            .sort_unstable_by(|a, b| distance(a.0).total_cmp(&distance(b.0)));
        for &(p, radius, color) in self.nearby.iter().take(32) {
            if distance(p) >= 48. * 48. {
                break;
            }
            self.lamps
                .extend([(p + self.shift).extend(radius).to_array(), color]);
        }
    }

    pub fn forget_parts(&mut self, pool: &mut Geometry) {
        self.machines = PartFrame::default();
        for shape in self.parts.drain(..).flatten() {
            pool.release(shape);
        }
    }

    pub fn poses(&mut self, pool: &mut Geometry, shapes: &[MeshPart], frame: &PartFrame) {
        if self.parts.len() != shapes.len() {
            self.forget_parts(pool);
            self.parts.resize(shapes.len(), None);
        }
        // 形状库可能有上百兆。只在第一次看到某种部件时上传，后续仅更新姿态。
        for run in frame.runs.iter().filter(|run| run.count > run.hidden) {
            let i = run.shape as usize;
            if let Some(slot) = self.parts.get_mut(i) {
                slot.get_or_insert_with(|| pool.store(&shapes[i], false));
            }
        }
        self.machines.clone_from(frame);
    }

    fn append_parts(&mut self, eye: DVec3) {
        for run in &self.machines.runs {
            let Some(&Some(s)) = self.parts.get(run.shape as usize) else {
                continue;
            };
            for p in &self.machines.instances
                [(run.first + run.hidden) as usize..(run.first + run.count) as usize]
            {
                let mut rows = p.rows;
                for i in 0..3 {
                    rows[i][3] -= eye[i];
                }
                let rows = rows.map(|r| r.map(|v| v as f32));
                let light = u16::from_le_bytes(p.light);
                self.rows.push(object(
                    rows,
                    s,
                    0x40000000 | u32::from(light),
                    [rows[0][3], rows[1][3], rows[2][3], 32.],
                ));
            }
        }
    }

    pub fn prepare(&mut self, world: &mut World, frame: &Frame<'_>, scene: bool) -> [f32; 2] {
        if scene {
            self.fixed(world, frame.eye);
        } else {
            self.rows.clear();
            self.glass.clear();
            self.lamps.clear();
            self.anchor = frame.eye;
            self.shift = Vec3::ZERO;
            self.eye = None;
            self.fixed = 0;
        }
        // 透明物排序结果不能污染下帧复用的静态集合。
        self.sorted.clone_from(&self.glass);
        let pool = &mut world.geometry;
        let mut previous = std::mem::take(&mut self.moving).into_iter();
        if scene {
            for m in std::mem::take(&mut self.dynamic) {
                let shapes = [m.opaque, m.translucent].map(|part| {
                    let shape = pool.animate(&part, previous.next());
                    self.moving.push((part, shape));
                    shape
                });
                self.add(relative(m.key, Placement::REST, self.anchor), shapes);
            }
            self.append_parts(self.anchor);
        }
        for (_, shape) in previous {
            pool.release(shape);
        }
        let cubes = frame
            .landscape
            .iter()
            .chain(frame.structures)
            .chain(frame.moving)
            .map(|&c| (c, Quat::IDENTITY))
            .chain(self.marks.drain(..));
        for (cube, rot) in cubes {
            let s = *self
                .unit
                .get_or_insert_with(|| pool.store(&unit_cube(), false));
            let center = DVec3::from(cube.center) - self.anchor;
            let size = Vec3::from(cube.size);
            let m = DMat4::from_scale_rotation_translation(size.as_dvec3(), rot.as_dquat(), center);
            let flags =
                0x80000000 | (cube.color & 0xffffff) | if cube.glow > 0. { 1 << 24 } else { 0 };
            self.rows.push(object(
                matrix_rows(m),
                s,
                flags,
                center.as_vec3().extend(size.length() * 0.5).to_array(),
            ));
        }
        for (depth, row) in &mut self.glass {
            let center = Vec3::from_array(std::array::from_fn(|i| f32::from_bits(row[12 + i])));
            *depth = (center + self.shift).length_squared();
        }
        self.glass.sort_by(|a, b| b.0.total_cmp(&a.0));
        let counts = [self.rows.len() as f32, self.glass.len() as f32];
        self.rows.extend(self.glass.iter().map(|(_, row)| *row));
        std::mem::swap(&mut self.glass, &mut self.sorted);
        counts
    }
}

/// 不透明区块从近到远提交，让深度测试尽早挡掉后面的像素。
/// `MW_NATIVE_SORT=0` 保持原来的坐标序，用于对照测量。
fn near_first(rows: &mut [Row]) {
    static OFF: OnceLock<bool> = OnceLock::new();
    if *OFF.get_or_init(|| std::env::var_os("MW_NATIVE_SORT").is_some_and(|v| v == "0")) {
        return;
    }
    // 第 12..15 个字是包围球中心（相对稳定原点）和半径。非负浮点按位比较即按大小比较。
    rows.sort_by_cached_key(|row| {
        Vec3::from_array(std::array::from_fn(|i| f32::from_bits(row[12 + i])))
            .length_squared()
            .to_bits()
    });
}

fn unit_cube() -> MeshPart {
    let mut m = MeshPart::default();
    for face in 0..6u8 {
        let base = m.vertices.len() as u32;
        let axis = usize::from(face / 2);
        for i in 0..4 {
            let mut pos = [0.; 3];
            pos[axis] = if face % 2 == 0 { 0.5 } else { -0.5 };
            pos[(axis + 1) % 3] = (i & 1) as f32 - 0.5;
            pos[(axis + 2) % 3] = (i >> 1) as f32 - 0.5;
            m.vertices.push(ChunkVertex {
                pos,
                normal: face,
                u: 0,
                v: 0,
                tile: 0,
                block_light: 0,
                sky_light: 255,
                ao: 0,
                flags: 0,
            });
        }
        let winding = if face % 2 == 0 {
            [0, 1, 2, 1, 3, 2]
        } else {
            [2, 1, 0, 2, 3, 1]
        };
        m.indices.extend(winding.map(|i| base + i));
    }
    m
}
