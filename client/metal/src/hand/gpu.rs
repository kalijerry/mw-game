//! 第一人称手部通道的 macOS Metal GPU 实现。

use std::ptr::NonNull;

use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBlendFactor, MTLBlendOperation, MTLBuffer, MTLCommandBuffer, MTLCommandEncoder,
    MTLCompareFunction, MTLCullMode, MTLDepthStencilDescriptor, MTLDepthStencilState, MTLDevice,
    MTLLoadAction, MTLPixelFormat, MTLPrimitiveType, MTLRenderCommandEncoder,
    MTLRenderPassDescriptor, MTLRenderPipelineDescriptor, MTLRenderPipelineState,
    MTLResourceOptions, MTLSamplerAddressMode, MTLSamplerDescriptor, MTLSamplerMinMagFilter,
    MTLSamplerState, MTLStorageMode, MTLStoreAction, MTLTexture, MTLTextureDescriptor,
    MTLTextureUsage, MTLViewport, MTLWinding,
};

use super::setup::{hand_vertex_descriptor, upload_images};
use super::{HandDraw, HandLight, HAND_FOV};
use crate::device::MetalDevice;
use crate::scene::SceneUniforms;
use crate::shader::{compile_library, BindingSlot, ResourceMapEntry};
use crate::surface::OUTPUT_FORMAT;

const HAND_WGSL: &str = include_str!("../shaders/hand.wgsl");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct HandUniforms {
    proj: [f32; 16],
    axis_x: [f32; 4],
    axis_y: [f32; 4],
    axis_z: [f32; 4],
    light: [f32; 4],
    sun_dir: [f32; 4],
    sky_zenith: [f32; 4],
    sky_horizon: [f32; 4],
}

type SizedDepth = (u32, u32, Retained<ProtocolObject<dyn MTLTexture>>);

pub(crate) struct HandPass {
    pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    depth_state: Retained<ProtocolObject<dyn MTLDepthStencilState>>,
    sampler: Retained<ProtocolObject<dyn MTLSamplerState>>,
    depth_tex: Option<SizedDepth>,
    tex_key: Option<u64>,
    tex_array: Option<Retained<ProtocolObject<dyn MTLTexture>>>,
    vertex_buf: Option<Retained<ProtocolObject<dyn MTLBuffer>>>,
    vertex_count: usize,
    view_to_world: glam::Mat3,
    light: HandLight,
}

impl HandPass {
    pub(crate) fn new(device: &MetalDevice) -> Result<Self, String> {
        let bindings = [
            ResourceMapEntry {
                group: 0,
                binding: 0,
                slot: BindingSlot::Buffer(0),
            },
            ResourceMapEntry {
                group: 0,
                binding: 1,
                slot: BindingSlot::Texture(0),
            },
            ResourceMapEntry {
                group: 0,
                binding: 2,
                slot: BindingSlot::Sampler(0),
            },
        ];
        let lib = compile_library(&device.raw, HAND_WGSL, &bindings)?;
        let vs = lib.function("vs_hand")?;
        let fs = lib.function("fs_hand")?;
        let vd = hand_vertex_descriptor();
        let desc = MTLRenderPipelineDescriptor::new();
        desc.setVertexFunction(Some(&vs));
        desc.setFragmentFunction(Some(&fs));
        desc.setVertexDescriptor(Some(&vd));
        // SAFETY: 颜色附件 0 对应最终输出目标 `OUTPUT_FORMAT`。
        unsafe {
            let c0 = desc.colorAttachments().objectAtIndexedSubscript(0);
            c0.setPixelFormat(OUTPUT_FORMAT);
            c0.setBlendingEnabled(true);
            c0.setSourceRGBBlendFactor(MTLBlendFactor::SourceAlpha);
            c0.setDestinationRGBBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
            c0.setRgbBlendOperation(MTLBlendOperation::Add);
            c0.setSourceAlphaBlendFactor(MTLBlendFactor::One);
            c0.setDestinationAlphaBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
            c0.setAlphaBlendOperation(MTLBlendOperation::Add);
        }
        desc.setDepthAttachmentPixelFormat(MTLPixelFormat::Depth32Float);
        let pso = device.create_render_pipeline(&desc)?;

        let depth_desc = MTLDepthStencilDescriptor::new();
        depth_desc.setDepthCompareFunction(MTLCompareFunction::Less);
        depth_desc.setDepthWriteEnabled(true);
        let depth_state = device
            .raw
            .newDepthStencilStateWithDescriptor(&depth_desc)
            .ok_or_else(|| "创建手部 MTLDepthStencilState 失败".to_string())?;

        let sdesc = MTLSamplerDescriptor::new();
        sdesc.setMinFilter(MTLSamplerMinMagFilter::Nearest);
        sdesc.setMagFilter(MTLSamplerMinMagFilter::Nearest);
        sdesc.setSAddressMode(MTLSamplerAddressMode::ClampToEdge);
        sdesc.setTAddressMode(MTLSamplerAddressMode::ClampToEdge);
        let sampler = device
            .raw
            .newSamplerStateWithDescriptor(&sdesc)
            .ok_or_else(|| "创建手部 MTLSamplerState 失败".to_string())?;

        Ok(Self {
            pso,
            depth_state,
            sampler,
            depth_tex: None,
            tex_key: None,
            tex_array: None,
            vertex_buf: None,
            vertex_count: 0,
            view_to_world: glam::Mat3::IDENTITY,
            light: HandLight::default(),
        })
    }

    pub(crate) fn has_hand(&self) -> bool {
        self.vertex_count > 0 && self.tex_array.is_some()
    }

