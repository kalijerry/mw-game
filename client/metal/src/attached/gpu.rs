//! `AttachedPass` 的 macOS GPU 实现：串联附着空间、动态实体网格、机器部件与旋转线框。

use glam::Quat;
use mw_scene::scene::Cube;
use mw_scene::voxel::parts::PartFrame;
use mw_scene::voxel::{ChunkMesh, MeshPart, Placement, RingBend, SpaceId};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBlendFactor, MTLBlendOperation, MTLCompareFunction, MTLDepthStencilDescriptor,
    MTLDepthStencilState, MTLDevice, MTLPixelFormat, MTLRenderCommandEncoder,
    MTLRenderPipelineDescriptor, MTLRenderPipelineState, MTLTriangleFillMode, MTLVertexDescriptor,
    MTLVertexFormat, MTLVertexStepFunction,
};

use super::parts::PartsLayer;
use super::spaces::SpacesLayer;
use super::turned::TurnedLayer;
use crate::device::MetalDevice;
use crate::mesh_convert::WorldVoxelVertex;
use crate::origin::{Coord, RenderOrigin};
use crate::scene::build_mrt_pipeline;
use crate::shader::{compile_library, BindingSlot, CompiledLibrary, ResourceMapEntry};
use crate::tiles::TileArray;

const ATTACHED_WGSL: &str = include_str!("../shaders/attached.wgsl");

pub(crate) struct AttachedPass {
    opaque_pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    trans_pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    depth_opaque: Retained<ProtocolObject<dyn MTLDepthStencilState>>,
    depth_trans: Retained<ProtocolObject<dyn MTLDepthStencilState>>,
    spaces: SpacesLayer,
    parts: PartsLayer,
    turned: TurnedLayer,
}

impl AttachedPass {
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
                slot: BindingSlot::Buffer(2),
            },
            ResourceMapEntry {
                group: 0,
                binding: 4,
                slot: BindingSlot::Texture(1),
            },
            ResourceMapEntry {
                group: 0,
                binding: 5,
                slot: BindingSlot::Texture(2),
            },
            ResourceMapEntry {
                group: 0,
                binding: 6,
                slot: BindingSlot::Texture(3),
            },
        ];
        let lib = compile_library(&device.raw, ATTACHED_WGSL, &bindings)?;
        let vd = world_vd();
        let opaque_pso =
            build_mrt_pipeline(device, &lib, "vs_space", "fs_attached_opaque", Some(&vd))?;
        let trans_pso = build_trans_pso(device, &lib, "vs_space", "fs_attached_translucent", &vd)?;

        let depth_opaque = make_depth(&device.raw, MTLCompareFunction::Less, true)?;
        let depth_trans = make_depth(&device.raw, MTLCompareFunction::Less, false)?;
        let parts = PartsLayer::new(device, &lib)?;
        let turned = TurnedLayer::new(device, &lib)?;
        Ok(Self {
            opaque_pso,
            trans_pso,
            depth_opaque,
            depth_trans,
            spaces: SpacesLayer::default(),
            parts,
            turned,
        })
    }

    pub(crate) fn remove_space(&mut self, id: SpaceId) {
        self.spaces.remove_space(id);
    }
    pub(crate) fn remove_space_chunk(&mut self, id: SpaceId, key: [Coord; 3]) {
        self.spaces.remove_space_chunk(id, key);
    }
    pub(crate) fn bend_space(&mut self, id: SpaceId, ring: RingBend) {
        self.spaces.bend_space(id, ring);
    }
    pub(crate) fn upload_space(
        &mut self,
        dev: &ProtocolObject<dyn MTLDevice>,
        id: SpaceId,
        meshes: &[ChunkMesh],
    ) {
        self.spaces.upload_space(dev, id, meshes);
    }
    pub(crate) fn hide_space(&mut self, id: SpaceId) {
        self.spaces.hide_space(id);
    }
    pub(crate) fn place_space(&mut self, id: SpaceId, place: Placement, cut: bool) {
        self.spaces.place_space(id, place, cut);
    }
    pub(crate) fn space_count(&self) -> usize {
        self.spaces.space_count()
    }
    pub(crate) fn set_dynamic_meshes(
        &mut self,
        dev: &ProtocolObject<dyn MTLDevice>,
        meshes: &[ChunkMesh],
    ) {
        self.spaces.set_dynamic(dev, meshes);
    }
    pub(crate) fn set_unseen_meshes(&mut self, meshes: &[ChunkMesh]) {
        self.spaces.set_unseen_count(meshes.len());
    }
    pub(crate) fn dynamic_mesh_count(&self) -> usize {
        self.spaces.dynamic_count()
    }
    pub(crate) fn has_part_shapes(&self) -> bool {
        self.parts.has_shapes()
    }
    pub(crate) fn set_part_shapes(
        &mut self,
        dev: &ProtocolObject<dyn MTLDevice>,
        meshes: &[MeshPart],
    ) {
        self.parts.set_shapes(dev, meshes);
    }
    pub(crate) fn set_parts(&mut self, frame: &PartFrame) {
        self.parts.set_parts(frame);
    }
    pub(crate) fn set_turned(&mut self, cubes: &[(Cube, Quat)]) {
        self.turned.set_cubes(cubes);
    }
    pub(crate) fn turned_count(&self) -> usize {
        self.turned.count()
    }

    pub(crate) fn clear_residuals(&mut self) {
        self.spaces.clear_dynamic();
        self.parts.clear_frame();
        self.turned.clear();
    }

    pub(crate) fn encode(
        &self,
        device: &ProtocolObject<dyn MTLDevice>,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        tiles: &TileArray,
        origin: RenderOrigin,
        wireframe: bool,
    ) {
        encoder.setTriangleFillMode(if wireframe {
            MTLTriangleFillMode::Lines
        } else {
            MTLTriangleFillMode::Fill
        });
        self.spaces.encode(
            encoder,
            tiles,
            &self.opaque_pso,
            &self.trans_pso,
            &self.depth_opaque,
            &self.depth_trans,
            origin,
        );
        self.parts
            .encode(device, encoder, tiles, &self.depth_opaque, origin);
        encoder.setTriangleFillMode(MTLTriangleFillMode::Fill);
        self.turned
            .encode(device, encoder, &self.depth_opaque, origin);
    }
}

