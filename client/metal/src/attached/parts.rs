//! 实例化立体机器部件合批绘制（形状常驻显存，姿态按 64 位 [`RenderOrigin`] 实时减原点）。

use std::ptr::NonNull;

use bytemuck::{Pod, Zeroable};
use mw_scene::voxel::parts::{PartFrame, PartInstance, PartRun};
use mw_scene::voxel::MeshPart;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBuffer, MTLDepthStencilState, MTLDevice, MTLIndexType, MTLPrimitiveType,
    MTLRenderCommandEncoder, MTLRenderPipelineState, MTLResourceOptions, MTLTexture,
    MTLVertexDescriptor, MTLVertexFormat, MTLVertexStepFunction,
};

use super::mesh::bind_attached_fragment_resources;
use crate::device::MetalDevice;
use crate::mesh_convert::{convert_scene_vertex, WorldVoxelVertex};
use crate::origin::RenderOrigin;
use crate::scene::build_mrt_pipeline;
use crate::shader::CompiledLibrary;
use crate::tiles::TileArray;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PartGpuInst {
    row0: [f32; 4],
    row1: [f32; 4],
    row2: [f32; 4],
    light: [f32; 2],
}

#[derive(Clone, Copy)]
struct ShapeRange {
    first: usize,
    count: usize,
    base: isize,
}

struct PartStock {
    vb: Retained<ProtocolObject<dyn MTLBuffer>>,
    ib: Retained<ProtocolObject<dyn MTLBuffer>>,
    shapes: Vec<ShapeRange>,
}

pub(super) struct PartsLayer {
    pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    stock: Option<PartStock>,
    instances: Vec<PartInstance>,
    runs: Vec<PartRun>,
}

impl PartsLayer {
    pub(super) fn new(device: &MetalDevice, lib: &CompiledLibrary) -> Result<Self, String> {
        let vd = parts_vertex_descriptor();
        let pso = build_mrt_pipeline(device, lib, "vs_part", "fs_attached_opaque", Some(&vd))?;
        Ok(Self {
            pso,
            stock: None,
            instances: Vec::new(),
            runs: Vec::new(),
        })
    }

    pub(super) fn has_shapes(&self) -> bool {
        self.stock.is_some()
    }

    pub(super) fn set_shapes(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        meshes: &[MeshPart],
    ) {
        let mut verts: Vec<WorldVoxelVertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let mut shapes: Vec<ShapeRange> = Vec::with_capacity(meshes.len());
        let mut base = 0isize;
        for m in meshes {
            let usable = m.is_valid() && !m.is_empty();
            shapes.push(ShapeRange {
                first: indices.len(),
                count: if usable { m.indices.len() } else { 0 },
                base,
            });
            if usable {
                verts.extend(m.vertices.iter().map(convert_scene_vertex));
                indices.extend(&m.indices);
                base += m.vertices.len() as isize;
            }
        }
        self.clear_frame();
        if indices.is_empty() {
            self.stock = None;
            return;
        }
        let vb_bytes: &[u8] = bytemuck::cast_slice(&verts);
        let ib_bytes: &[u8] = bytemuck::cast_slice(&indices);
        // SAFETY: 源切片非空且在同步拷贝调用期间保持有效。
        let (Some(vb), Some(ib)) = (
            unsafe {
                device.newBufferWithBytes_length_options(
                    NonNull::new_unchecked(vb_bytes.as_ptr() as *mut std::ffi::c_void),
                    vb_bytes.len(),
                    MTLResourceOptions::StorageModeShared,
                )
            },
            unsafe {
                device.newBufferWithBytes_length_options(
                    NonNull::new_unchecked(ib_bytes.as_ptr() as *mut std::ffi::c_void),
                    ib_bytes.len(),
                    MTLResourceOptions::StorageModeShared,
                )
            },
        ) else {
            self.stock = None;
            return;
        };
        self.stock = Some(PartStock { vb, ib, shapes });
    }

    pub(super) fn set_parts(&mut self, frame: &PartFrame) {
        self.instances.clear();
        self.instances.extend_from_slice(&frame.instances);
        self.runs.clear();
        self.runs.extend_from_slice(&frame.runs);
    }

    pub(super) fn clear_frame(&mut self) {
        self.instances.clear();
        self.runs.clear();
    }

