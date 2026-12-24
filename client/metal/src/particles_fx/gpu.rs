//! 通用粒子、能量光束、冷却塔白汽与监控屏特效的 macOS Metal GPU 实现。

use std::ptr::NonNull;

use mw_scene::voxel::energy::EnergyBeam;
use mw_scene::voxel::monitor::Monitor;
use mw_scene::voxel::particles::Particle;
use mw_scene::voxel::plume::Plume;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBlendFactor, MTLBlendOperation, MTLCompareFunction, MTLCullMode, MTLDepthStencilDescriptor,
    MTLDepthStencilState, MTLDevice, MTLPixelFormat, MTLPrimitiveType, MTLRenderCommandEncoder,
    MTLRenderPipelineDescriptor, MTLRenderPipelineState, MTLResourceOptions, MTLTexture,
    MTLVertexDescriptor, MTLVertexFormat, MTLVertexStepFunction,
};

use super::energy::EnergyLayer;
use super::monitors::MonitorLayer;
use super::plume::PlumeLayer;
use super::sprites::make_sprite_array;
use super::{pack_particles, ParticleGpuInst};
use crate::device::MetalDevice;
use crate::origin::RenderOrigin;
use crate::shader::{compile_library, BindingSlot, ResourceMapEntry};
use crate::tiles::{TileArray, TILE_PAGES};

pub(super) const FX_WGSL: &str = include_str!("../shaders/particles_fx.wgsl");

pub(crate) struct ParticlesFxPass {
    pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    depth_state: Retained<ProtocolObject<dyn MTLDepthStencilState>>,
    sprites: Retained<ProtocolObject<dyn MTLTexture>>,
    particles: Vec<Particle>,
    energy: EnergyLayer,
    plumes: PlumeLayer,
    monitors: MonitorLayer,
}