fn world_vd() -> Retained<MTLVertexDescriptor> {
    let vd = MTLVertexDescriptor::new();
    // SAFETY: 属性索引 0..8 与缓冲槽 1 精确匹配 64 字节 `WorldVoxelVertex`。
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
        let l = vd.layouts().objectAtIndexedSubscript(1);
        l.setStride(std::mem::size_of::<WorldVoxelVertex>());
        l.setStepFunction(MTLVertexStepFunction::PerVertex);
    }
    vd
}

fn build_trans_pso(
    device: &MetalDevice,
    lib: &CompiledLibrary,
    vs_name: &str,
    fs_name: &str,
    vd: &MTLVertexDescriptor,
) -> Result<Retained<ProtocolObject<dyn MTLRenderPipelineState>>, String> {
    let vs = lib.function(vs_name)?;
    let fs = lib.function(fs_name)?;
    let desc = MTLRenderPipelineDescriptor::new();
    desc.setVertexFunction(Some(&vs));
    desc.setFragmentFunction(Some(&fs));
    desc.setVertexDescriptor(Some(vd));
    // SAFETY: 附件 0/1 与 ScenePass 共享同一套 MRT 格式。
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
    device.create_render_pipeline(&desc)
}

fn make_depth(
    device: &ProtocolObject<dyn MTLDevice>,
    cmp: MTLCompareFunction,
    write: bool,
) -> Result<Retained<ProtocolObject<dyn MTLDepthStencilState>>, String> {
    let desc = MTLDepthStencilDescriptor::new();
    desc.setDepthCompareFunction(cmp);
    desc.setDepthWriteEnabled(write);
    device
        .newDepthStencilStateWithDescriptor(&desc)
        .ok_or_else(|| "创建附着空间 MTLDepthStencilState 失败".to_string())
}
