//! 把当前体素网格里的遮挡盒按区块组织进实验加速结构。
use std::collections::BTreeMap;

use crate::grid::CELLS;
use glam::Vec3;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::*;

mod brick;
mod cover;
mod gate;
use brick::Mesh;
use cover::{can_block, cover, solid, Cover, MAX_BOXES};

type GridKey = [i32; 3];
const RADIUS: i32 = 2;
const EDGE: i32 = 16;
pub(super) const INSTANCES: u32 = ((2 * RADIUS + 1) as u32).pow(3);
pub(super) const BLAS_PRIMITIVES: u32 = MAX_BOXES as u32 * 12;

struct Chunk {
    cover: Cover,
    blas: Option<Blas>,
}

struct Build {
    tlas: Tlas,
    group: BindGroup,
    meshes: Vec<(GridKey, Mesh)>,
}

#[derive(Default)]
pub(crate) struct Scene {
    chunks: BTreeMap<GridKey, Chunk>,
    centre: Option<GridKey>,
    dirty: bool,
    wall_heights: u128,
    group: Option<BindGroup>,
    pub(crate) lamp_cache: Option<super::cube_cache::Cache>,
    failed: bool,
    reported: bool,
}

impl Scene {
    pub(crate) fn replace(
        &mut self,
        previous: Option<GridKey>,
        key: GridKey,
        cells: &[u32; CELLS],
    ) {
        if self.failed {
            return;
        }
        if let Some(old) = previous.filter(|old| *old != key) {
            self.remove(old);
        }
        let cover = cover(cells);
        if cover.boxes.is_empty() {
            self.remove(key);
            return;
        }
        if let Some(old) = self.chunks.get_mut(&key) {
            if old.cover.boxes == cover.boxes {
                old.cover = cover;
                return;
            }
        }
        self.chunks.insert(key, Chunk { cover, blas: None });
        self.changed(key);
    }

