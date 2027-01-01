//! 把当前体素网格里可能遮光的 4³ 小块放进实验加速结构。
use std::collections::BTreeMap;

use crate::grid::{occupied, CELLS, LAMP_ONLY, SHAPED};
use glam::Vec3;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::*;

type GridKey = [i32; 3];
const RADIUS: i32 = 2;
const EDGE: i32 = 16;
// GPU 局部坐标下覆盖步进的取样偏移及浮点舍入。射线只用这些盒子判定能否提前结束。
const PAD: f32 = 1. / 32.;
const EMPTY: u16 = u16::MAX;

#[derive(Default)]
pub(crate) struct Scene {
    boxes: BTreeMap<GridKey, [u16; 64]>,
    centre: Option<GridKey>,
    dirty: bool,
    unit: Option<Blas>,
    group: Option<BindGroup>,
    failed: bool,
}

impl Scene {
    pub(crate) fn replace(
        &mut self,
        previous: Option<GridKey>,
        key: GridKey,
        cells: &[u32; CELLS],
    ) {
        if let Some(old) = previous.filter(|old| *old != key) {
            self.remove(old);
        }
        let boxes = blockers(cells);
        if boxes == [EMPTY; 64] {
            self.remove(key);
        } else if self.boxes.insert(key, boxes) != Some(boxes) {
            self.changed(key);
        }
    }

    pub(crate) fn remove(&mut self, key: GridKey) {
        if self.boxes.remove(&key).is_some() {
            self.changed(key);
        }
    }

    fn changed(&mut self, key: GridKey) {
        self.dirty |= self.centre.is_some_and(|c| {
            key.into_iter()
                .zip(c)
                .all(|(k, at)| k.abs_diff(at) <= RADIUS as u32)
        });
    }

    pub(crate) fn group(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        layout: &BindGroupLayout,
        eye: Vec3,
    ) -> Option<(&BindGroup, bool)> {
        if self.failed || !eye.is_finite() || eye.abs().max_element() > 32768. {
            return None;
        }
        let centre = eye
            .to_array()
            .map(|v| (v.floor() as i32).div_euclid(2 * EDGE) * 2);
        let mut submitted = false;
        if self.dirty || self.centre != Some(centre) {
            mw_trace::zone!("draw.scene.ray-lighting.build");
            self.centre = Some(centre);
            self.dirty = false;
            match crate::guarded(device, || self.build(device, layout, centre)) {
                Ok(Some((tlas, cube, group))) => {
                    let entry = cube.as_ref().map(Cube::entry);
                    encoder.build_acceleration_structures(entry.iter(), [&tlas]);
                    submitted = true;
                    if let Some(cube) = cube {
                        self.unit = Some(cube.blas);
                    }
                    if self.group.is_none() {
                        eprintln!("硬件灯光查询已进入场景打光");
                    }
                    self.group = Some(group);
                }
                Ok(None) => self.group = None,
                Err(error) => {
                    eprintln!("硬件灯光查询结构不可用，沿用体素步进（{error}）");
                    self.failed = true;
                    self.group = None;
                }
            }
        }
        self.group.as_ref().map(|group| (group, submitted))
    }

    fn build(
        &self,
        device: &Device,
        layout: &BindGroupLayout,
        centre: GridKey,
    ) -> Option<(Tlas, Option<Cube>, BindGroup)> {
        let spans = centre.map(|v| v - RADIUS..=v + RADIUS);
        let mut chunks = Vec::new();
        for x in spans[0].clone() {
            for y in spans[1].clone() {
                for z in spans[2].clone() {
                    let key = [x, y, z];
                    if let Some(boxes) = self.boxes.get(&key) {
                        chunks.push((key, boxes));
                    }
                }
            }
        }
        let count = chunks
            .iter()
            .flat_map(|(_, boxes)| boxes.iter())
            .filter(|&&bits| bits != EMPTY)
            .count() as u32;
        if count == 0 {
            return None;
        }
        if mw_trace::recording() {
            static BOXES: mw_trace::Site =
                mw_trace::Site::new("ray lighting boxes", file!(), line!());
            mw_trace::plot(&BOXES, f64::from(count));
        }
        let new_cube = self.unit.is_none().then(|| Cube::new(device));
        let cube = self
            .unit
            .as_ref()
            .or(new_cube.as_ref().map(|cube| &cube.blas))?;
        let mut tlas = device.create_tlas(&CreateTlasDescriptor {
            label: Some("lamp visibility occupancy"),
            max_instances: count,
            flags: AccelerationStructureFlags::PREFER_FAST_BUILD,
            update_mode: AccelerationStructureUpdateMode::Build,
        });
        let mut index = 0;
        for (key, boxes) in chunks {
            for (bit, &bounds) in (0..).zip(boxes).filter(|(_, b)| **b != EMPTY) {
                let [x, y, z] = [bit % 4, bit / 16, bit / 4 % 4];
                let [low, high] = endpoints(bounds);
                let at: [f32; 3] = std::array::from_fn(|i| {
                    (key[i] * EDGE + [x, y, z][i] * 4 + low[i]) as f32 - PAD
                });
                let [sx, sy, sz] =
                    std::array::from_fn(|i| (high[i] - low[i] + 1) as f32 + PAD * 2.);
                let [x, y, z] = at;
                let transform = [sx, 0., 0., x, 0., sy, 0., y, 0., 0., sz, z];
                tlas[index] = Some(TlasInstance::new(cube, transform, 0, 0xff));
                index += 1;
            }
        }
        let edge = |delta| {
            let [x, y, z] = centre.map(|v| ((v + delta) * EDGE) as f32);
            [x, y, z, 0.]
        };
        let bounds = [edge(-RADIUS), edge(RADIUS + 1)];
        let bounds = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("lamp visibility coverage"),
            contents: bytemuck::bytes_of(&bounds),
            usage: BufferUsages::UNIFORM,
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("lamp visibility"),
            layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: tlas.as_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: bounds.as_entire_binding(),
                },
            ],
        });
        Some((tlas, new_cube, group))
    }
}

