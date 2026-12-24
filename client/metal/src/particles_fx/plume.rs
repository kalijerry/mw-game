//! 原生 Metal 冷却塔白汽软面片子通道（每口 44 团随风上浮，最多 16 口）。

use std::ptr::NonNull;

use bytemuck::{Pod, Zeroable};
use mw_scene::voxel::plume::{Plume, PlumeFade};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLCullMode, MTLDepthStencilState, MTLDevice, MTLPrimitiveType, MTLRenderCommandEncoder,
    MTLRenderPipelineState, MTLResourceOptions, MTLVertexDescriptor, MTLVertexFormat,
    MTLVertexStepFunction,
};

use super::gpu::build_fx_pipeline;
use crate::device::MetalDevice;
use crate::origin::RenderOrigin;
use crate::shader::CompiledLibrary;

const MAX_MOUTHS: usize = 16;
const PUFFS_PER_MOUTH: usize = 44;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PlumeGpuInst {
    pos_r: [f32; 4],
    info: [f32; 4],
}

pub(super) struct PlumeLayer {
    pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    fade: PlumeFade,
    mouths: Vec<Plume>,
}

impl PlumeLayer {
    pub(super) fn new(device: &MetalDevice, lib: &CompiledLibrary) -> Result<Self, String> {
        let vs = lib.function("vs_plume")?;
        let fs = lib.function("fs_plume")?;
        let vd = plume_vertex_descriptor();
        let pso = build_fx_pipeline(device, &vs, &fs, Some(&vd), false)?;
        Ok(Self {
            pso,
            fade: PlumeFade::default(),
            mouths: Vec::new(),
        })
    }

    pub(super) fn set_plumes(&mut self, plumes: &[Plume], dt: f32) {
        self.mouths.clear();
        self.fade.step(plumes, dt);
        for &p in self.fade.shown().take(MAX_MOUTHS) {
            if p.strength > 0.002 {
                self.mouths.push(p);
            }
        }
    }

    pub(super) fn clear(&mut self) {
        self.fade = PlumeFade::default();
        self.mouths.clear();
    }

    pub(super) fn count(&self) -> usize {
        self.mouths.len()
    }

    pub(super) fn encode(
        &self,
        device: &ProtocolObject<dyn MTLDevice>,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        depth_state: &ProtocolObject<dyn MTLDepthStencilState>,
        origin: RenderOrigin,
    ) {
        if self.mouths.is_empty() {
            return;
        }
        let mut inst = Vec::with_capacity(self.mouths.len() * PUFFS_PER_MOUTH);
        for m in &self.mouths {
            let local = origin.local_vec3(glam::DVec3::from_array(m.mouth));
            let row = PlumeGpuInst {
                pos_r: [local.x, local.y, local.z, m.radius],
                info: [m.strength, 0.0, 0.0, 0.0],
            };
            inst.extend(std::iter::repeat_n(row, PUFFS_PER_MOUTH));
        }
        let bytes: &[u8] = bytemuck::cast_slice(&inst);
        // SAFETY: `bytes` 非空且在同步拷贝调用期间保持有效。
        let Some(buf) = (unsafe {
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
        encoder.setCullMode(MTLCullMode::None);
        // SAFETY: 顶点描述符与缓冲槽位匹配 `particles_fx.wgsl`。
        unsafe {
            encoder.setVertexBuffer_offset_atIndex(Some(&buf), 0, 1);
            encoder.drawPrimitives_vertexStart_vertexCount_instanceCount(
                MTLPrimitiveType::TriangleStrip,
                0,
                4,
                inst.len(),
            );
        }
    }
}

fn plume_vertex_descriptor() -> Retained<MTLVertexDescriptor> {
    let vd = MTLVertexDescriptor::new();
    // SAFETY: 属性索引 0..2 对齐 32 字节 `PlumeGpuInst`（逐实例）。
    unsafe {
        for (idx, fmt, offset) in [
            (0, MTLVertexFormat::Float4, 0),
            (1, MTLVertexFormat::Float4, 16),
        ] {
            let a = vd.attributes().objectAtIndexedSubscript(idx);
            a.setFormat(fmt);
            a.setOffset(offset);
            a.setBufferIndex(1);
        }
        let l = vd.layouts().objectAtIndexedSubscript(1);
        l.setStride(std::mem::size_of::<PlumeGpuInst>());
        l.setStepFunction(MTLVertexStepFunction::PerInstance);
        l.setStepRate(1);
    }
    vd
}
