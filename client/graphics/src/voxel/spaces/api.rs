//! 渲染器上管理会动格子的接口，以及各通道画它们的步骤。
use super::Space;
use crate::voxel::arena::Arena;
use crate::voxel::batch::{self, BatchPlan};
use crate::voxel::chunk_store::release;
use crate::voxel::upload_trace::UploadTrace;
use crate::voxel::VoxelRenderer;
use glam::{Mat4, Vec3};
use mw_scene::voxel::{ChunkMesh, Placement, RingBend, SpaceId};
use wgpu::*;

impl Space {
    pub(super) fn is_visible(&self) -> bool {
        if self.batch.is_active() {
            self.batch.is_visible() || (self.translucent_chunks > 0 && self.selection.len() > 0)
        } else {
            self.selection.len() > 0
        }
    }

    fn record(&self, pass: &mut RenderPass<'_>, arena: &Arena, which: usize) {
        let plan: &BatchPlan = [&self.selection.opaque, &self.selection.translucent][which];
        let args = self.indirect.as_ref().map(|a| a[which].buffer());
        batch::record_plan(pass, arena, plan, args);
    }

    fn record_opaque(&self, pass: &mut RenderPass<'_>, arena: &Arena, group: u32) {
        if self.batch.is_active() {
            if self.batch.is_visible() && !self.batch.plan.runs.is_empty() {
                pass.set_bind_group(group, &self.batch.group, &[]);
                self.batch.record(pass, arena);
            }
            return;
        }
        if !self.selection.opaque.runs.is_empty() {
            pass.set_bind_group(group, &self.group, &[]);
            self.record(pass, arena, 0);
        }
    }

    fn record_translucent(&self, pass: &mut RenderPass<'_>, arena: &Arena, group: u32) {
        if self.translucent_chunks > 0 && !self.selection.translucent.runs.is_empty() {
            pass.set_bind_group(group, &self.group, &[]);
            self.record(pass, arena, 1);
        }
    }
}

impl VoxelRenderer {
    /// 准备本帧所有会动格子的摆放、合批与可见性。
    pub(in crate::voxel) fn prepare_spaces(
        &mut self,
        device: &Device,
        queue: &Queue,
        view_proj: Mat4,
        eye: Vec3,
    ) {
        self.spaces.prepare(
            device,
            queue,
            &mut self.arena,
            &self.origin_layout,
            view_proj,
            eye,
        );
    }
    /// 摆放一个会动的格子，每帧给一次；编号没见过就新建。
    /// `cut` 表示这次和上一帧接不上（传送、重新载入），这一帧不算运动。
    pub fn place_space(&mut self, device: &Device, id: SpaceId, place: Placement, cut: bool) {
        let mut place = place;
        let [x, z] = self.origin.blocks();
        place.at.x -= x as f64;
        place.at.z -= z as f64;
        let space = self.space(device, id);
        space.place = Some(place);
        if cut {
            space.was = None;
        }
    }

    /// 这一帧起不画这个格子，也不投影子，网格留着；再 [`Self::place_space`] 就回来，算作断开。
    pub fn hide_space(&mut self, id: SpaceId) {
        if let Some(space) = self.spaces.all.get_mut(&id) {
            (space.place, space.was) = (None, None);
        }
    }

    /// 说明这个格子的网格弯成了大环，给一次就够。没说明时，环面编号的法线没有意义。
    pub fn bend_space(&mut self, device: &Device, id: SpaceId, ring: RingBend) {
        let space = self.space(device, id);
        space.ring = Some(ring);
        space.written = None;
    }

    /// 增加或替换格子里的区块，坐标是格子自己的。摆放过才会画出来。
    pub fn upload_space(&mut self, device: &Device, id: SpaceId, meshes: &[ChunkMesh]) {
        self.space(device, id);
        for m in meshes {
            let key = [
                i32::try_from(m.key[0]).expect("space chunk x out of i32 range"),
                i32::try_from(m.key[1]).expect("space chunk y out of i32 range"),
                i32::try_from(m.key[2]).expect("space chunk z out of i32 range"),
            ];
            let mut old_clear = 0usize;
            if let Some(old) = self.spaces.all.get(&id).and_then(|s| s.table.get(&key)) {
                if old.revision == m.revision {
                    continue;
                }
                old_clear = usize::from(old.translucent.is_some());
                release([&mut self.arena, &mut self.translucent_arena], old);
            }
            let chunk = self.store(device, m, &mut UploadTrace::default());
            let new_clear = usize::from(chunk.translucent.is_some());
            if let Some(space) = self.spaces.all.get_mut(&id) {
                space.translucent_chunks = space.translucent_chunks - old_clear + new_clear;
                space.table.insert(key, chunk);
                space.faces.set(key, m, &self.layers);
                space.batch.insert(key, &m.opaque, &self.layers);
            }
        }
    }

