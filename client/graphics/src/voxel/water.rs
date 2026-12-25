//! 最高档的水面通道：画水之前把颜色和深度各复制一份，水读着它们算折射、吸收和倒影，
//! 合成好再写回去，并写下水面自己的深度。着色器在 `shaders/top/water.wgsl`。
//!
//! 冰和玻璃分两次画，水后面的在水之前，水前面的在水之后，见 `clear.rs`。
use super::batch;
use super::clear::Side;
use super::effects::Effects;
use super::sky_probe::SkyProbe;
use super::VoxelRenderer;
use crate::effect::FarSea;
use crate::gpu_timer::GpuTimer;
use crate::view::View;
use glam::Vec3;
use groups::here;
pub(super) use liquids::Liquids;
use mw_scene::voxel::submerged::Submerged;
use pipelines::WaterPipelines;
use planar::Planar;
use rest::Rest;
use waves::Waves;
use wgpu::*;

mod caustics;
mod cells;
mod draw_heavens;
mod far;
mod groups;
#[cfg(test)]
mod hotpath_tests;
mod images;
mod levels;
mod liquids;
mod looking;
pub(super) mod pipelines;
mod planar;
mod rest;
mod seas;
mod shift;
mod starts;
mod sunk;
mod turned;
mod waves;

/// 画水之前的颜色和深度。
pub(super) struct Behind {
    pub color: Texture,
    pub depth: Texture,
}

impl Behind {
    /// `levels` 是颜色那张一共几级，只有第 0 级由 [`Self::copy`] 填。
    pub fn new(device: &Device, color: &Texture, depth: &Texture, levels: u32) -> Self {
        let like = |label, of: &Texture, levels| {
            let largest = of.size().max_mips(TextureDimension::D2);
            device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: of.size(),
                mip_level_count: largest.min(levels),
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: of.format(),
                usage: TextureUsages::TEXTURE_BINDING
                    | TextureUsages::COPY_DST
                    | TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
        };
        Self {
            color: like("behind water", color, levels),
            depth: like("depth behind water", depth, 1),
        }
    }

    pub fn fits(&self, color: &Texture) -> bool {
        self.color.size() == color.size() && self.color.format() == color.format()
    }

    pub fn copy(&self, encoder: &mut CommandEncoder, color: &Texture, depth: &Texture) {
        for (from, to) in [(color, &self.color), (depth, &self.depth)] {
            encoder.copy_texture_to_texture(from.as_image_copy(), to.as_image_copy(), from.size());
        }
    }
}

/// 水面留在渲染器里的状态。
#[derive(Default)]
pub(super) struct Wet {
    /// 视野里有水时才建，换着色器包时放掉。
    pub live: Option<Water>,
    pub failed: bool,
    /// 贴图换尺寸时留下的波形，和尺寸无关，重建水面时接着用。
    waves: Option<Waves>,
    pub liquids: Liquids,
    cells: cells::Cells,
    pub levels: levels::Levels,
    /// 远景通道留给水面来画的海。
    pub far: Option<FarSea>,
    /// 镜头高于远海弃片阈值，远海这一帧可能露出像素。
    pub far_seen: bool,
    /// 调用方说镜头在水里。
    pub over: Option<Submerged>,
    /// 镜头头顶的水，见 `planar::Block::sunk`；不在水里为 `None`。
    pub sunk: Option<[f32; 4]>,
    /// 镜头浸在熔岩里，触发橙红短距雾。
    pub in_lava: bool,
}

impl Wet {
    pub fn drop_waves(&mut self) {
        self.waves = None;
    }
}

/// 水面通道的长期资源。
pub(super) struct Water {
    waves: Waves,
    rest: Rest,
    behind: Behind,
    planar: Planar,
    /// 前几帧水面有没有露出来，一直没有就不画倒影。
    probe: SkyProbe,
    /// 这一帧已确认无可见水面（遮挡探针连续为空、不在水下、无可见远海）。
    idle: bool,
    /// 绑定组依赖的原点缓冲和场景深度，换新时重建。
    origins: Buffer,
    depth: Texture,
    cells: cells::Cells,
    /// 画水时、水下的全屏通道各用一组；画水时不能读正在写的深度。
    groups: [BindGroup; 2],
}

