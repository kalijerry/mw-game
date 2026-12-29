//! 动态网格（掉落物与生物）的 3 槽可增长环形合并缓冲与运动矢量管线。
//!
//! [`DynamicRing::set_staged`] 仅在 CPU 侧暂存网格，真正按 [`RenderOrigin`] 减原点合并与上传
//! 在 `Backend::draw()` 内 `origin.follow(frame.eye)` 之后、`ShadowPass::encode` 之前执行。

use mw_scene::voxel::ChunkMesh;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBuffer, MTLDepthStencilState, MTLDevice, MTLIndexType, MTLPrimitiveType,
    MTLRenderCommandEncoder, MTLRenderPipelineState, MTLResourceOptions, MTLVertexDescriptor,
    MTLVertexFormat, MTLVertexStepFunction,
};

use crate::device::MetalDevice;
use crate::mesh_convert::{convert_scene_vertex, WorldVoxelVertex};
use crate::origin::RenderOrigin;
use crate::scene::build_mrt_pipeline;
use crate::shader::CompiledLibrary;
use crate::shadow::DynamicShadowBatch;
use crate::world_voxel::world_vertex_descriptor;

/// 环形缓冲槽位数，覆盖在途 GPU 帧以避免 CPU/GPU 写入竞争。
pub(crate) const RING_SLOTS: usize = 3;

pub(super) const INIT_VERTEX_CAP: usize = 4096 * std::mem::size_of::<WorldVoxelVertex>();
const INIT_INDEX_CAP: usize = 6144 * std::mem::size_of::<u32>();

/// 计算下一环形缓冲槽位下标（`0..RING_SLOTS` 轮转）。
pub(crate) const fn next_ring_slot(current: usize) -> usize {
    (current + 1) % RING_SLOTS
}

struct GrowBuffer {
    buf: Retained<ProtocolObject<dyn MTLBuffer>>,
    cap: usize,
}

impl GrowBuffer {
    fn new(device: &ProtocolObject<dyn MTLDevice>, min_cap: usize) -> Result<Self, String> {
        let cap = min_cap.max(64);
        let buf = device
            .newBufferWithLength_options(cap, MTLResourceOptions::StorageModeShared)
            .ok_or_else(|| format!("分配动态环形缓冲失败 ({cap} bytes)"))?;
        Ok(Self { buf, cap })
    }

    fn write(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        bytes: &[u8],
    ) -> Result<(), String> {
        if bytes.len() > self.cap {
            let mut next = self.cap.max(64);
            while next < bytes.len() {
                next = next.checked_mul(2).ok_or("动态环形缓冲容量溢出")?;
            }
            self.buf = device
                .newBufferWithLength_options(next, MTLResourceOptions::StorageModeShared)
                .ok_or_else(|| format!("扩容动态环形缓冲失败 ({next} bytes)"))?;
            self.cap = next;
        }
        if !bytes.is_empty() {
            // SAFETY: `StorageModeShared` 可直写且 `bytes.len() <= self.cap`；3 槽错开在途帧。
            unsafe {
                let dst = self.buf.contents().as_ptr().cast::<u8>();
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
            }
        }
        Ok(())
    }
}