    /// 去掉格子里的一个区块。
    pub fn remove_space_chunk(&mut self, id: SpaceId, key: [i32; 3]) {
        let space = self.spaces.all.get_mut(&id);
        let taken = space.and_then(|s| {
            s.faces.remove(&key);
            let old = s.table.remove(&key)?;
            s.translucent_chunks = s
                .translucent_chunks
                .saturating_sub(usize::from(old.translucent.is_some()));
            s.batch.remove(key, &mut self.arena, s.table.is_empty());
            Some(old)
        });
        if let Some(chunk) = taken {
            release([&mut self.arena, &mut self.translucent_arena], &chunk);
        }
    }

    /// 去掉整个格子。
    pub fn remove_space(&mut self, id: SpaceId) {
        if let Some(mut space) = self.spaces.all.remove(&id) {
            self.spaces.shadows.forget();
            space.batch.release_slice(&mut self.arena);
            for slot in 0..space.table.len() as u32 {
                let chunk = space.table.chunk(slot);
                release([&mut self.arena, &mut self.translucent_arena], chunk);
            }
        }
    }

    pub(in crate::voxel) fn clear_spaces(&mut self) {
        for id in self.spaces.all.keys().copied().collect::<Vec<_>>() {
            self.remove_space(id);
        }
    }

    fn space(&mut self, device: &Device, id: SpaceId) -> &mut Space {
        let (queue, layout, zero, mdi) = (
            &self.queue,
            &self.origin_layout,
            &self.spaces.zero_origins,
            self.indirect.is_some(),
        );
        let made = || Space::new(device, queue, layout, zero, mdi);
        self.spaces.all.entry(id).or_insert_with(made)
    }

    /// 会动的格子里的不透明方块，由近到远。管线已经设好。
    pub(in crate::voxel) fn record_spaces(&self, pass: &mut RenderPass<'_>) {
        for space in self.spaces.visible().rev() {
            space.record_opaque(pass, &self.arena, 2);
        }
    }

    /// 会动的格子里的半透明方块，由远到近。`group` 是原点缓冲绑在第几组。
    pub(in crate::voxel) fn record_clear_spaces(&self, pass: &mut RenderPass<'_>, group: u32) {
        for space in self.spaces.visible() {
            space.record_translucent(pass, &self.translucent_arena, group);
        }
    }

    /// 最高档的水面，由远到近。
    pub(in crate::voxel) fn record_wet_spaces(&self, pass: &mut RenderPass<'_>) {
        for space in self.spaces.visible() {
            if space.translucent_chunks == 0 || space.selection.translucent.runs.is_empty() {
                continue;
            }
            if let Some(groups) = &space.water {
                pass.set_bind_group(2, &groups[0], &[]);
                space.record(pass, &self.translucent_arena, 1);
            }
        }
    }

    /// 最高档的冰和玻璃，由远到近。`which` 选记距离还是上色的那组绑定。
    pub(in crate::voxel) fn record_thick_spaces(&self, pass: &mut RenderPass<'_>, which: usize) {
        for space in self.spaces.visible() {
            if space.translucent_chunks == 0 || space.selection.translucent.runs.is_empty() {
                continue;
            }
            if let Some(groups) = &space.clear {
                pass.set_bind_group(2, &groups[which], &[]);
                space.record(pass, &self.translucent_arena, 1);
            }
        }
    }

    /// 运动通道：只补画这一帧真的动了的格子，原点缓冲绑在第 1 组。
    pub(crate) fn draw_moved_spaces(&self, pass: &mut RenderPass<'_>) {
        for space in self.spaces.visible().rev() {
            if space.was.is_some() && space.was != space.place {
                space.record_opaque(pass, &self.arena, 1);
                // 玻璃的边框也写了深度；透亮处深度对不上，着色器会跳过。
                space.record_translucent(pass, &self.translucent_arena, 1);
            }
        }
    }
}
