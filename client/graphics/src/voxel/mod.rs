//! Chunk-mesh drawing: upload by revision, frustum culling, sky and fog.
//! The caller owns the render pass; this type only records draws into it.
mod arena;
#[doc(hidden)]
pub mod batch;
#[cfg(test)]
mod batch_tests;
mod chunk_store;
mod chunk_table;
pub mod compose;
mod dynamic;
mod frame;
mod gpu_buf;
pub mod layers;
pub mod pack;
pub mod pack_load;
#[cfg(test)]
mod pack_load_tests;
mod pipelines;
mod range_alloc;
mod select;
#[cfg(test)]
mod select_tests;
pub mod shadow;
mod shadow_cache;
mod stats;
pub mod textures;

pub use stats::VoxelStats;

use arena::Arena;
use batch::{BatchPlan, DrawIndexedIndirectArgs};
use chunk_table::ChunkTable;
use dynamic::DynamicRing;
use gpu_buf::GrowBuffer;
use mw_scene::voxel::sky::SkyState;
use pack::ShaderPack;
use textures::TileSet;
use wgpu::*;

/// Initial capacity hint for the growable chunk origins buffer (no longer truncates draws).
pub const INITIAL_DRAWN_CAP: usize = 4096;
/// Most chunks drawn into the shadow map; the nearest win.
pub const MAX_SHADOW: usize = 1024;
/// One chunk origin (xyz + pad) per draw in the origins storage buffer.
const ORIGIN_BYTES: u64 = 16;
/// Byte size of one indirect indexed draw command.
const INDIRECT_BYTES: u64 = std::mem::size_of::<DrawIndexedIndirectArgs>() as u64;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals {
    view_proj: [f32; 16],
    inv_view_proj: [f32; 16],
    eye_time: [f32; 4],
    sun: [f32; 4],
    fog: [f32; 4],
    range: [f32; 4],
    zenith: [f32; 4],
    horizon: [f32; 4],
    light_vp: [f32; 16],
    shadow: [f32; 4],
}

// 不支持间接执行的设备也不能创建带 INDIRECT 用途的缓冲。
struct IndirectBuffers {
    shadow: GrowBuffer,
    opaque: GrowBuffer,
    translucent: GrowBuffer,
}

impl IndirectBuffers {
    fn new(device: &Device) -> Self {
        let buffer = |label, count| {
            GrowBuffer::new(
                device,
                label,
                INDIRECT_BYTES * count,
                BufferUsages::INDIRECT | BufferUsages::COPY_DST,
            )
        };
        Self {
            shadow: buffer("shadow indirect", MAX_SHADOW as u64),
            opaque: buffer("opaque indirect", INITIAL_DRAWN_CAP as u64),
            translucent: buffer("translucent indirect", 1024),
        }
    }
}

pub struct VoxelRenderer {
    opaque: RenderPipeline,
    translucent: RenderPipeline,
    sky: RenderPipeline,
    globals: Buffer,
    origins: GrowBuffer,
    origin_layout: BindGroupLayout,
    /// 投射阴影的区块由近到远，与它们的批计划；和主画面共用 `origins`。
    shadow_order: select::NearFar,
    shadow_plan: BatchPlan,
    shadow_heads: Vec<u32>,
    shadow_cache: shadow_cache::ShadowCache,
    shadow_dirty: bool,
    dynamic_origin_group: BindGroup,
    dynamic: DynamicRing,
    groups: [BindGroup; 3],
    chunks: ChunkTable,
    arena: Arena,
    /// Independent pool for translucent parts so strict back-to-front order stays batched.
    translucent_arena: Arena,
    /// Kept for copying chunk meshes into the arena.
    queue: Queue,
    /// 主画面的可见区块与批计划，跨帧沿用。
    selection: select::Selection,
    indirect: Option<IndirectBuffers>,
    last_stats: VoxelStats,
    /// 上一次 `prepare` 的剔除、排序、批计划、写缓冲耗时。
    prepare_times: [std::time::Duration; 4],
    shadow: Option<shadow::Shadow>,
    shadow_on: bool,
    srgb: bool,
    /// Distance where fog starts and ends, in blocks.
    pub fog: [f32; 2],
    /// Optional sky override derived from the authoritative environment snapshot.
    pub sky_override: Option<SkyState>,
    pub pack_origin: String,
    /// 贴图槽位到纹理数组层的表，上传顶点时套用。
    layers: layers::LayerTable,
}

impl VoxelRenderer {
    /// Builds pipelines from `pack`. A pack that fails validation is replaced
    /// by the built-in baseline, and the reason is returned in the log line.
    pub fn new(
        device: &Device,
        queue: &Queue,
        format: TextureFormat,
        samples: u32,
        mdi: bool,
        tiles: &TileSet,
        pack: &ShaderPack,
    ) -> Result<Self, String> {
        let limit = device.limits().max_texture_array_layers as usize;
        let layers = layers::dedupe(tiles, limit);
        if layers.dropped > 0 {
            eprintln!(
                "贴图超过显卡纹理数组的 {limit} 层上限：{} 张不同的图画成缺失贴图",
                layers.dropped
            );
        }
        let tiles = &layers.set;
        let built = match pipelines::build(device, queue, format, samples, tiles, pack) {
            Err(e)
                if pack.tier == pack::Tier::High || pack.origin != ShaderPack::builtin().origin =>
            {
                eprintln!("着色器包 {} 不可用，改用内置基础档：{e}", pack.origin);
                let builtin = ShaderPack::builtin();
                (
                    pipelines::build(device, queue, format, samples, tiles, &builtin)?,
                    builtin,
                )
            }
            other => (other?, pack.clone()),
        };
        let (b, used) = built;
        let origin_usage = BufferUsages::STORAGE | BufferUsages::COPY_DST;
        Ok(Self {
            opaque: b.opaque,
            translucent: b.translucent,
            sky: b.sky,
            globals: b.globals,
            origins: GrowBuffer::from_existing(
                b.origins,
                ORIGIN_BYTES * INITIAL_DRAWN_CAP as u64,
                "chunk origins",
                origin_usage,
            ),
            origin_layout: b.origin_layout,
            shadow_order: select::NearFar::default(),
            shadow_heads: Vec::new(),
            shadow_plan: BatchPlan::default(),
            shadow_cache: shadow_cache::ShadowCache::default(),
            shadow_dirty: false,
            dynamic_origin_group: b.dynamic_origin_group,
            dynamic: DynamicRing::new(device),
            layers: layers.table,
            groups: b.groups,
            shadow: b.shadow,
            shadow_on: false,
            chunks: ChunkTable::default(),
            arena: Arena::default(),
            translucent_arena: Arena::default(),
            queue: queue.clone(),
            selection: select::Selection::default(),
            indirect: mdi.then(|| IndirectBuffers::new(device)),
            last_stats: VoxelStats::default(),
            prepare_times: Default::default(),
            srgb: format.is_srgb(),
            fog: [90., 150.],
            sky_override: None,
            pack_origin: used.origin,
        })
    }
}