struct RingSlot {
    vb: GrowBuffer,
    ib: GrowBuffer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DrawMeta {
    slot: usize,
    origin: RenderOrigin,
    vertex_count: usize,
    index_count: usize,
}

/// 将动态网格的不透明层按当前 [`RenderOrigin`] 减原点合并为单批顶点与重基址索引。
pub(super) fn pack_dynamic_meshes(
    meshes: &[ChunkMesh],
    origin: RenderOrigin,
) -> (Vec<WorldVoxelVertex>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut indices = Vec::new();
    for m in meshes {
        let part = &m.opaque;
        if !part.is_valid() || part.is_empty() {
            continue;
        }
        let Some(off) = origin.chunk_local_offset(m.key) else {
            continue;
        };
        let Ok(base) = u32::try_from(verts.len()) else {
            break;
        };
        if u32::try_from(verts.len().saturating_add(part.vertices.len())).is_err() {
            break;
        }
        verts.reserve(part.vertices.len());
        for cv in &part.vertices {
            let mut v = convert_scene_vertex(cv);
            for (dst, d) in v.position.iter_mut().zip(off) {
                *dst += d;
            }
            verts.push(v);
        }
        indices.reserve(part.indices.len());
        indices.extend(part.indices.iter().map(|i| i + base));
    }
    (verts, indices)
}

/// 持有 3 槽可增长环形合并缓冲及专属管线的动态网格渲染器。
pub(super) struct DynamicRing {
    pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    slots: [RingSlot; RING_SLOTS],
    ring_slot: usize,
    staged: Vec<ChunkMesh>,
    curr: Option<DrawMeta>,
    prev: Option<DrawMeta>,
}

impl DynamicRing {
    /// 创建动态网格 3 槽环形缓冲与绑定 `prev_pos`（`Buffer(3)`）的渲染管线。
    pub(super) fn new(device: &MetalDevice, lib: &CompiledLibrary) -> Result<Self, String> {
        let vd = dynamic_vertex_descriptor();
        let pso = build_mrt_pipeline(device, lib, "vs_dynamic", "fs_attached_opaque", Some(&vd))?;
        let mk = || -> Result<RingSlot, String> {
            Ok(RingSlot {
                vb: GrowBuffer::new(&device.raw, INIT_VERTEX_CAP)?,
                ib: GrowBuffer::new(&device.raw, INIT_INDEX_CAP)?,
            })
        };
        Ok(Self {
            pso,
            slots: [mk()?, mk()?, mk()?],
            ring_slot: 0,
            staged: Vec::new(),
            curr: None,
            prev: None,
        })
    }

    /// 仅在 CPU 侧暂存本帧动态网格，不做原点减法与 GPU 上传。
    pub(super) fn set_staged(&mut self, meshes: &[ChunkMesh]) {
        self.staged.clear();
        let valid = meshes
            .iter()
            .filter(|m| m.opaque.is_valid() && !m.opaque.is_empty());
        self.staged.extend(valid.cloned());
    }
    pub(super) fn staged_count(&self) -> usize {
        self.staged.len()
    }
    pub(super) fn has_draw(&self) -> bool {
        self.curr.is_some_and(|d| d.index_count > 0)
    }
    pub(super) fn clear(&mut self) {
        self.staged.clear();
        self.curr = None;
        self.prev = None;
    }

    /// 按已跟随相机的最新 [`RenderOrigin`] 合并暂存网格并写入下一环形槽位。
    pub(super) fn prepare(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        origin: RenderOrigin,
    ) -> Result<(), String> {
        let prior = self.curr.take();
        if self.staged.is_empty() {
            self.prev = None;
            return Ok(());
        }
        let (verts, indices) = pack_dynamic_meshes(&self.staged, origin);
        if indices.is_empty() {
            self.prev = None;
            return Ok(());
        }
        self.ring_slot = next_ring_slot(self.ring_slot);
        let slot_idx = self.ring_slot;
        let slot = &mut self.slots[slot_idx];
        slot.vb.write(device, bytemuck::cast_slice(&verts))?;
        slot.ib.write(device, bytemuck::cast_slice(&indices))?;
        self.prev = prior;
        self.curr = Some(DrawMeta {
            slot: slot_idx,
            origin,
            vertex_count: verts.len(),
            index_count: indices.len(),
        });
        Ok(())
    }

    /// 返回供 `ShadowPass::encode` 复用的只读缓冲视图。
    pub(super) fn shadow_batch(&self) -> Option<DynamicShadowBatch<'_>> {
        let curr = self.curr.filter(|d| d.index_count > 0)?;
        let slot = &self.slots[curr.slot];
        Some(DynamicShadowBatch {
            vertex_buf: slot.vb.buf.as_ref(),
            index_buf: slot.ib.buf.as_ref(),
            index_count: curr.index_count,
        })
    }

