//! 原生 Metal 载具各向异性装甲受损叠加层通道。
//!
//! 与 `mw-graphics` 保持相同的 56 字节顶点布局与着色器语义，不改动 `ChunkVertex`
//! 的 20 字节布局及 6 位 `flags`。空列表时提前返回，零 GPU 绑定与绘制调用。

use bytemuck::{Pod, Zeroable};
use mw_scene::scene::armor_overlay::ArmorOverlayList;

use crate::types::CompiledMsl;

/// 原生 Metal 装甲叠加层 WGSL 着色器源码。
pub const ARMOR_OVERLAY_WGSL: &str = include_str!("shaders/armor_overlay.wgsl");

/// WGPU 与 Metal 双后端共用的 56 字节紧致装甲叠加层顶点布局。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct ArmorOverlayGpuVertex {
    /// 相对于当前渲染原点（或相机参考原点）的位置。
    pub pos: [f32; 3],
    /// 世界空间单位外法线。
    pub normal: [f32; 3],
    /// 定向条带贴图坐标（`uv.x` 沿条主轴）。
    pub uv: [f32; 2],
    /// `[damage, dent, scorch, oriented_seam_mask]`。
    pub params: [f32; 4],
    /// `[block_light, sky_light]`，范围 `0.0..=1.0`。
    pub light: [f32; 2],
}

/// 将 GPU 无关的 [`ArmorOverlayList`] 打包为减去 `[ox, 0, oz]` 原点后的紧致顶点数组。
#[must_use]
pub fn pack_vertices(
    list: &ArmorOverlayList,
    origin_blocks: [i64; 2],
) -> Vec<ArmorOverlayGpuVertex> {
    let [ox, oz] = origin_blocks.map(|v| v as f64);
    list.vertices
        .iter()
        .map(|v| ArmorOverlayGpuVertex {
            pos: [
                (v.pos[0] - ox) as f32,
                v.pos[1] as f32,
                (v.pos[2] - oz) as f32,
            ],
            normal: v.normal,
            uv: v.uv,
            params: v.params,
            light: v.light,
        })
        .collect()
}

/// 将 [`ARMOR_OVERLAY_WGSL`] 通过 `naga` 编译为 MSL 源码（非 macOS 返回不支持错误）。
pub fn compile_armor_overlay_msl() -> Result<CompiledMsl, String> {
    crate::compile_wgsl_to_msl(ARMOR_OVERLAY_WGSL)
}

#[cfg(target_os = "macos")]
mod gpu {
    use std::ptr::NonNull;

    use mw_scene::scene::armor_overlay::ArmorOverlayList;
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_metal::{
        MTLBlendFactor, MTLBlendOperation, MTLBuffer, MTLCompareFunction, MTLCullMode,
        MTLDepthStencilDescriptor, MTLDepthStencilState, MTLDevice, MTLIndexType, MTLPixelFormat,
        MTLPrimitiveType, MTLRenderCommandEncoder, MTLRenderPipelineDescriptor,
        MTLRenderPipelineState, MTLResourceOptions, MTLVertexDescriptor, MTLVertexFormat,
        MTLVertexStepFunction,
    };

    use super::{pack_vertices, ArmorOverlayGpuVertex, ARMOR_OVERLAY_WGSL};
    use crate::device::MetalDevice;
    use crate::shader::{compile_library, BindingSlot, ResourceMapEntry};

    /// 原生 Metal 装甲受损叠加层绘制通道与显存缓冲。
    pub(crate) struct ArmorOverlayPass {
        pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
        depth_state: Retained<ProtocolObject<dyn MTLDepthStencilState>>,
        vertex_buf: Option<Retained<ProtocolObject<dyn MTLBuffer>>>,
        index_buf: Option<Retained<ProtocolObject<dyn MTLBuffer>>>,
        index_count: usize,
    }

