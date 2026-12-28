//! 从 `frame` 拆出：`draw_opaque`、`draw_models`、`record_frames` 等。

use super::*;

impl VoxelRenderer {
    /// 不透明区块。`indirect` 是间接参数，排布须与本帧的批计划一致。
    pub(crate) fn draw_opaque(&self, pass: &mut RenderPass<'_>, indirect: Option<&Buffer>) {
        self.bind_solid(pass, &self.active().opaque);
        batch::record_plan(pass, &self.arena, &self.selection.opaque, indirect);
    }

    /// 会动的格子，掉落物、生物等动态模型，成批的机器部件和生物，以及玻璃的边框。
    /// 紧接同一通道的 draw_opaque。运动空间和动态模型仅替换第 2 组原点。
    pub(in super::super) fn draw_models(&self, pass: &mut RenderPass<'_>) {
        if !self.spaces.all.is_empty() {
            self.record_spaces(pass);
        }
        if self.dynamic.has_draw() {
            pass.set_bind_group(2, &self.dynamic_origin_group, &[]);
            self.dynamic.draw(pass);
        }
        self.draw_parts(pass);
        self.draw_creatures(pass);
        if let Some(frames) = self
            .active()
            .frames
            .as_ref()
            // 静止世界的边框计划已按 clear 筛过，运动空间单独判断。
            .filter(|_| !self.selection.frames.cmds.is_empty() || self.spaces.sheets().clear)
        {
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
        batch::record_plan(pass, &self.translucent_arena, plan, None);
        self.record_clear_spaces(pass, 2);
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

    /// 天空、半透明区块和半透明特效。
    pub(crate) fn draw_air(&self, pass: &mut RenderPass<'_>, timer: Option<&GpuTimer>) {
        if let Some(t) = timer {
            t.open(pass);
        }
        self.draw_sky(pass);
        if let Some(t) = timer {
            t.mark_pass(pass, "sky");
            t.open(pass);
        }
        self.draw_surface_overlays(pass);
        self.bind(pass, &self.active().translucent);
        batch::record_plan(
            pass,
            &self.translucent_arena,
            &self.selection.translucent,
            self.indirect.as_ref().map(|args| args.translucent.buffer()),
        );
        self.record_clear_spaces(pass, 2);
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
