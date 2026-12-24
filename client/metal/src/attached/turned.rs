//! 跟随附着空间旋转的线框/标记立方体绘制子通道（如空间瞄准框）。

use std::ptr::NonNull;

use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Quat};
use mw_scene::scene::Cube;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBuffer, MTLDepthStencilState, MTLDevice, MTLIndexType, MTLPrimitiveType,
    MTLRenderCommandEncoder, MTLRenderPipelineState, MTLResourceOptions, MTLVertexDescriptor,
    MTLVertexFormat, MTLVertexStepFunction,
};

use crate::device::MetalDevice;
use crate::origin::RenderOrigin;
use crate::scene::build_mrt_pipeline;
use crate::shader::CompiledLibrary;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct TurnedInst {
    center: [f32; 3],
    size: [f32; 3],
    quat: [f32; 4],
    color: [f32; 4],
}

pub(super) struct TurnedLayer {
    pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    unit_vb: Retained<ProtocolObject<dyn MTLBuffer>>,
    unit_ib: Retained<ProtocolObject<dyn MTLBuffer>>,
    cubes: Vec<(Cube, Quat)>,
}

impl TurnedLayer {
    pub(super) fn new(device: &MetalDevice, lib: &CompiledLibrary) -> Result<Self, String> {
        let vd = turned_vd();
        let pso = build_mrt_pipeline(device, lib, "vs_turned", "fs_turned", Some(&vd))?;
        let (unit_vb, unit_ib) = build_unit_cube(&device.raw)?;
        Ok(Self {
            pso,
            unit_vb,
            unit_ib,
            cubes: Vec::new(),
        })
    }

    pub(super) fn set_cubes(&mut self, cubes: &[(Cube, Quat)]) {
        self.cubes.clear();
        self.cubes.extend_from_slice(cubes);
    }

    pub(super) fn clear(&mut self) {
        self.cubes.clear();
    }

    pub(super) fn count(&self) -> usize {
        self.cubes.len()
    }

    pub(super) fn encode(
        &self,
        device: &ProtocolObject<dyn MTLDevice>,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        depth_state: &ProtocolObject<dyn MTLDepthStencilState>,
        origin: RenderOrigin,
    ) {
        if self.cubes.is_empty() {
            return;
        }
        let inst: Vec<TurnedInst> = self
            .cubes
            .iter()
            .map(|(c, q)| {
                let r = ((c.color >> 16) & 0xff) as f32 / 255.0;
                let g = ((c.color >> 8) & 0xff) as f32 / 255.0;
                let b = (c.color & 0xff) as f32 / 255.0;
                TurnedInst {
                    center: origin.local_vec3(DVec3::from_array(c.center)).to_array(),
                    size: c.size,
                    quat: q.to_array(),
                    color: [r, g, b, c.glow],
                }
            })
            .collect();
        let bytes: &[u8] = bytemuck::cast_slice(&inst);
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
        // SAFETY: 顶点/实例/索引缓冲均归属当前设备并匹配槽位。
        unsafe {
            encoder.setVertexBuffer_offset_atIndex(Some(&self.unit_vb), 0, 1);
            encoder.setVertexBuffer_offset_atIndex(Some(&ibuf), 0, 2);
            encoder.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset_instanceCount(
                MTLPrimitiveType::Triangle, 36, MTLIndexType::UInt32, &self.unit_ib, 0, inst.len(),
            );
        }
    }
}

fn turned_vd() -> Retained<MTLVertexDescriptor> {
    let vd = MTLVertexDescriptor::new();
    // SAFETY: 槽 1 对齐 24 字节单位立方体顶点，槽 2 对齐 56 字节 `TurnedInst`。
    unsafe {
        for (idx, fmt, offset, buf) in [
            (0, MTLVertexFormat::Float3, 0, 1),
            (1, MTLVertexFormat::Float3, 12, 1),
            (2, MTLVertexFormat::Float3, 0, 2),
            (3, MTLVertexFormat::Float3, 12, 2),
            (4, MTLVertexFormat::Float4, 24, 2),
            (5, MTLVertexFormat::Float4, 40, 2),
        ] {
            let a = vd.attributes().objectAtIndexedSubscript(idx);
            a.setFormat(fmt);
            a.setOffset(offset);
            a.setBufferIndex(buf);
        }
        let l1 = vd.layouts().objectAtIndexedSubscript(1);
        l1.setStride(24);
        l1.setStepFunction(MTLVertexStepFunction::PerVertex);

        let l2 = vd.layouts().objectAtIndexedSubscript(2);
        l2.setStride(std::mem::size_of::<TurnedInst>());
        l2.setStepFunction(MTLVertexStepFunction::PerInstance);
        l2.setStepRate(1);
    }
    vd
}

type MtlBuf = Retained<ProtocolObject<dyn MTLBuffer>>;

fn build_unit_cube(device: &ProtocolObject<dyn MTLDevice>) -> Result<(MtlBuf, MtlBuf), String> {
    #[rustfmt::skip]
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        ([0., 0., 1.],  [[-0.5,-0.5, 0.5], [ 0.5,-0.5, 0.5], [ 0.5, 0.5, 0.5], [-0.5, 0.5, 0.5]]),
        ([0., 0.,-1.],  [[ 0.5,-0.5,-0.5], [-0.5,-0.5,-0.5], [-0.5, 0.5,-0.5], [ 0.5, 0.5,-0.5]]),
        ([1., 0., 0.],  [[ 0.5,-0.5, 0.5], [ 0.5,-0.5,-0.5], [ 0.5, 0.5,-0.5], [ 0.5, 0.5, 0.5]]),
        ([-1.,0., 0.],  [[-0.5,-0.5,-0.5], [-0.5,-0.5, 0.5], [-0.5, 0.5, 0.5], [-0.5, 0.5,-0.5]]),
        ([0., 1., 0.],  [[-0.5, 0.5, 0.5], [ 0.5, 0.5, 0.5], [ 0.5, 0.5,-0.5], [-0.5, 0.5,-0.5]]),
        ([0.,-1., 0.],  [[-0.5,-0.5,-0.5], [ 0.5,-0.5,-0.5], [ 0.5,-0.5, 0.5], [-0.5,-0.5, 0.5]]),
    ];
    let mut verts = Vec::with_capacity(24 * 6);
    let mut indices = Vec::with_capacity(36);
    for (i, (n, corners)) in faces.iter().enumerate() {
        let base = (i * 4) as u32;
        for &c in corners {
            verts.extend_from_slice(&c);
            verts.extend_from_slice(n);
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let vb_bytes: &[u8] = bytemuck::cast_slice(&verts);
    let ib_bytes: &[u8] = bytemuck::cast_slice(&indices);
    // SAFETY: 源切片非空且在同步拷贝调用期间保持有效。
    let vb = unsafe {
        device.newBufferWithBytes_length_options(
            NonNull::new_unchecked(vb_bytes.as_ptr() as *mut std::ffi::c_void),
            vb_bytes.len(),
            MTLResourceOptions::StorageModeShared,
        )
    }
    .ok_or_else(|| "创建旋转立方体顶点缓冲失败".to_string())?;
    // SAFETY: 源切片非空且在同步拷贝调用期间保持有效。
    let ib = unsafe {
        device.newBufferWithBytes_length_options(
            NonNull::new_unchecked(ib_bytes.as_ptr() as *mut std::ffi::c_void),
            ib_bytes.len(),
            MTLResourceOptions::StorageModeShared,
        )
    }
    .ok_or_else(|| "创建旋转立方体索引缓冲失败".to_string())?;
    Ok((vb, ib))
}