    impl ArmorOverlayPass {
        /// 编译装甲叠加层着色器并创建带透明混合与深度偏移的 MRT 渲染管线。
        pub(crate) fn new(device: &MetalDevice) -> Result<Self, String> {
            let bindings = [ResourceMapEntry {
                group: 0,
                binding: 0,
                slot: BindingSlot::Buffer(0),
            }];
            let lib = compile_library(&device.raw, ARMOR_OVERLAY_WGSL, &bindings)?;
            let vs = lib.function("vs_armor_overlay")?;
            let fs = lib.function("fs_armor_overlay")?;
            let vd = armor_vertex_descriptor();
            let desc = MTLRenderPipelineDescriptor::new();
            desc.setVertexFunction(Some(&vs));
            desc.setFragmentFunction(Some(&fs));
            desc.setVertexDescriptor(Some(&vd));
            // SAFETY: 附件 0 (color) 和 1 (motion) 与 ScenePass 共享同一 MRT 描述符。
            unsafe {
                let c0 = desc.colorAttachments().objectAtIndexedSubscript(0);
                c0.setPixelFormat(MTLPixelFormat::RGBA16Float);
                c0.setBlendingEnabled(true);
                c0.setSourceRGBBlendFactor(MTLBlendFactor::SourceAlpha);
                c0.setDestinationRGBBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
                c0.setRgbBlendOperation(MTLBlendOperation::Add);
                c0.setSourceAlphaBlendFactor(MTLBlendFactor::One);
                c0.setDestinationAlphaBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
                c0.setAlphaBlendOperation(MTLBlendOperation::Add);

                desc.colorAttachments()
                    .objectAtIndexedSubscript(1)
                    .setPixelFormat(MTLPixelFormat::RG16Float);
            }
            desc.setDepthAttachmentPixelFormat(MTLPixelFormat::Depth32Float);
            let pso = device.create_render_pipeline(&desc)?;

            let depth_desc = MTLDepthStencilDescriptor::new();
            depth_desc.setDepthCompareFunction(MTLCompareFunction::LessEqual);
            depth_desc.setDepthWriteEnabled(false);
            let depth_state = device
                .raw
                .newDepthStencilStateWithDescriptor(&depth_desc)
                .ok_or_else(|| "创建装甲叠加层 MTLDepthStencilState 失败".to_string())?;

            Ok(Self {
                pso,
                depth_state,
                vertex_buf: None,
                index_buf: None,
                index_count: 0,
            })
        }

        /// 更新叠加层网格；传 `None` 或空列表时立即清空并早退，不分配或写入任何 GPU 缓冲。
        pub(crate) fn set_overlay(
            &mut self,
            device: &ProtocolObject<dyn MTLDevice>,
            list: Option<&ArmorOverlayList>,
            origin_blocks: [i64; 2],
        ) {
            let Some(ov) = list.filter(|ov| !ov.is_empty()) else {
                self.index_count = 0;
                return;
            };
            let verts = pack_vertices(ov, origin_blocks);
            let v_bytes: &[u8] = bytemuck::cast_slice(&verts);
            let i_bytes: &[u8] = bytemuck::cast_slice(&ov.indices);
            // SAFETY: 源切片非空且在同步拷贝调用期间保持有效。
            let vb = unsafe {
                device.newBufferWithBytes_length_options(
                    NonNull::new_unchecked(v_bytes.as_ptr() as *mut std::ffi::c_void),
                    v_bytes.len(),
                    MTLResourceOptions::StorageModeShared,
                )
            };
            // SAFETY: 源切片非空且在同步拷贝调用期间保持有效。
            let ib = unsafe {
                device.newBufferWithBytes_length_options(
                    NonNull::new_unchecked(i_bytes.as_ptr() as *mut std::ffi::c_void),
                    i_bytes.len(),
                    MTLResourceOptions::StorageModeShared,
                )
            };
            if let (Some(vb), Some(ib)) = (vb, ib) {
                self.vertex_buf = Some(vb);
                self.index_buf = Some(ib);
                self.index_count = ov.indices.len();
            } else {
                self.index_count = 0;
            }
        }

        /// 当前待绘制的索引数量（空列表时为 `0`）。
        #[cfg(test)]
        pub(crate) fn index_count(&self) -> usize {
            self.index_count
        }

