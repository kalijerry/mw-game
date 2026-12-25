//! 合批生物共用的常驻造型缓冲（顶点、关节与索引），从 `creatures.rs` 拆分以控制文件规模。

use crate::voxel::layers::LayerTable;
use mw_scene::voxel::creature::CreatureShape;
use wgpu::*;

/// 一种造型在公共缓冲里的位置。
#[derive(Clone, Copy)]
pub(super) struct Span {
    pub(super) first: u32,
    pub(super) count: u32,
    pub(super) base: i32,
}

/// 全部造型。
pub(super) struct Stock {
    pub(super) revision: u64,
    pub(super) vertices: Buffer,
    pub(super) joints: Buffer,
    pub(super) indices: Buffer,
    pub(super) spans: Vec<Span>,
}

impl Stock {
    pub(super) fn new(
        device: &Device,
        queue: &Queue,
        layers: &LayerTable,
        (revision, shapes): (u64, &[CreatureShape]),
    ) -> Self {
        let (mut vertices, mut joints, mut indices) = (Vec::new(), Vec::new(), Vec::<u32>::new());
        let mut base = 0;
        let spans = shapes.iter().map(|shape| {
            let span = Span {
                first: indices.len() as u32,
                count: shape.mesh.indices.len() as u32,
                base,
            };
            vertices.extend(layers.pack(shape.mesh.vertices.iter()));
            joints.extend(shape.joints.iter().flat_map(|j| j.to_bytes()));
            indices.extend(&shape.mesh.indices);
            base += shape.mesh.vertices.len() as i32;
            span
        });
        let spans = spans.collect();
        let buffer = |label, bytes: &[u8], usage| {
            let buffer = device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size: bytes.len() as u64,
                usage: usage | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            queue.write_buffer(&buffer, 0, bytes);
            buffer
        };
        Self {
            revision,
            vertices: buffer("creature vertices", &vertices, BufferUsages::VERTEX),
            joints: buffer("creature joints", &joints, BufferUsages::VERTEX),
            indices: buffer(
                "creature indices",
                bytemuck::cast_slice(&indices),
                BufferUsages::INDEX,
            ),
            spans,
        }
    }
}
