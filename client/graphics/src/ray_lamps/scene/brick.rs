//! 可按占用边界缩放和摆放的共享加速结构。
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::*;

pub(super) struct Cube {
    pub(super) blas: Blas,
    size: BlasTriangleGeometrySizeDescriptor,
    positions: Buffer,
    indices: Buffer,
}

impl Cube {
    pub(super) fn new(device: &Device) -> Self {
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

    pub(super) fn entry(&self) -> BlasBuildEntry<'_> {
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
