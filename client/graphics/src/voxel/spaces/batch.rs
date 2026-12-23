//! 远处或多区块附着空间的不透明网格合批 GPU 状态：
//! 共享全零原点缓冲与空间摆放缓冲，按需懒重建单个合并切片并录制绘制命令。
use super::batch_plan::{merge_plan, should_batch, BatchSources};
use super::{Place, Space, Spaces};
use crate::voxel::arena::{Arena, Slice};
use crate::voxel::batch::{self, BatchPlan};
use crate::voxel::gpu_buf::{self, GrowBuffer};
use crate::voxel::indirect_buffer;
use crate::voxel::layers::LayerTable;
use crate::voxel::select::{Change, OVERHANG};
use crate::voxel::ORIGIN_BYTES;
use glam::{Mat4, Vec3};
use mw_scene::voxel::{Bounds, Frustum, MeshPart};
use wgpu::*;

/// 单个附着空间的合批渲染状态（共享全零原点缓冲与空间自身摆放缓冲）。
pub(super) struct SpaceBatch {
    sources: BatchSources,
    active: bool,
    visible: bool,
    slice: Option<Slice>,
    pub plan: BatchPlan,
    indirect: Option<GrowBuffer>,
    pub group: BindGroup,
}

impl SpaceBatch {
    pub fn new(
        device: &Device,
        layout: &BindGroupLayout,
        zero_origins: &Buffer,
        place_buffer: &Buffer,
        mdi: bool,
    ) -> Self {
        Self {
            sources: BatchSources::default(),
            active: false,
            visible: false,
            slice: None,
            plan: BatchPlan::default(),
            indirect: mdi.then(|| indirect_buffer(device, "space batch indirect", 4)),
            group: gpu_buf::origin_bind_group(device, layout, zero_origins, place_buffer),
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn is_visible(&self) -> bool {
        self.active && self.visible
    }

    pub fn insert(&mut self, key: [i32; 3], part: &MeshPart, layers: &LayerTable) {
        self.sources.insert(key, part, layers);
    }

    pub fn remove(&mut self, key: [i32; 3], arena: &mut Arena, table_empty: bool) {
        self.sources.remove(key, table_empty);
        if table_empty {
            self.release_slice(arena);
        }
    }

    pub fn release_slice(&mut self, arena: &mut Arena) {
        if let Some(old) = self.slice.take() {
            arena.free(&old);
        }
        self.plan.clear();
        self.visible = false;
    }

    /// 决定本帧是否走合批路径，并在需要时执行整空间视锥剔除与懒重建。返回是否启用了合批。
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        device: &Device,
        queue: &Queue,
        arena: &mut Arena,
        local_vp: Mat4,
        bounds: Option<Bounds>,
        distance: Option<f32>,
        chunk_count: usize,
    ) -> bool {
        let Some(distance) = distance else {
            self.active = false;
            self.visible = false;
            return false;
        };
        let eligible = self.sources.is_eligible();
        if !eligible {
            self.release_slice(arena);
        }
        let active = should_batch(distance, chunk_count, self.active, eligible);
        self.active = active;
        if !active {
            self.visible = false;
            return false;
        }
        let Some(bounds) = bounds else {
            self.visible = false;
            return true;
        };
        let frustum = Frustum::from_view_proj(local_vp);
        let pad = Vec3::splat(OVERHANG);
        self.visible =
            frustum.intersects_aabb((bounds.min - pad).to_array(), (bounds.max + pad).to_array());
        if !self.visible {
            return true;
        }
        if self.sources.is_dirty() || self.slice.is_none() {
            if let Some(old) = self.slice.take() {
                arena.free(&old);
            }
            let (bytes, front_quads, both_quads) = self.sources.build_merged();
            if bytes.is_empty() {
                self.plan.clear();
                self.visible = false;
                return true;
            }
            let slice = arena.alloc(device, queue, &bytes);
            self.plan = merge_plan(slice.page, slice.base_vertex, front_quads, both_quads);
            if let Some(args) = &mut self.indirect {
                args.write_bytes(device, queue, bytemuck::cast_slice(&self.plan.cmds));
            }
            self.slice = Some(slice);
        }
        true
    }

    pub fn draw_calls(&self, mdi: bool) -> usize {
        if self.visible {
            self.plan.draw_calls(mdi)
        } else {
            0
        }
    }

    pub fn record(&self, pass: &mut RenderPass<'_>, arena: &Arena) {
        let args = self.indirect.as_ref().map(|a| a.buffer());
        batch::record_plan(pass, arena, &self.plan, args);
    }
}

impl Space {
    /// 写好这一帧的摆放，按距离选择合批或逐区块路径。
    fn prepare(
        &mut self,
        device: &Device,
        queue: &Queue,
        arena: &mut Arena,
        layout: &BindGroupLayout,
        view_proj: Mat4,
        eye: Vec3,
    ) {
        let Some(place) = self.place else { return };
        let was = self.was.unwrap_or(place);
        if self.written != Some([place, was]) {
            let bytes = Place::new(&place, &was, self.ring);
            queue.write_buffer(&self.place_buffer, 0, bytemuck::bytes_of(&bytes));
            self.written = Some([place, was]);
        }
        if self.bounds.0 != self.table.layout() {
            self.bounds = (self.table.layout(), Bounds::of_chunks(self.table.keys()));
        }
        let mut grown = false;
        for slots in self.table.take_dirty() {
            let all = bytemuck::cast_slice(self.table.origins());
            let bytes = ORIGIN_BYTES as usize;
            let range = slots.start * bytes..slots.end * bytes;
            grown |= self.origins.write_range(device, queue, all, range);
        }
        if grown {
            let origins = self.origins.buffer();
            self.group = gpu_buf::origin_bind_group(device, layout, origins, &self.place_buffer);
            self.water = None;
            self.clear = None;
        }
        let local = view_proj * place.matrix();
        let eye_in = place.point_in(eye);
        let distance = self.bounds.1.map(|b| b.distance(eye_in));
        let batched = self.batch.prepare(
            device,
            queue,
            arena,
            local,
            self.bounds.1,
            distance,
            self.table.len(),
        );
        if batched && self.translucent_chunks == 0 {
            return;
        }
        let change = self.selection.update(&self.table, local, eye_in, |_| {});
        if let Some(args) = self.indirect.as_mut().filter(|_| change == Change::Rebuilt) {
            for (args, plan) in args
                .iter_mut()
                .zip([&self.selection.opaque, &self.selection.translucent])
            {
                args.write_bytes(device, queue, bytemuck::cast_slice(&plan.cmds));
            }
        }
    }
}

impl Spaces {
    pub fn prepare(
        &mut self,
        device: &Device,
        queue: &Queue,
        arena: &mut Arena,
        layout: &BindGroupLayout,
        view_proj: Mat4,
        eye: Vec3,
    ) {
        if self.all.is_empty() {
            self.order.clear();
            return;
        }
        let mut order = Vec::with_capacity(self.all.len());
        for (id, space) in &mut self.all {
            space.prepare(device, queue, arena, layout, view_proj, eye);
            order.extend(space.distance(eye).map(|d| (d, *id)));
        }
        order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        self.order.clear();
        self.order.extend(order.into_iter().map(|(_, id)| id));
    }
}