/// 与 `water_far.wgsl` 的弃片阈值一致：`eye.y >= sea.height + 0.05` 时远海才可能可见。
pub(super) fn far_sea_visible(sea: Option<FarSea>, eye_y: f32) -> bool {
    sea.is_some_and(|sea| eye_y >= sea.height + 0.05)
}

impl VoxelRenderer {
    /// 放掉水面按绘制尺寸建的贴图，波形留着。
    pub(super) fn release_water(&mut self) {
        if let Some(water) = self.water.live.take() {
            self.water.waves = Some(water.waves);
        }
        self.spaces.all.values_mut().for_each(|s| s.water = None);
    }

    /// 备好贴图并合成这一帧的波形。`color`、`depth` 是场景的颜色和深度。
    pub(crate) fn prepare_water(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        [color, depth]: [&Texture; 2],
        view: &View,
        eye: Vec3,
    ) {
        self.find_surface(eye);
        self.water.far_seen = far_sea_visible(self.water.far, eye.y);
        if self.water.failed || !self.any_water() {
            if let Some(water) = &mut self.water.live {
                water.rest.leave();
                water.idle = true;
            }
            return;
        }
        let seconds = self.globals_now.eye_time[3];
        let kept = self.water.live.take();
        let mut water = match kept {
            Some(w) if w.fits(self, color, depth) => w,
            old => match self.build_water(device, color, depth, old) {
                Ok(w) => w,
                Err(e) => {
                    eprintln!("水面特效不可用，已跳过：{e}");
                    self.water.failed = true;
                    return;
                }
            },
        };
        let covered = water.probe.begin_frame(device);
        // 探针只看得到区块里的水面，远海（镜头高于海面）和镜头在水里时照常更新。
        let idle = covered && self.water.sunk.is_none() && !self.water.far_seen;
        water.idle = idle;
        water
            .waves
            .aim(&self.queue, self.origin, self.water.liquids.0);
        if water.rest.due(idle) {
            water.waves.update(&self.queue, encoder, seconds);
        }
        // 关掉水面效果或探针连续遮挡（非水下）时跳过平面倒影。
        let hidden = (covered && self.water.sunk.is_none()) || !self.effects.has(Effects::WATER);
        let planar = &mut water.planar;
        if planar.prepare(self, device, color, (view, eye), hidden) {
            let maps = (&water.waves, &water.behind, &water.planar);
            water.groups = self.water_groups(device, maps, depth, here(self));
            self.spaces.all.values_mut().for_each(|s| s.water = None);
        }
        self.fill_space_groups(device, &water, depth);
        self.water.live = Some(water);
    }

    fn draw_surface(&self, pass: &mut RenderPass<'_>, pipeline: &RenderPipeline, water: &Water) {
        self.bind(pass, pipeline);
        pass.set_bind_group(2, &water.groups[0], &[]);
        batch::record_plan(
            pass,
            &self.translucent_arena,
            &self.selection.translucent,
            self.indirect.as_ref().map(|args| args.translucent.buffer()),
        );
        self.record_wet_spaces(pass);
    }

    /// 视野里有没有可能可见的水（被挡住的区块水面仍算，等遮挡探针确认后走 `idle` 跳过复制和倒影）。
    fn any_water(&self) -> bool {
        self.water.sunk.is_some() || self.water.far_seen || self.sheets().wet
    }

    /// 这一帧画水要的东西；视野里没有水时为 `None`。
    fn wet(&self) -> Option<(&Water, &WaterPipelines)> {
        let any = self.any_water();
        let ready = self.water.live.as_ref().zip(self.active().water.as_ref());
        ready.filter(|_| any)
    }

    /// 本帧水面是否已由遮挡探针确认不可见（用于测试和诊断）。
    #[cfg(test)]
    pub(super) fn water_is_idle(&self) -> bool {
        self.wet().is_none_or(|(water, _)| water.idle)
    }
}
