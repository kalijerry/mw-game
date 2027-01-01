//! 离屏实验的区块加速结构。仅消费场景网格和修订号。
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use mw_scene::voxel::ChunkMesh;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::*;

use crate::scene::{relative_origin, Key};

#[derive(Default)]
pub struct Geometry {
    chunks: BTreeMap<Key, Cached>,
    pub tlas: Option<Tlas>,
}

struct Cached {
    revision: u64,
    blas: Blas,
}

struct Pending {
    chunk: Cached,
    size: BlasTriangleGeometrySizeDescriptor,
    vertices: Buffer,
    indices: Buffer,
}

pub struct BuildStats {
    pub rebuilt: usize,
    pub reused: usize,
    pub removed: usize,
    pub input_bytes: u64,
    pub elapsed: Duration,
}

impl Geometry {
    // 输入来自例子的完整快照，每个区块键只出现一次，按键排序。
    pub fn sync(
        &mut self,
        device: &Device,
        queue: &Queue,
        meshes: &[ChunkMesh],
    ) -> Result<Option<BuildStats>, String> {
        let start = Instant::now();
        let active: Vec<_> = meshes.iter().filter(|m| !m.opaque.is_empty()).collect();
        let removed = self
            .chunks
            .keys()
            .filter(|key| active.binary_search_by_key(key, |m| &m.key).is_err())
            .count();
        let pending: BTreeMap<_, _> = active
            .iter()
            .filter(|mesh| {
                self.chunks.get(&mesh.key).map(|entry| entry.revision) != Some(mesh.revision)
            })
            .map(|m| (m.key, Pending::new(device, m)))
            .collect();

        if self.tlas.is_some() && pending.is_empty() && removed == 0 {
            return Ok(None);
        }

        let mut tlas = device.create_tlas(&CreateTlasDescriptor {
            label: Some("chunk ray scene"),
            max_instances: active.len().max(1) as u32,
            flags: AccelerationStructureFlags::PREFER_FAST_BUILD,
            update_mode: AccelerationStructureUpdateMode::Build,
        });
        for (index, mesh) in active.iter().enumerate() {
            let cached = pending
                .get(&mesh.key)
                .map_or_else(|| &self.chunks[&mesh.key], |new| &new.chunk);
            let [x, y, z] = relative_origin(mesh.key).map(|value| value as f32);
            let translation = [1., 0., 0., x, 0., 1., 0., y, 0., 0., 1., z];
            tlas[index] = Some(TlasInstance::new(
                &cached.blas,
                translation,
                index as u32,
                0xff,
            ));
        }

        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor {
            label: Some("build chunk ray scene"),
        });
        let entries: Vec<_> = pending.values().map(Pending::entry).collect();
        encoder.build_acceleration_structures(&entries, [&tlas]);
        let submission = queue.submit([encoder.finish()]);
        super::wait(device, submission)?;

        let stats = BuildStats {
            rebuilt: pending.len(),
            reused: active.len() - pending.len(),
            removed,
            input_bytes: pending
                .values()
                .map(|new| new.vertices.size() + new.indices.size())
                .sum(),
            elapsed: start.elapsed(),
        };
        self.chunks
            .retain(|key, _| active.binary_search_by_key(&key, |m| &m.key).is_ok());
        self.chunks
            .extend(pending.into_iter().map(|(key, new)| (key, new.chunk)));
        self.tlas = Some(tlas);
        Ok(Some(stats))
    }
}

impl Pending {
    fn new(device: &Device, mesh: &ChunkMesh) -> Self {
        let positions: Vec<_> = mesh
            .opaque
            .vertices
            .iter()
            .map(|vertex| vertex.pos)
            .collect();
        let size = BlasTriangleGeometrySizeDescriptor {
            vertex_format: VertexFormat::Float32x3,
            vertex_count: positions.len() as u32,
            index_format: Some(IndexFormat::Uint32),
            index_count: Some(mesh.opaque.indices.len() as u32),
            flags: AccelerationStructureGeometryFlags::OPAQUE,
        };
        let blas = device.create_blas(
            &CreateBlasDescriptor {
                label: Some("chunk triangle acceleration"),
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
            chunk: Cached {
                revision: mesh.revision,
                blas,
            },
            size,
            vertices: upload("chunk ray positions", bytemuck::cast_slice(&positions)),
            indices: upload(
                "chunk ray indices",
                bytemuck::cast_slice(&mesh.opaque.indices),
            ),
        }
    }

    fn entry(&self) -> BlasBuildEntry<'_> {
        BlasBuildEntry {
            blas: &self.chunk.blas,
            geometry: BlasGeometries::TriangleGeometries(vec![BlasTriangleGeometry {
                size: &self.size,
                vertex_buffer: &self.vertices,
                first_vertex: 0,
                vertex_stride: size_of::<[f32; 3]>() as u64,
                index_buffer: Some(&self.indices),
                first_index: Some(0),
                transform_buffer: None,
                transform_buffer_offset: None,
            }]),
        }
    }
}
