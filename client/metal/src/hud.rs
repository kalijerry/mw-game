//! 原生 Metal `egui` 界面渲染器：直接将 `TexturesDelta` 与裁剪网格编入同一命令缓冲。
mod setup;

use std::collections::HashMap;
use std::ptr::NonNull;

use egui::epaint::Primitive;
use egui::{ClippedPrimitive, TextureId, TexturesDelta};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLCommandBuffer, MTLCommandEncoder, MTLCullMode, MTLDevice, MTLIndexType, MTLLoadAction,
    MTLPixelFormat, MTLPrimitiveType, MTLRenderCommandEncoder, MTLRenderPassDescriptor,
    MTLRenderPipelineState, MTLResourceOptions, MTLStorageMode, MTLStoreAction, MTLTexture,
    MTLTextureDescriptor, MTLTextureUsage, MTLViewport,
};

use crate::device::MetalDevice;

use self::setup::{
    build_hud_pipeline, clip_rect_to_scissor, extract_rgba, upload_region, wants_nearest,
    HudSamplers, HudUniforms, HudVertex,
};

struct HudTexture {
    tex: Retained<ProtocolObject<dyn MTLTexture>>,
    nearest: bool,
}

/// 原生 Metal `egui` 绘制通道（维护 `Linear` / `Nearest` 双采样器）。
pub(crate) struct HudPass {
    pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    samplers: HudSamplers,
    textures: HashMap<TextureId, HudTexture>,
}

impl HudPass {
    /// 构建 `egui` 渲染管线（支持预乘 Alpha 混合）与 `Linear` / `Nearest` 双采样器。
    pub(crate) fn new(device: &MetalDevice) -> Result<Self, String> {
        let (pso, samplers) = build_hud_pipeline(device)?;
        Ok(Self {
            pso,
            samplers,
            textures: HashMap::new(),
        })
    }

