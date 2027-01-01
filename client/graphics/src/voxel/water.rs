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

mod biomes;
mod caustics;
mod cells;
mod draw_heavens;
mod far;
mod groups;
mod images;
mod levels;
mod liquids;
mod looking;
mod optics;
pub use optics::WaterOptics;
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
    /// 同一设备共用的波谱、计算管线和光斑图，和画面尺寸、世界无关。
    waves: Option<Waves>,
    profiles: biomes::Profiles,
    optics: WaterOptics,
    pub liquids: Liquids,
    cells: cells::Cells,
    pub levels: levels::Levels,
    /// 远景通道留给水面来画的海。
    pub far: Option<FarSea>,
    /// 调用方说镜头在水里。
    pub over: Option<Submerged>,
    /// 镜头头顶的水，见 `planar::Block::sunk`；不在水里为 `None`。
    pub sunk: Option<[f32; 4]>,
    /// 镜头浸在熔岩里，触发橙红短距雾。
    pub in_lava: bool,
}

impl Wet {
    pub fn warm(&mut self, device: &Device, queue: &Queue) {
        if self.waves.is_some() {
            return;
        }
        mw_trace::zone!("load.waves");
        match crate::guarded(device, || Waves::new(device, queue)) {
            Ok(waves) => self.waves = Some(waves),
            Err(e) => eprintln!("水面特效不可用，已跳过：{e}"),
        }
    }

    /// 保留波形资源。首帧的 aim 和 update 会覆盖原点、液体层、相位和所有坡度图。
    pub fn forget_world(&mut self) {
        *self = Self {
            profiles: self.profiles,
            optics: self.optics,
            waves: self.waves.take(),
            ..Self::default()
        };
    }

    pub fn drop_waves(&mut self) {
        self.waves = None;
    }
}

/// 水面通道的长期资源。
pub(super) struct Water {
    rest: Rest,
    behind: Behind,
    planar: Planar,
    /// 前几帧水面有没有露出来，一直没有就不画倒影。
    probe: SkyProbe,
    /// 绑定组依赖的原点缓冲和场景深度，换新时重建。
    origins: Buffer,
    depth: Texture,
    cells: cells::Cells,
    /// 画水时、水下的全屏通道各用一组；画水时不能读正在写的深度。
    groups: [BindGroup; 2],
    /// 连续多少帧视野里有水；离开视野后清零，避免旧的遮挡结果误跳过刚进视野的水。
    seen_frames: u32,
    /// 本帧水面是否已被遮挡查询证实完全不可见（无远海、不在水里）。
    occluded: bool,
}

/// 连续看到水达到这么多帧后，才允许沿用 `SkyProbe` 的遮挡判定跳过背景复制与片元着色。
const OCCLUDE_WARMUP: u32 = 4;

/// 这一帧能否跳过背景颜色/深度复制、平面倒影与水面片元着色（仅保留深度遮挡探针）。
pub(super) fn is_water_occluded(covered: bool, seen_frames: u32, sunk: bool, far: bool) -> bool {
    covered && seen_frames >= OCCLUDE_WARMUP && !sunk && !far
}

impl VoxelRenderer {
    /// 放掉水面按绘制尺寸建的贴图，波形留着。
    pub(super) fn release_water(&mut self) {
        self.water.live = None;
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
        mw_trace::zone!("draw.scene.water");
        self.find_surface(eye);
        if self.water.failed || !self.any_water() {
            if let Some(water) = &mut self.water.live {
                water.rest.leave();
                water.seen_frames = 0;
                water.occluded = false;
            }
            return;
        }
        let Some(waves) = &self.water.waves else {
            return;
        };
        let seconds = self.globals_now.eye_time[3];
        let kept = self.water.live.take();
        let mut water = match kept {
            Some(w) if w.fits(self, color, depth) => w,
            old => match self.build_water(device, color, depth, old, waves) {
                Ok(w) => {
                    self.spaces.all.values_mut().for_each(|s| s.water = None);
                    w
                }
                Err(e) => {
                    eprintln!("水面特效不可用，已跳过：{e}");
                    self.water.failed = true;
                    return;
                }
            },
        };
        let covered = water.probe.begin_frame(device);
        let sunk = self.water.sunk.is_some();
        let far = self.water.far.is_some();
        // 探针只看得到区块里的水面，远海和镜头在水里时照常更新；刚进视野的前几帧先正常画。
        let idle = is_water_occluded(covered, water.seen_frames, sunk, far);
        water.seen_frames = water.seen_frames.saturating_add(1);
        water.occluded = idle;
        let sheets = self.sheets();
        let iced = sheets.ice && !sheets.glass;
        waves.aim(self, iced);
        if water.rest.due(idle) {
            mw_trace::zone!("draw.scene.waves");
            waves.update(&self.queue, encoder, seconds);
        }
        // 关掉水面效果时着色器不用倒影，也就不画。
        let hidden = idle || !self.shown().has(Effects::WATER);
        let planar = &mut water.planar;
        if planar.prepare(self, device, color, (view, eye), hidden) {
            let maps = (waves, &water.behind, &water.planar);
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

    /// 视野里有没有水，被挡住的也算。只有冰和玻璃时不必为水面做准备。
    fn any_water(&self) -> bool {
        self.water.sunk.is_some() || self.water.far.is_some() || self.sheets().wet
    }

    /// 这一帧画水要的东西；视野里没有水时为 `None`。
    fn wet(&self) -> Option<(&Water, &WaterPipelines)> {
        let any = self.any_water();
        let ready = self.water.live.as_ref().zip(self.active().water.as_ref());
        ready.filter(|_| any)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waves_are_prepared_before_the_first_pool_and_reused_across_worlds() {
        use crate::voxel::{pack::ShaderPack, textures::TileSet};
        let Ok(mut r) = crate::Renderer::offscreen([64; 2], false) else {
            return;
        };
        let tiles = TileSet::placeholder(4);
        let built = r.voxel_builder().build(&tiles, &ShaderPack::builtin_high());
        r.install_voxels(built.unwrap().from_source(1)).unwrap();
        let (v, _) = r.voxels().unwrap();
        assert!(v.water.live.is_none(), "还没有水面，先不建倒影");
        let table = v.water.waves.as_ref().unwrap().table.clone();
        assert!(r.reuse_voxels(1));
        let (v, _) = r.voxels().unwrap();
        assert_eq!(v.water.waves.as_ref().unwrap().table, table);
        r.set_shader_pack(&ShaderPack::builtin()).unwrap();
        assert!(r.voxels().unwrap().0.water.waves.is_none());
    }

    #[test]
    fn water_occlusion_respects_warmup_sunk_and_far_sea() {
        for seen in 0..OCCLUDE_WARMUP {
            assert!(!is_water_occluded(true, seen, false, false));
        }
        assert!(is_water_occluded(true, OCCLUDE_WARMUP, false, false));
        assert!(!is_water_occluded(false, OCCLUDE_WARMUP + 10, false, false));
        assert!(!is_water_occluded(true, OCCLUDE_WARMUP + 10, true, false));
        assert!(!is_water_occluded(true, OCCLUDE_WARMUP + 10, false, true));
    }
}