// 4³ 内的局部两角各用 6 位。紧贴占用区域，避免平地和薄墙外面的射线碰到空余空间。
fn endpoints(bits: u16) -> [[i32; 3]; 2] {
    [0, 6].map(|corner| [0, 2, 4].map(|axis| i32::from((bits >> (axis + corner)) & 3)))
}

pub(crate) fn occlusion_changed(old: &[u32], new: &[u32]) -> bool {
    old.iter()
        .zip(new)
        .any(|(&a, &b)| can_block(a) != can_block(b))
}

fn can_block(cell: u32) -> bool {
    occupied(cell) && (cell & SHAPED) != LAMP_ONLY
}

fn blockers(cells: &[u32; CELLS]) -> [u16; 64] {
    let mut boxes = [EMPTY; 64];
    for (i, &cell) in cells.iter().enumerate() {
        // 小灯体沿着找灯的射线一直被旧步进忽略。其他表面用整格包住，包括盒子和镂空贴图。
        if can_block(cell) {
            let [x, y, z] = [(i % 4) as i32, (i / 256 % 4) as i32, (i / 16 % 4) as i32];
            let at = i % 16 / 4 + i / 64 % 4 * 4 + i / 1024 * 16;
            let mut bounds = 0;
            let [low, high] = endpoints(boxes[at]);
            for (axis, p) in [x, y, z].into_iter().enumerate() {
                let end = if boxes[at] == EMPTY {
                    p
                } else {
                    high[axis].max(p)
                };
                bounds |= (low[axis].min(p) as u16) << (axis * 2);
                bounds |= (end as u16) << (axis * 2 + 6);
            }
            boxes[at] = bounds;
        }
    }
    boxes
}

struct Cube {
    blas: Blas,
    size: BlasTriangleGeometrySizeDescriptor,
    positions: Buffer,
    indices: Buffer,
}

impl Cube {
    fn new(device: &Device) -> Self {
        let positions: [[f32; 3]; 8] =
            std::array::from_fn(|i| [1, 2, 4].map(|axis| f32::from(i & axis != 0)));
        #[rustfmt::skip]
        let indices: [u16; 36] = [
            0,2,1, 1,2,3,  4,5,6, 5,7,6,
            0,1,4, 1,5,4,  2,6,3, 3,6,7,
            0,4,2, 2,4,6,  1,3,5, 3,7,5,
        ];
        let size = BlasTriangleGeometrySizeDescriptor {
            vertex_format: VertexFormat::Float32x3,
            vertex_count: positions.len() as u32,
            index_format: Some(IndexFormat::Uint16),
            index_count: Some(indices.len() as u32),
            flags: AccelerationStructureGeometryFlags::OPAQUE,
        };
        let blas = device.create_blas(
            &CreateBlasDescriptor {
                label: Some("lamp visibility brick"),
                flags: AccelerationStructureFlags::PREFER_FAST_TRACE,
                update_mode: AccelerationStructureUpdateMode::Build,
            },
            BlasGeometrySizeDescriptors::Triangles {
                descriptors: vec![size.clone()],
            },
        );
        let upload = |label, contents| {
            device.create_buffer_init(&BufferInitDescriptor {
                label: Some(label),
                contents,
                usage: BufferUsages::BLAS_INPUT,
            })
        };
        Self {
            blas,
            size,
            positions: upload("lamp box positions", bytemuck::cast_slice(&positions)),
            indices: upload("lamp box indices", bytemuck::cast_slice(&indices)),
        }
    }

    fn entry(&self) -> BlasBuildEntry<'_> {
        BlasBuildEntry {
            blas: &self.blas,
            geometry: BlasGeometries::TriangleGeometries(vec![BlasTriangleGeometry {
                size: &self.size,
                vertex_buffer: &self.positions,
                first_vertex: 0,
                vertex_stride: 12,
                index_buffer: Some(&self.indices),
                first_index: Some(0),
                transform_buffer: None,
                transform_buffer_offset: None,
            }]),
        }
    }
}