impl ParticlesFxPass {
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
            ResourceMapEntry {
                group: 0,
                binding: 3,
                slot: BindingSlot::Texture(1),
            },
            ResourceMapEntry {
                group: 0,
                binding: 4,
                slot: BindingSlot::Texture(2),
            },
            ResourceMapEntry {
                group: 0,
                binding: 5,
                slot: BindingSlot::Texture(3),
            },
            ResourceMapEntry {
                group: 0,
                binding: 6,
                slot: BindingSlot::Texture(4),
            },
        ];
        let lib = compile_library(&device.raw, FX_WGSL, &bindings)?;
        let vs = lib.function("vs_particle")?;
        let fs = lib.function("fs_particle")?;
        let vd = particle_vertex_descriptor();
        let pso = build_fx_pipeline(device, &vs, &fs, Some(&vd), false)?;

        let dd = MTLDepthStencilDescriptor::new();
        dd.setDepthCompareFunction(MTLCompareFunction::LessEqual);
        dd.setDepthWriteEnabled(false);
        let depth_state = device
            .raw
            .newDepthStencilStateWithDescriptor(&dd)
            .ok_or_else(|| "创建粒子 MTLDepthStencilState 失败".to_string())?;
        let sprites = make_sprite_array(&device.raw)?;
        let energy = EnergyLayer::new(device, &lib)?;
        let plumes = PlumeLayer::new(device, &lib)?;
        let monitors = MonitorLayer::new(device)?;
        Ok(Self {
            pso,
            depth_state,
            sprites,
            particles: Vec::new(),
            energy,
            plumes,
            monitors,
        })
    }

    pub(crate) fn set_particles(&mut self, list: &[Particle]) {
        self.particles.clear();
        self.particles.extend_from_slice(list);
    }

    pub(crate) fn clear_particles(&mut self) {
        self.particles.clear();
    }

    pub(crate) fn particle_count(&self) -> usize {
        self.particles.len()
    }

    pub(crate) fn set_energy(&mut self, beams: &[EnergyBeam]) {
        self.energy.set_energy(beams);
    }

    pub(crate) fn energy_count(&self) -> usize {
        self.energy.count()
    }

    pub(crate) fn set_plumes(&mut self, plumes: &[Plume], dt: f32) {
        self.plumes.set_plumes(plumes, dt);
    }

    pub(crate) fn clear_plumes(&mut self) {
        self.plumes.clear();
    }

    pub(crate) fn plume_count(&self) -> usize {
        self.plumes.count()
    }

    pub(crate) fn set_monitors(&mut self, monitors: Vec<Monitor>) {
        self.monitors.set_monitors(monitors);
    }

    pub(crate) fn monitor_count(&self) -> usize {
        self.monitors.count()
    }

    pub(crate) fn clear_residuals(&mut self) {
        self.particles.clear();
        self.energy.clear();
        self.plumes.clear();
        self.monitors.clear();
    }

    pub(crate) fn encode(
        &self,
        device: &ProtocolObject<dyn MTLDevice>,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        tiles: &TileArray,
        origin: RenderOrigin,
        eye_world: glam::DVec3,
    ) {
        self.monitors.encode(device, encoder, origin, eye_world);
        self.energy
            .encode(device, encoder, &self.depth_state, origin);
        self.plumes
            .encode(device, encoder, &self.depth_state, origin);
        if self.particles.is_empty() {
            return;
        }
        let inst = pack_particles(&self.particles, origin);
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
        encoder.setDepthStencilState(Some(&self.depth_state));
        encoder.setCullMode(MTLCullMode::None);
        // SAFETY: 纹理页、精灵数组、采样器与实例缓冲匹配 `particles_fx.wgsl`。
        unsafe {
            for page in 0..TILE_PAGES {
                encoder.setFragmentTexture_atIndex(Some(tiles.page(page)), page);
            }
            encoder.setFragmentTexture_atIndex(Some(&self.sprites), 4);
            encoder.setFragmentSamplerState_atIndex(Some(&tiles.sampler), 0);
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

pub(super) fn build_fx_pipeline(
    device: &MetalDevice,
    vs: &ProtocolObject<dyn objc2_metal::MTLFunction>,
    fs: &ProtocolObject<dyn objc2_metal::MTLFunction>,
    vd: Option<&MTLVertexDescriptor>,
    additive: bool,
) -> Result<Retained<ProtocolObject<dyn MTLRenderPipelineState>>, String> {
    let desc = MTLRenderPipelineDescriptor::new();
    desc.setVertexFunction(Some(vs));
    desc.setFragmentFunction(Some(fs));
    if let Some(v) = vd {
        desc.setVertexDescriptor(Some(v));
    }
    // SAFETY: 附件 0/1 与 ScenePass 的 MRT 格式一致。
    unsafe {
        let c0 = desc.colorAttachments().objectAtIndexedSubscript(0);
        c0.setPixelFormat(MTLPixelFormat::RGBA16Float);
        c0.setBlendingEnabled(true);
        if additive {
            c0.setSourceRGBBlendFactor(MTLBlendFactor::One);
            c0.setDestinationRGBBlendFactor(MTLBlendFactor::One);
            c0.setSourceAlphaBlendFactor(MTLBlendFactor::One);
            c0.setDestinationAlphaBlendFactor(MTLBlendFactor::One);
        } else {
            c0.setSourceRGBBlendFactor(MTLBlendFactor::SourceAlpha);
            c0.setDestinationRGBBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
            c0.setSourceAlphaBlendFactor(MTLBlendFactor::One);
            c0.setDestinationAlphaBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
        }
        c0.setRgbBlendOperation(MTLBlendOperation::Add);
        c0.setAlphaBlendOperation(MTLBlendOperation::Add);
        desc.colorAttachments()
            .objectAtIndexedSubscript(1)
            .setPixelFormat(MTLPixelFormat::RG16Float);
    }
    desc.setDepthAttachmentPixelFormat(MTLPixelFormat::Depth32Float);
    device.create_render_pipeline(&desc)
}

fn particle_vertex_descriptor() -> Retained<MTLVertexDescriptor> {
    let vd = MTLVertexDescriptor::new();
    // SAFETY: 属性索引 0..4 对齐 64 字节 `ParticleGpuInst`（逐实例）。
    unsafe {
        for (idx, fmt, offset) in [
            (0, MTLVertexFormat::Float4, 0),
            (1, MTLVertexFormat::Float4, 16),
            (2, MTLVertexFormat::Float4, 32),
            (3, MTLVertexFormat::UInt4, 48),
        ] {
            let a = vd.attributes().objectAtIndexedSubscript(idx);
            a.setFormat(fmt);
            a.setOffset(offset);
            a.setBufferIndex(1);
        }
        let l = vd.layouts().objectAtIndexedSubscript(1);
        l.setStride(std::mem::size_of::<ParticleGpuInst>());
        l.setStepFunction(MTLVertexStepFunction::PerInstance);
        l.setStepRate(1);
    }
    vd
}
