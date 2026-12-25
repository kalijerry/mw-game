//! 一张阴影图的投射体：什么时候重画、画哪些区块。近处和远处各一份，互不影响。
use super::batch::BatchPlan;
use super::chunk_table::ChunkTable;
use super::facing::Facing;
use super::gpu_buf::GrowBuffer;
use super::select::{self, NearFar};
use super::shadow_cache::ShadowCache;
use super::{shadow, VoxelRenderer};
use crate::gpu_timer::GpuTimer;
use glam::Vec3;
use wgpu::*;
mod select_shadow_casters;

/// 近处阴影图最多画多少个区块，超出时留最近的。
const MAX_NEAR: usize = 1024;
/// 远处覆盖的面积大得多。
const MAX_FAR: usize = 6144;
/// 区块中心在覆盖半径外多远以内也算进来：区块对角线的一半。
pub(super) const REACH: f32 = 14.;

/// 投射阴影的区块由近到远，与它们的批计划；和主画面共用原点缓冲。
pub(super) struct Casters {
    order: NearFar,
    plan: BatchPlan,
    /// 上一次写入间接缓冲的命令，未变时跳过上传。
    prev_cmds: Vec<super::batch::DrawIndexedIndirectArgs>,
    /// 有玻璃的区块，只画边框的影子。
    frames: BatchPlan,
    scratch: select::Scratch,
    args: Option<GrowBuffer>,
}

impl Casters {
    /// `args`：设备支持间接绘制时的参数缓冲。
    pub fn new(args: Option<GrowBuffer>) -> Self {
        Self {
            order: NearFar::default(),
            plan: BatchPlan::default(),
            prev_cmds: Vec::new(),
            frames: BatchPlan::default(),
            scratch: select::Scratch::default(),
            args,
        }
    }

    /// 选出 `eye` 周围 `radius` 内可能投下影子的区块，最多 `limit` 个，按网格页合批，
    /// 写好间接参数。位置和太阳方向都用区块表自己的坐标。
    pub fn select(
        &mut self,
        table: &ChunkTable,
        gpu: (&Device, &Queue),
        area: (Vec3, f32),
        sun: Vec3,
        limit: usize,
    ) {
        self.select_with_frames(table, gpu, area, sun, limit, true);
    }

    /// 同 [`Self::select`]，但仅在 `want_frames` 为真时构建玻璃边框阴影计划。
    pub fn select_with_frames(
        &mut self,
        table: &ChunkTable,
        (device, queue): (&Device, &Queue),
        (eye, radius): (Vec3, f32),
        sun: Vec3,
        limit: usize,
        want_frames: bool,
    ) {
        let reach = (radius + REACH) * (radius + REACH);
        let near = (0..table.len() as u32).filter(|&slot| {
            select::distance_sq(table, slot, eye) <= reach && table.chunk(slot).sun_caster()
        });
        self.order.sort(table, eye, near);
        self.order.truncate(limit);
        select::plan_opaque(
            table,
            &self.order,
            Facing::Light(sun),
            &mut self.scratch,
            &mut self.plan,
        );
        if want_frames {
            select::plan_translucent(table, &self.order, &mut self.frames, |s| s.clear);
        } else {
            self.frames.clear();
        }
        if let Some(args) = &mut self.args {
            if !self.plan.cmds.is_empty() && self.plan.cmds != self.prev_cmds {
                args.write_bytes(device, queue, bytemuck::cast_slice(&self.plan.cmds));
                self.prev_cmds.clear();
                self.prev_cmds.extend_from_slice(&self.plan.cmds);
            }
        }
    }

    /// 管线和绑定组已经设好。
    pub fn record(&self, pass: &mut RenderPass<'_>, arena: &super::Arena) {
        let args = self.args.as_ref().map(|args| args.buffer());
        super::batch::record_plan(pass, arena, &self.plan, args);
    }

    /// 范围里有没有玻璃或冰。
    pub fn has_frames(&self) -> bool {
        !self.frames.cmds.is_empty()
    }

    /// 同上，画半透明方块里实心的部分。
    pub fn record_frames(&self, pass: &mut RenderPass<'_>, arena: &super::Arena) {
        super::batch::record_plan(pass, arena, &self.frames, None);
    }
}