        /// 在活跃的场景 `MTLRenderCommandEncoder` 中绘制叠加层；空列表时立即早退。
        pub(crate) fn encode(&self, encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>) -> u32 {
            if self.index_count == 0 {
                return 0;
            }
            let (Some(vb), Some(ib)) = (&self.vertex_buf, &self.index_buf) else {
                return 0;
            };
            encoder.setRenderPipelineState(&self.pso);
            encoder.setDepthStencilState(Some(&self.depth_state));
            encoder.setDepthBias_slopeScale_clamp(-3.0, -1.5, 0.0);
            encoder.setCullMode(MTLCullMode::Back);
            // SAFETY: 缓冲与索引数量在 `set_overlay` 时经校验一致，归属当前设备。
            unsafe {
                encoder.setVertexBuffer_offset_atIndex(Some(vb), 0, 1);
                encoder.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(
                    MTLPrimitiveType::Triangle,
                    self.index_count,
                    MTLIndexType::UInt32,
                    ib,
                    0,
                );
            }
            encoder.setDepthBias_slopeScale_clamp(0.0, 0.0, 0.0);
            encoder.setCullMode(MTLCullMode::None);
            (self.index_count / 3) as u32
        }
    }

    fn armor_vertex_descriptor() -> Retained<MTLVertexDescriptor> {
        let vd = MTLVertexDescriptor::new();
        // SAFETY: 属性索引 0..5 与缓冲槽 1 精确匹配 `ArmorOverlayGpuVertex` (`#[repr(C)]`)。
        unsafe {
            let layouts = [
                (0, MTLVertexFormat::Float3, 0),
                (1, MTLVertexFormat::Float3, 12),
                (2, MTLVertexFormat::Float2, 24),
                (3, MTLVertexFormat::Float4, 32),
                (4, MTLVertexFormat::Float2, 48),
            ];
            for (idx, fmt, offset) in layouts {
                let a = vd.attributes().objectAtIndexedSubscript(idx);
                a.setFormat(fmt);
                a.setOffset(offset);
                a.setBufferIndex(1);
            }
            let layout = vd.layouts().objectAtIndexedSubscript(1);
            layout.setStride(std::mem::size_of::<ArmorOverlayGpuVertex>());
            layout.setStepFunction(MTLVertexStepFunction::PerVertex);
        }
        vd
    }
}

#[cfg(target_os = "macos")]
pub(crate) use self::gpu::ArmorOverlayPass;

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;
    use mw_scene::scene::armor_overlay::{ArmorOverlayEntry, ArmorOverlayLod, SEAM_POS_U};

    #[test]
    fn gpu_vertex_layout_matches_wgpu_56_bytes_and_empty_pack() {
        assert_eq!(std::mem::size_of::<ArmorOverlayGpuVertex>(), 56);
        assert!(pack_vertices(&ArmorOverlayList::new(), [0, 0]).is_empty());

        let entry = ArmorOverlayEntry {
            cell: [4100, 12, -4090],
            face: 4,
            damage: 0.85,
            dent: 0.4,
            scorch: 0.5,
            seam_mask: SEAM_POS_U,
            light: [0.2, 0.9],
            ..Default::default()
        };
        let list = ArmorOverlayList::build(
            &[entry],
            DVec3::new(4100.0, 12.0, -4090.0),
            &ArmorOverlayLod::default(),
        );
        let packed = pack_vertices(&list, [4096, -4096]);
        assert_eq!(packed.len(), 4);
        assert!((packed[0].pos[0] - 4.0).abs() < 1e-4);
        assert_eq!(packed[0].light, [0.2, 0.9]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn metal_armor_overlay_compiles_and_skips_empty_list() {
        let msl = compile_armor_overlay_msl().expect("compile armor_overlay.wgsl to MSL");
        assert!(msl.msl_name("vs_armor_overlay").is_some());
        assert!(msl.msl_name("fs_armor_overlay").is_some());

        let dev = crate::device::MetalDevice::open(None).expect("open Metal device");
        let mut pass = ArmorOverlayPass::new(&dev).expect("build ArmorOverlayPass");
        assert_eq!(pass.index_count(), 0);
        pass.set_overlay(&dev.raw, Some(&ArmorOverlayList::new()), [0, 0]);
        assert_eq!(pass.index_count(), 0);
    }
}