    /// 处理 `egui::TexturesDelta` 的创建、局部更新、采样过滤模式记录和释放。
    pub(crate) fn apply_textures(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        delta: &TexturesDelta,
    ) -> Result<(), String> {
        for (id, image_delta) in &delta.set {
            let nearest = wants_nearest(image_delta.options);
            let (width, height, rgba) = extract_rgba(&image_delta.image);
            if width == 0 || height == 0 {
                continue;
            }
            if let Some(pos) = image_delta.pos {
                if let Some(entry) = self.textures.get_mut(id) {
                    entry.nearest = nearest;
                    upload_region(&entry.tex, pos[0], pos[1], width, height, &rgba);
                    continue;
                }
            }
            // SAFETY: 宽高均 > 0，像素格式有效。
            let desc = unsafe {
                MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                    MTLPixelFormat::RGBA8Unorm,
                    width,
                    height,
                    false,
                )
            };
            desc.setStorageMode(MTLStorageMode::Shared);
            desc.setUsage(MTLTextureUsage::ShaderRead);
            let tex = device
                .newTextureWithDescriptor(&desc)
                .ok_or_else(|| "分配 egui 纹理失败".to_string())?;
            upload_region(&tex, 0, 0, width, height, &rgba);
            self.textures.insert(*id, HudTexture { tex, nearest });
        }
        for id in &delta.free {
            self.textures.remove(id);
        }
        Ok(())
    }

    /// 将 `egui` 裁剪图元绘制到目标纹理（叠加在已有 3D 画面之上）。
    pub(crate) fn encode(
        &self,
        device: &ProtocolObject<dyn MTLDevice>,
        cmd: &ProtocolObject<dyn MTLCommandBuffer>,
        target: &ProtocolObject<dyn MTLTexture>,
        output_size: [u32; 2],
        pixels_per_point: f32,
        primitives: &[ClippedPrimitive],
    ) -> Result<u32, String> {
        if primitives.is_empty() {
            return Ok(0);
        }
        let ppp = pixels_per_point.max(0.25);
        let pass = MTLRenderPassDescriptor::new();
        // SAFETY: 附件索引 0 为主目标，保留已有 3D 渲染结果。
        let att = unsafe { pass.colorAttachments().objectAtIndexedSubscript(0) };
        att.setTexture(Some(target));
        att.setLoadAction(MTLLoadAction::Load);
        att.setStoreAction(MTLStoreAction::Store);
        let encoder = cmd
            .renderCommandEncoderWithDescriptor(&pass)
            .ok_or_else(|| "创建 HUD RenderCommandEncoder 失败".to_string())?;
        encoder.setViewport(MTLViewport {
            originX: 0.0,
            originY: 0.0,
            width: output_size[0] as f64,
            height: output_size[1] as f64,
            znear: 0.0,
            zfar: 1.0,
        });
        encoder.setCullMode(MTLCullMode::None);
        encoder.setRenderPipelineState(&self.pso);

        let uniforms = HudUniforms {
            screen_size: [output_size[0] as f32 / ppp, output_size[1] as f32 / ppp],
            _pad: [0.0; 2],
        };
        let u_bytes = bytemuck::bytes_of(&uniforms);
        // SAFETY: `u_bytes` 为 16 字节局部数据，Metal 立即复制进命令缓冲。
        unsafe {
            encoder.setVertexBytes_length_atIndex(
                NonNull::new_unchecked(u_bytes.as_ptr() as *mut std::ffi::c_void),
                u_bytes.len(),
                0,
            );
        }

        let mut drawn = 0u32;
        for clipped in primitives {
            let Primitive::Mesh(mesh) = &clipped.primitive else {
                continue;
            };
            if mesh.vertices.is_empty() || mesh.indices.is_empty() {
                continue;
            }
            let Some(entry) = self.textures.get(&mesh.texture_id) else {
                continue;
            };
            let Some(scissor) = clip_rect_to_scissor(clipped.clip_rect, output_size, ppp) else {
                continue;
            };
            let verts: Vec<HudVertex> = mesh
                .vertices
                .iter()
                .map(|v| {
                    let c = v.color.to_array();
                    HudVertex {
                        pos: [v.pos.x, v.pos.y],
                        uv: [v.uv.x, v.uv.y],
                        color: [
                            c[0] as f32 / 255.0,
                            c[1] as f32 / 255.0,
                            c[2] as f32 / 255.0,
                            c[3] as f32 / 255.0,
                        ],
                    }
                })
                .collect();
            let vb_bytes: &[u8] = bytemuck::cast_slice(&verts);
            let ib_bytes: &[u8] = bytemuck::cast_slice(&mesh.indices);
            // SAFETY: 源字节非空且长度有效。
            let Some(vb) = (unsafe {
                device.newBufferWithBytes_length_options(
                    NonNull::new_unchecked(vb_bytes.as_ptr() as *mut std::ffi::c_void),
                    vb_bytes.len(),
                    MTLResourceOptions::StorageModeShared,
                )
            }) else {
                continue;
            };
            // SAFETY: 源字节非空且长度有效。
            let Some(ib) = (unsafe {
                device.newBufferWithBytes_length_options(
                    NonNull::new_unchecked(ib_bytes.as_ptr() as *mut std::ffi::c_void),
                    ib_bytes.len(),
                    MTLResourceOptions::StorageModeShared,
                )
            }) else {
                continue;
            };
            let sampler = if entry.nearest {
                &self.samplers.nearest
            } else {
                &self.samplers.linear
            };
            encoder.setScissorRect(scissor);
            // SAFETY: 顶点/索引缓冲、纹理与采样器全部属于同一设备，索引数量与缓冲一致。
            unsafe {
                encoder.setVertexBuffer_offset_atIndex(Some(&vb), 0, 1);
                encoder.setFragmentTexture_atIndex(Some(&entry.tex), 0);
                encoder.setFragmentSamplerState_atIndex(Some(sampler), 0);
                encoder.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(
                    MTLPrimitiveType::Triangle,
                    mesh.indices.len(),
                    MTLIndexType::UInt32,
                    &ib,
                    0,
                );
            }
            drawn += 1;
        }
        encoder.endEncoding();
        Ok(drawn)
    }
}