    pub(crate) fn remove(&mut self, key: GridKey) {
        if self.chunks.remove(&key).is_some() {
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

    /// 仅在局部至少两盏中程灯隔着连续实心屏障时准备方向缓存。
    pub(crate) fn worth_caching(&self, eye: Vec3, lights: super::cube_cache::Lights) -> bool {
        if self.failed || lights.count() < 2 || !eye.is_finite() || eye.abs().max_element() > 32768.
        {
            return false;
        }
        gate::enough_walls(eye.to_array(), lights.positions(), |voxel| {
            let key = voxel.map(|v| v.div_euclid(EDGE));
            self.chunks.get(&key).is_some_and(|chunk| {
                chunk
                    .cover
                    .solid(voxel.map(|v| v.rem_euclid(EDGE) as usize))
            })
        })
    }

    pub(crate) fn group(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        layout: &BindGroupLayout,
        eye: Vec3,
        heights: [f32; 2],
    ) -> Option<(&BindGroup, bool)> {
        if self.failed || !eye.is_finite() || eye.abs().max_element() > 32768. {
            return None;
        }
        let centre = eye
            .to_array()
            .map(|v| (v.floor() as i32).div_euclid(2 * EDGE) * 2);
        if self.centre != Some(centre) {
            // 平移时释放离开近场的底层结构，保留仍在近场的区块。
            for (key, chunk) in &mut self.chunks {
                if key
                    .iter()
                    .zip(centre)
                    .any(|(k, c)| k.abs_diff(c) > RADIUS as u32)
                {
                    chunk.blas = None;
                }
            }
        }
        if self.dirty || self.centre != Some(centre) {
            self.centre = Some(centre);
            self.dirty = false;
            self.group = None;
            self.wall_heights = self.wall_heights(centre);
        }
        let bottom = (centre[1] - RADIUS) * EDGE;
        let height = (2 * RADIUS + 1) * EDGE;
        // 仅在附近确实有可能挡住长侧射线的实体或复杂几何时启用完整硬件管线。
        let [lo, hi] = [(heights[0] - 2.).floor(), (heights[1] + 2.).ceil()]
            .map(|y| (y as i32 - bottom).clamp(0, height));
        if self.wall_heights & height_mask(lo, hi) == 0 {
            return None;
        }
        let mut submitted = false;
        if self.group.is_none() {
            mw_trace::zone!("draw.scene.ray-lighting.build");
            match crate::guarded(device, || self.build(device, layout, centre)) {
                Ok(Some(Build {
                    tlas,
                    group,
                    meshes,
                })) => {
                    let entries: Vec<_> = meshes.iter().map(|(_, mesh)| mesh.entry()).collect();
                    encoder.build_acceleration_structures(&entries, [&tlas]);
                    submitted = true;
                    for (key, mesh) in meshes {
                        self.chunks.get_mut(&key).expect("区块仍在场景内").blas = Some(mesh.blas);
                    }
                    if !self.reported {
                        eprintln!("场景打光的硬件遮挡结构已提交");
                        self.reported = true;
                    }
                    self.group = Some(group);
                }
                Ok(None) => self.group = None,
                Err(error) => {
                    eprintln!("硬件灯光查询结构不可用，沿用体素步进（{error}）");
                    self.disable();
                }
            }
        }
        self.group.as_ref().map(|group| (group, submitted))
    }

    fn disable(&mut self) {
        self.failed = true;
        self.group = None;
        self.lamp_cache = None;
        self.chunks.clear();
    }

    pub(crate) fn prepare_cache(
        &mut self,
        device: &Device,
        layout: &super::cube_cache::Layout,
    ) -> bool {
        if self.failed {
            return false;
        }
        if self.lamp_cache.is_none() {
            match crate::guarded(device, || super::cube_cache::Cache::new(device, layout)) {
                Ok(cache) => self.lamp_cache = Some(cache),
                Err(error) => {
                    eprintln!("硬件灯光方向缓存不可用，沿用体素步进（{error}）");
                    self.disable();
                    return false;
                }
            }
        }
        true
    }

    fn active_chunks(&self, centre: GridKey) -> Vec<(GridKey, &Chunk)> {
        let spans = centre.map(|v| v - RADIUS..=v + RADIUS);
        let mut chunks = Vec::new();
        for x in spans[0].clone() {
            for y in spans[1].clone() {
                for z in spans[2].clone() {
                    let key = [x, y, z];
                    if let Some(chunk) = self.chunks.get(&key) {
                        chunks.push((key, chunk));
                    }
                }
            }
        }
        chunks
    }

    fn wall_heights(&self, centre: GridKey) -> u128 {
        let bottom = (centre[1] - RADIUS) * EDGE;
        let mut heights = 0;
        for (key, chunk) in self.active_chunks(centre) {
            let y = key[1] * EDGE - bottom;
            heights |= u128::from(chunk.cover.walls) << y;
        }
        heights
    }

    fn build(&self, device: &Device, layout: &BindGroupLayout, centre: GridKey) -> Option<Build> {
        let chunks = self.active_chunks(centre);
        if chunks.is_empty() {
            return None;
        }
        if mw_trace::recording() {
            static BOXES: mw_trace::Site =
                mw_trace::Site::new("ray lighting boxes", file!(), line!());
            let count: usize = chunks.iter().map(|(_, c)| c.cover.boxes.len()).sum();
            mw_trace::plot(&BOXES, count as f64);
        }
        let mut tlas = device.create_tlas(&CreateTlasDescriptor {
            label: Some("lamp visibility occupancy"),
            max_instances: chunks.len() as u32,
            flags: AccelerationStructureFlags::PREFER_FAST_BUILD,
            update_mode: AccelerationStructureUpdateMode::Build,
        });
        let mut meshes = Vec::new();
        for (index, (key, chunk)) in chunks.into_iter().enumerate() {
            let blas = match &chunk.blas {
                Some(blas) => blas,
                None => {
                    meshes.push((key, Mesh::new(device, &chunk.cover.boxes)));
                    &meshes.last().unwrap().1.blas
                }
            };
            let [x, y, z] = key.map(|v| (v * EDGE) as f32);
            let transform = [1., 0., 0., x, 0., 1., 0., y, 0., 0., 1., z];
            tlas[index] = Some(TlasInstance::new(blas, transform, 0, 0xff));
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
        Some(Build {
            tlas,
            group,
            meshes,
        })
    }
}

fn height_mask(low: i32, high: i32) -> u128 {
    ((1u128 << high) - 1) ^ ((1u128 << low) - 1)
}

pub(crate) fn occlusion_changed(old: &[u32], new: &[u32]) -> bool {
    old.iter()
        .zip(new)
        .any(|(&a, &b)| can_block(a) != can_block(b) || solid(a) != solid(b))
}
