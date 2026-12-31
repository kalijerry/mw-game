//! 从 `frame` 拆出：`draw_opaque`、`draw_models`、`record_frames` 等。

use super::*;

#[cfg(test)]
mod tests;

fn needs_opaque_bind(opaque_runs: usize, has_spaces: bool, has_dynamic: bool) -> bool {
    opaque_runs > 0 || has_spaces || has_dynamic
}

fn needs_frames_pass(
    frame_runs: usize,
    has_spaces: bool,
    spaces_have_clear: impl FnOnce() -> bool,
) -> bool {
    frame_runs > 0 || (has_spaces && spaces_have_clear())
}

fn needs_translucent_bind(translucent_runs: usize, has_spaces: bool) -> bool {
    translucent_runs > 0 || has_spaces
}

impl VoxelRenderer {
    /// 不透明区块。`indirect` 是间接参数，排布须与本帧的批计划一致。
    pub(crate) fn draw_opaque(&self, pass: &mut RenderPass<'_>, indirect: Option<&Buffer>) {
        let opaque = &self.selection.opaque;
        if !needs_opaque_bind(
            opaque.runs.len(),
            !self.spaces.all.is_empty(),
            self.dynamic.has_draw(),
        ) {
            return;
        }
        self.bind_solid(pass, &self.active().opaque);
        if !opaque.runs.is_empty() {
            batch::record_plan(pass, &self.arena, opaque, indirect);
        }
    }

    /// 会动的格子，掉落物、生物等动态模型，成批的机器部件和生物，以及玻璃的边框。
    /// 紧接同一通道的 draw_opaque。运动空间和动态模型仅替换第 2 组原点。
    pub(in super::super) fn draw_models(&self, pass: &mut RenderPass<'_>) {
        let has_spaces = !self.spaces.all.is_empty();
        if has_spaces {
            self.record_spaces(pass);
        }
        if self.dynamic.has_draw() {
            pass.set_bind_group(2, &self.dynamic_origin_group, &[]);
            self.dynamic.draw(pass);
        }
        self.draw_parts(pass);
        self.draw_creatures(pass);
        if let Some(frames) = self.active().frames.as_ref().filter(|_| {
            // 静止世界的边框计划已按 clear 筛过，运动空间单独判断。
            needs_frames_pass(self.selection.frames.runs.len(), has_spaces, || {
                self.spaces.sheets().clear
            })
        }) {
            self.bind_solid(pass, frames);
            self.record_frames(pass, &self.selection.frames);
        }
    }

    /// 半透明方块里实心的部分：玻璃的边框。管线和绑定组已经设好。
    pub(in super::super) fn record_frames(
        &self,
        pass: &mut RenderPass<'_>,
        plan: &batch::BatchPlan,
    ) {
        if !plan.runs.is_empty() {
            batch::record_plan(pass, &self.translucent_arena, plan, None);
        }
        if !self.spaces.all.is_empty() {
            self.record_clear_spaces(pass, 2);
        }
    }

    /// 紧接同一通道的 draw_opaque，接着画动态网格、`far` 画的远处景物、天空、半透明区块。
    pub(crate) fn draw_rest(
        &self,
        pass: &mut RenderPass<'_>,
        timer: Option<&GpuTimer>,
        far: impl FnOnce(&mut RenderPass<'_>),
    ) {
        self.draw_models(pass);
        if let Some(t) = timer {
            t.mark_pass(pass, "opaque");
        }
        far(pass);
        self.draw_air(pass, timer);
    }

    /// 天空、半透明区块和半透明特效。轻量画法的水面要读水下的画面时只画到叠加层为止，
    /// 其余由 [`Self::draw_lite_water`] 另开通道画。
    pub(crate) fn draw_air(&self, pass: &mut RenderPass<'_>, timer: Option<&GpuTimer>) {
        if let Some(t) = timer {
            t.open(pass);
        }
        self.draw_sky(pass);
        if let Some(t) = timer {
            t.mark_pass(pass, "sky");
        }
        if self.wading() {
            self.draw_surface_overlays(pass);
            return;
        }
        if let Some(t) = timer {
            t.open(pass);
        }
        self.draw_surface_overlays(pass);
        self.draw_clear_and_effects(pass, timer);
    }

    /// 半透明区块和半透明特效。
    pub(in super::super) fn draw_clear_and_effects(
        &self,
        pass: &mut RenderPass<'_>,
        timer: Option<&GpuTimer>,
    ) {
        let translucent = &self.selection.translucent;
        let has_spaces = !self.spaces.all.is_empty();
        if needs_translucent_bind(translucent.runs.len(), has_spaces) {
            self.bind(pass, &self.active().translucent);
            self.bind_lite_water(pass);
            if !translucent.runs.is_empty() {
                batch::record_plan(
                    pass,
                    &self.translucent_arena,
                    translucent,
                    self.indirect.as_ref().map(|args| args.translucent.buffer()),
                );
            }
            if has_spaces {
                self.record_clear_spaces(pass, 2);
            }
        }
        self.draw_translucent_effects(pass);
        if let Some(t) = timer {
            t.mark_pass(pass, "translucent");
        }
    }

    /// 普通和分层光影共用同一绘制顺序，粒子在光束之后、雨丝之前。
    pub(in super::super) fn draw_translucent_effects(&self, pass: &mut RenderPass<'_>) {
        self.draw_plumes(pass);
        self.draw_energy(pass);
        self.draw_particles(pass);
        self.draw_rain(pass);
    }

    /// 本帧的剔除输入；没有间接多绘或没有不透明区块时为 `None`。
    pub(crate) fn cull_frame(&self, eye_proj: Mat4, eye: Vec3) -> Option<CullFrame<'_>> {
        let commands = &self.selection.opaque.cmds;
        (self.indirect.is_some() && !commands.is_empty()).then(|| CullFrame {
            commands,
            revision: self.selection.revision(),
            origins: self.origins.buffer(),
            eye_proj,
            eye,
        })
    }
}
