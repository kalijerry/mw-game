//! 原生 Metal 能量光束、炉心光球与池水蓝光叠加子通道（Additive 混合）。

use std::ptr::NonNull;

use bytemuck::{Pod, Zeroable};
use mw_scene::voxel::energy::EnergyBeam;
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

const MAX_BEAMS: usize = 64;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct EnergyGpuInst {
    from_r: [f32; 4],
    to_flat: [f32; 4],
    color: [f32; 4],
}

pub(super) struct EnergyLayer {
    pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    beams: Vec<EnergyBeam>,
}

impl EnergyLayer {
    pub(super) fn new(device: &MetalDevice, lib: &CompiledLibrary) -> Result<Self, String> {
        let vs = lib.function("vs_energy")?;
        let fs = lib.function("fs_energy")?;
        let vd = energy_vertex_descriptor();
        let pso = build_fx_pipeline(device, &vs, &fs, Some(&vd), true)?;
        Ok(Self {
            pso,
            beams: Vec::new(),
        })
    }

    pub(super) fn set_energy(&mut self, beams: &[EnergyBeam]) {
        self.beams.clear();
        self.beams.extend(beams.iter().take(MAX_BEAMS).copied());
    }

    pub(super) fn clear(&mut self) {
        self.beams.clear();
    }

    pub(super) fn count(&self) -> usize {
        self.beams.len()
    }

    pub(super) fn encode(
        &self,
        device: &ProtocolObject<dyn MTLDevice>,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        depth_state: &ProtocolObject<dyn MTLDepthStencilState>,
        origin: RenderOrigin,
    ) {
        if self.beams.is_empty() {
            return;
        }
        let inst: Vec<EnergyGpuInst> = self
            .beams
            .iter()
            .map(|b| {
                let a = origin.local_vec3(glam::DVec3::from_array(b.from));
                let c = origin.local_vec3(glam::DVec3::from_array(b.to));
                EnergyGpuInst {
                    from_r: [a.x, a.y, a.z, b.radius],
                    to_flat: [c.x, c.y, c.z, if b.flat { 1.0 } else { 0.0 }],
                    color: [b.color[0], b.color[1], b.color[2], 0.0],
                }
            })
            .collect();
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

fn energy_vertex_descriptor() -> Retained<MTLVertexDescriptor> {
    let vd = MTLVertexDescriptor::new();
    // SAFETY: 属性索引 0..3 对齐 48 字节 `EnergyGpuInst`（逐实例）。
    unsafe {
        for (idx, fmt, offset) in [
            (0, MTLVertexFormat::Float4, 0),
            (1, MTLVertexFormat::Float4, 16),
            (2, MTLVertexFormat::Float4, 32),
        ] {
            let a = vd.attributes().objectAtIndexedSubscript(idx);
            a.setFormat(fmt);
            a.setOffset(offset);
            a.setBufferIndex(1);
        }
        let l = vd.layouts().objectAtIndexedSubscript(1);
        l.setStride(std::mem::size_of::<EnergyGpuInst>());
        l.setStepFunction(MTLVertexStepFunction::PerInstance);
        l.setStepRate(1);
    }
    vd
}