    pub(crate) fn set_hand(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        draw: Option<HandDraw<'_>>,
    ) {
        let Some(f) = draw.filter(|d| !d.vertices.is_empty() && !d.images.is_empty()) else {
            self.vertex_count = 0;
            return;
        };
        if self.tex_key != Some(f.key) || self.tex_array.is_none() {
            match upload_images(device, f.images) {
                Ok(tex) => {
                    self.tex_array = Some(tex);
                    self.tex_key = Some(f.key);
                }
                Err(_) => {
                    self.vertex_count = 0;
                    return;
                }
            }
        }
        let bytes: &[u8] = bytemuck::cast_slice(f.vertices);
        // SAFETY: `bytes` 非空且在同步拷贝调用期间保持有效。
        let vb = unsafe {
            device.newBufferWithBytes_length_options(
                NonNull::new_unchecked(bytes.as_ptr() as *mut std::ffi::c_void),
                bytes.len(),
                MTLResourceOptions::StorageModeShared,
            )
        };
        if let Some(vb) = vb {
            self.vertex_buf = Some(vb);
            self.vertex_count = f.vertices.len();
            self.view_to_world = f.view_to_world;
            self.light = f.light;
        } else {
            self.vertex_count = 0;
        }
    }

    pub(crate) fn encode(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        cmd: &ProtocolObject<dyn MTLCommandBuffer>,
        dst: &ProtocolObject<dyn MTLTexture>,
        output_size: [u32; 2],
        scene_u: &SceneUniforms,
    ) -> Result<(), String> {
        if !self.has_hand() {
            return Ok(());
        }
        let (w, h) = (output_size[0].max(1), output_size[1].max(1));
        self.ensure_depth(device, w, h)?;
        let (Some(vb), Some(tex)) = (&self.vertex_buf, &self.tex_array) else {
            return Ok(());
        };
        let depth_tex = &self.depth_tex.as_ref().unwrap().2;

        let pass = MTLRenderPassDescriptor::new();
        // SAFETY: 颜色附件 0 保留已解析的场景画面，深度附件清零为 1.0。
        unsafe {
            let c0 = pass.colorAttachments().objectAtIndexedSubscript(0);
            c0.setTexture(Some(dst));
            c0.setLoadAction(MTLLoadAction::Load);
            c0.setStoreAction(MTLStoreAction::Store);
        }
        let da = pass.depthAttachment();
        da.setTexture(Some(depth_tex));
        da.setLoadAction(MTLLoadAction::Clear);
        da.setStoreAction(MTLStoreAction::DontCare);
        da.setClearDepth(1.0);

        let encoder = cmd
            .renderCommandEncoderWithDescriptor(&pass)
            .ok_or_else(|| "创建手部 RenderCommandEncoder 失败".to_string())?;
        encoder.setViewport(MTLViewport {
            originX: 0.0,
            originY: 0.0,
            width: w as f64,
            height: h as f64,
            znear: 0.0,
            zfar: 1.0,
        });
        encoder.setFrontFacingWinding(MTLWinding::CounterClockwise);
        encoder.setCullMode(MTLCullMode::None);
        encoder.setRenderPipelineState(&self.pso);
        encoder.setDepthStencilState(Some(&self.depth_state));

        let proj = Mat4::perspective_rh(HAND_FOV.to_radians(), w as f32 / h as f32, 0.02, 8.0);
        let m = self.view_to_world;
        let u = HandUniforms {
            proj: proj.to_cols_array(),
            axis_x: m.x_axis.extend(0.0).to_array(),
            axis_y: m.y_axis.extend(0.0).to_array(),
            axis_z: m.z_axis.extend(0.0).to_array(),
            light: [self.light.sky, self.light.block, self.light.sun, 0.0],
            sun_dir: scene_u.sun_dir,
            sky_zenith: scene_u.sky_zenith,
            sky_horizon: scene_u.sky_horizon,
        };
        let u_bytes = bytemuck::bytes_of(&u);
        // SAFETY: 统一缓冲与顶点缓冲均归属当前设备并匹配着色器槽位。
        unsafe {
            let ptr = NonNull::new_unchecked(u_bytes.as_ptr() as *mut std::ffi::c_void);
            encoder.setVertexBytes_length_atIndex(ptr, u_bytes.len(), 0);
            encoder.setFragmentBytes_length_atIndex(ptr, u_bytes.len(), 0);
            encoder.setFragmentTexture_atIndex(Some(tex), 0);
            encoder.setFragmentSamplerState_atIndex(Some(&self.sampler), 0);
            encoder.setVertexBuffer_offset_atIndex(Some(vb), 0, 1);
            encoder.drawPrimitives_vertexStart_vertexCount(
                MTLPrimitiveType::Triangle,
                0,
                self.vertex_count,
            );
        }
        encoder.endEncoding();
        Ok(())
    }

    fn ensure_depth(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        w: u32,
        h: u32,
    ) -> Result<(), String> {
        if self
            .depth_tex
            .as_ref()
            .is_some_and(|(tw, th, _)| *tw == w && *th == h)
        {
            return Ok(());
        }
        // SAFETY: 宽高 >= 1，格式有效。
        let ddesc = unsafe {
            MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                MTLPixelFormat::Depth32Float,
                w as usize,
                h as usize,
                false,
            )
        };
        ddesc.setStorageMode(MTLStorageMode::Private);
        ddesc.setUsage(MTLTextureUsage::RenderTarget);
        let dt = device
            .newTextureWithDescriptor(&ddesc)
            .ok_or_else(|| "创建手部深度纹理失败".to_string())?;
        self.depth_tex = Some((w, h, dt));
        Ok(())
    }
}