    /// 选择用于 `@location(12) prev_pos`（`Buffer(3)`）的缓冲槽位；
    /// 若顶点数、索引数或 `RenderOrigin` 变化，回退为本帧槽位以输出零物体运动。
    pub(super) fn prev_vb_slot(&self) -> Option<usize> {
        let curr = self.curr?;
        let usable = self.prev.filter(|p| {
            p.slot != curr.slot
                && p.origin == curr.origin
                && p.vertex_count == curr.vertex_count
                && p.index_count == curr.index_count
        });
        Some(usable.map_or(curr.slot, |p| p.slot))
    }

    /// 以单次 `drawIndexedPrimitives` 提交全部合并后的动态网格。
    pub(super) fn encode(
        &self,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        depth_opaque: &ProtocolObject<dyn MTLDepthStencilState>,
    ) {
        let Some(curr) = self.curr.filter(|d| d.index_count > 0) else {
            return;
        };
        let prev_slot = self.prev_vb_slot().unwrap_or(curr.slot);
        let curr_buf = &self.slots[curr.slot];
        let prev_buf = &self.slots[prev_slot];
        encoder.setRenderPipelineState(&self.pso);
        encoder.setDepthStencilState(Some(depth_opaque));
        // SAFETY: 槽 1 绑定本帧顶点缓冲，槽 3 绑定上一帧（或回退本帧）顶点缓冲，避开 `Buffer(4)`。
        unsafe {
            encoder.setVertexBuffer_offset_atIndex(Some(&curr_buf.vb.buf), 0, 1);
            encoder.setVertexBuffer_offset_atIndex(Some(&prev_buf.vb.buf), 0, 3);
            encoder.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(
                MTLPrimitiveType::Triangle,
                curr.index_count,
                MTLIndexType::UInt32,
                &curr_buf.ib.buf,
                0,
            );
        }
    }

    #[cfg(test)]
    pub(super) fn debug_info(
        &self,
    ) -> (Option<usize>, Option<usize>, [(usize, usize); RING_SLOTS]) {
        let info = self
            .slots
            .each_ref()
            .map(|s| (s.vb.cap, s.vb.buf.contents().as_ptr() as usize));
        (self.curr.map(|d| d.slot), self.prev_vb_slot(), info)
    }

    #[cfg(test)]
    pub(super) fn debug_curr_vertices(&self) -> Vec<WorldVoxelVertex> {
        let Some(curr) = self.curr else {
            return Vec::new();
        };
        let ptr = self.slots[curr.slot]
            .vb
            .buf
            .contents()
            .as_ptr()
            .cast::<WorldVoxelVertex>();
        // SAFETY: `curr.vertex_count` 个顶点已写入 `StorageModeShared` 缓冲。
        unsafe { std::slice::from_raw_parts(ptr, curr.vertex_count).to_vec() }
    }
}

fn dynamic_vertex_descriptor() -> Retained<MTLVertexDescriptor> {
    let vd = world_vertex_descriptor();
    // SAFETY: 在共用槽 1（64 字节 `WorldVoxelVertex`）基础上，为槽 3 绑定偏移 0 的 `prev_pos`。
    unsafe {
        let prev_pos = vd.attributes().objectAtIndexedSubscript(12);
        prev_pos.setFormat(MTLVertexFormat::Float3);
        prev_pos.setOffset(0);
        prev_pos.setBufferIndex(3);

        let l3 = vd.layouts().objectAtIndexedSubscript(3);
        l3.setStride(std::mem::size_of::<WorldVoxelVertex>());
        l3.setStepFunction(MTLVertexStepFunction::PerVertex);
    }
    vd
}