    pub(super) fn has_draw(&self) -> bool {
        self.stock.is_some() && !self.runs.is_empty()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn encode(
        &self,
        device: &ProtocolObject<dyn MTLDevice>,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        tiles: &TileArray,
        shadow_tex: &ProtocolObject<dyn MTLTexture>,
        hand_lamp_world: [f64; 4],
        depth_state: &ProtocolObject<dyn MTLDepthStencilState>,
        origin: RenderOrigin,
    ) {
        let Some(stock) = self.stock.as_ref().filter(|_| !self.runs.is_empty()) else {
            return;
        };
        let [ox, oz] = origin.blocks();
        let gpu_inst: Vec<PartGpuInst> = self
            .instances
            .iter()
            .map(|inst| PartGpuInst {
                row0: [
                    inst.rows[0][0] as f32,
                    inst.rows[0][1] as f32,
                    inst.rows[0][2] as f32,
                    (inst.rows[0][3] - ox as f64) as f32,
                ],
                row1: inst.rows[1].map(|v| v as f32),
                row2: [
                    inst.rows[2][0] as f32,
                    inst.rows[2][1] as f32,
                    inst.rows[2][2] as f32,
                    (inst.rows[2][3] - oz as f64) as f32,
                ],
                light: [inst.light[0] as f32 / 255.0, inst.light[1] as f32 / 255.0],
            })
            .collect();
        if gpu_inst.is_empty() {
            return;
        }
        let bytes: &[u8] = bytemuck::cast_slice(&gpu_inst);
        // SAFETY: `bytes` 非空且在同步拷贝调用期间保持有效。
        let Some(ibuf) = (unsafe {
            device.newBufferWithBytes_length_options(
                NonNull::new_unchecked(bytes.as_ptr() as *mut std::ffi::c_void),
                bytes.len(),
                MTLResourceOptions::StorageModeShared,
            )
        }) else {
            return;
        };
        encoder.setRenderPipelineState(&self.pso);
        encoder.setDepthStencilState(Some(depth_state));
        bind_attached_fragment_resources(encoder, tiles, shadow_tex, origin, hand_lamp_world);
        // SAFETY: 顶点/实例/索引缓冲均归属当前设备并匹配槽位。
        unsafe {
            encoder.setVertexBuffer_offset_atIndex(Some(&stock.vb), 0, 1);
            encoder.setVertexBuffer_offset_atIndex(Some(&ibuf), 0, 3);
            for run in &self.runs {
                let start = (run.first + run.hidden) as usize;
                let end = (run.first + run.count) as usize;
                if end <= start || end > gpu_inst.len() {
                    continue;
                }
                let Some(shape) = stock.shapes.get(run.shape as usize).filter(|s| s.count > 0)
                else {
                    continue;
                };
                encoder.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset_instanceCount_baseVertex_baseInstance(
                    MTLPrimitiveType::Triangle,
                    shape.count,
                    MTLIndexType::UInt32,
                    &stock.ib,
                    shape.first * std::mem::size_of::<u32>(),
                    end - start,
                    shape.base,
                    start,
                );
            }
        }
    }
}

fn parts_vertex_descriptor() -> Retained<MTLVertexDescriptor> {
    let vd = MTLVertexDescriptor::new();
    // SAFETY: 槽 1 对齐 64 字节 `WorldVoxelVertex`，槽 3 对齐 56 字节 `PartGpuInst`。
    unsafe {
        for (idx, fmt, offset) in [
            (0, MTLVertexFormat::Float3, 0),
            (1, MTLVertexFormat::Float3, 12),
            (2, MTLVertexFormat::Float2, 24),
            (3, MTLVertexFormat::UInt, 32),
            (4, MTLVertexFormat::Float, 36),
            (5, MTLVertexFormat::Float2, 40),
            (6, MTLVertexFormat::Float3, 48),
            (7, MTLVertexFormat::UInt, 60),
        ] {
            let a = vd.attributes().objectAtIndexedSubscript(idx);
            a.setFormat(fmt);
            a.setOffset(offset);
            a.setBufferIndex(1);
        }
        for (idx, fmt, offset) in [
            (8, MTLVertexFormat::Float4, 0),
            (9, MTLVertexFormat::Float4, 16),
            (10, MTLVertexFormat::Float4, 32),
            (11, MTLVertexFormat::Float2, 48),
        ] {
            let a = vd.attributes().objectAtIndexedSubscript(idx);
            a.setFormat(fmt);
            a.setOffset(offset);
            a.setBufferIndex(3);
        }
        let l1 = vd.layouts().objectAtIndexedSubscript(1);
        l1.setStride(std::mem::size_of::<WorldVoxelVertex>());
        l1.setStepFunction(MTLVertexStepFunction::PerVertex);

        let l3 = vd.layouts().objectAtIndexedSubscript(3);
        l3.setStride(std::mem::size_of::<PartGpuInst>());
        l3.setStepFunction(MTLVertexStepFunction::PerInstance);
        l3.setStepRate(1);
    }
    vd
}