pub(super) struct ShadowLayer {
    pub cache: ShadowCache,
    /// 这一帧要不要重画。
    pub dirty: bool,
    pub casters: Casters,
    limit: usize,
}

impl ShadowLayer {
    /// 近处、远处两层。`mdi`：设备支持间接绘制。
    pub fn pair(device: &Device, mdi: bool) -> [Self; 2] {
        let layer = |label, limit: usize, cache| Self {
            cache,
            dirty: false,
            casters: Casters::new(mdi.then(|| super::indirect_buffer(device, label, 1024))),
            limit,
        };
        [
            layer("shadow indirect", MAX_NEAR, ShadowCache::near()),
            layer("far shadow indirect", MAX_FAR, ShadowCache::far()),
        ]
    }
}

impl VoxelRenderer {
    fn casting_parts(&self) -> bool {
        self.pipelines.part_shadow.is_some() && self.parts.casts()
    }

    fn casting_models(&self) -> bool {
        self.pipelines.shadow.is_some() && (self.dynamic.has_draw() || self.unseen.has_draw())
    }

    fn casting_creatures(&self) -> bool {
        self.pipelines.creature_shadow.is_some() && self.creatures.has_draw()
    }

    /// 这一帧有没有会动的东西要投影子：机器部件、生物、掉落物和玩家。
    pub(super) fn casting_movers(&self) -> bool {
        self.shadow_on
            && (self.casting_parts() || self.casting_models() || self.casting_creatures())
    }

    /// 第一次有东西要投会动的影子时，把静止的影子分到单独一张图里，并让它重画。
    pub(super) fn ready_overlay(&mut self, device: &Device) {
        let wanted = self.casting_movers();
        let shadow = self.shadow.as_mut().filter(|_| wanted);
        if shadow.is_some_and(|s| s.split(device)) {
            self.casters[0].cache.reset();
        }
    }

    /// 近处阴影图 = 静止的影子 + 会动的部件和模型的影子。都没变时沿用上一帧的。
    fn overlay_parts(&self, encoder: &mut CommandEncoder, timer: Option<&GpuTimer>) {
        let Some((shadow, still)) = self
            .shadow
            .as_ref()
            .and_then(|s| Some((s, s.still.as_ref()?)))
        else {
            return;
        };
        let casting = self.casting_movers();
        if !(casting || self.parts.cast_before || self.casters[0].dirty) {
            return;
        }
        let (from, to) = (still.texture(), shadow.view.texture());
        encoder.copy_texture_to_texture(from.as_image_copy(), to.as_image_copy(), to.size());
        if casting {
            let mut pass = self.shadow_pass(encoder, &shadow.view, LoadOp::Load, timer);
            if let Some(pipeline) = self.pipelines.part_shadow.as_ref() {
                pass.set_pipeline(pipeline);
                self.draw_part_shadows(&mut pass);
            }
            if let Some(pipeline) = self
                .pipelines
                .model_shadow
                .as_ref()
                .or(self.pipelines.shadow.as_ref())
            {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(2, &self.dynamic_origin_group, &[]);
                self.dynamic.draw(&mut pass);
                self.unseen.draw(&mut pass);
            }
            if let Some(pipeline) = self.pipelines.creature_shadow.as_ref() {
                pass.set_pipeline(pipeline);
                self.creatures.draw(&mut pass);
            }
            if let Some(t) = timer {
                t.close(&mut pass);
            }
        }
    }

    /// 只写深度的通道，绑好各组。
    fn shadow_pass<'e>(
        &self,
        encoder: &'e mut CommandEncoder,
        view: &TextureView,
        load: LoadOp<f32>,
        timer: Option<&GpuTimer>,
    ) -> RenderPass<'e> {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("voxel shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(Operations {
                    load,
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        for (i, group) in self.groups.iter().enumerate() {
            pass.set_bind_group(i as u32, group, &[]);
        }
        if let Some(group) = self.surfaces.group().filter(|_| self.caps().deferred) {
            pass.set_bind_group(1, group, &[]);
        }
        if let Some(t) = timer {
            t.open(&mut pass);
        }
        pass
    }
}
