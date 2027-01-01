//! 渲染器：独占显卡资源，只读借用一份完整场景来画。
//!
//! GPU ownership ends here. Render inputs borrow a complete, read-only scene.
mod blit;
pub mod camera_opt;
pub mod caps;
mod capture;
pub use capture::{differing_pixels, write_png};
pub mod debris;
mod device;
mod device_select;
mod diagnostics;
mod draw;
mod draw_times;
pub mod effect;
pub mod framegen;
mod geometry;
mod glass_backdrop;
mod gpu_timer;
pub mod grid;
mod guard;
mod hud_cache;
mod hud_pass;
mod hud_sync;
pub mod lens;
pub mod lights;
mod memory;
mod monitor;
mod motion;
pub mod optics;
pub mod origin;
pub mod peek;
mod photo;
mod pipeline;
pub mod players;
mod post;
mod ray_lamps;
pub use ray_lamps::{set_lamp_ray_query, take_lamp_device_loss};
pub mod room;
mod scene;

#[cfg(test)]
mod shader_catalog_tests;
pub mod shader_check;
mod shading;
mod stage;
mod targets;
#[cfg(feature = "training-capture")]
pub mod training;
mod upscale;
mod view;
pub mod viewmodel;
pub mod voxel;
mod window_worker;

pub use device::GpuReport;
use device::Screen;
pub use device_select::BackendPreference;
pub use draw_times::{DrawDetail, DrawTimes};
pub use geometry::fovy;
use geometry::{cube_mesh, Batch};
pub use gpu_timer::{PassCounts, PassTime};
pub use guard::guarded;
pub use memory::{Budget, GpuMemory, MemoryProbe, MemoryUse, PageUse};
use mw_scene::scene::Frame;
pub use mw_scene::voxel::daylight::AirModel;
use pipeline::Passes;
pub use pipeline::DEPTH;
pub use room::tier_bytes;
pub use shading::{BuiltVoxels, DepthBlur, VoxelBuilder};
pub use stage::{General, Quality, UpscalerFactory};
use std::path::Path;
use std::time::{Duration, Instant};
pub use upscale::{
    xess_installed, Guides, Inputs as UpscaleInputs, Method as UpscaleMethod, Upscaler,
};
pub use voxel::VoxelStats;
use wgpu::*;
pub use window_worker::WindowRenderer;

pub struct Renderer {
    times: DrawTimes,
    screen: Screen,
    pipelines: Passes,
    stage: stage::Stage,
    mesh: Buffer,
    revision: Option<u64>,
    landscape: Batch,
    casters: Batch,
    structures: Batch,
    moving: Batch,
    avatars: Vec<(mw_scene::scene::Cube, glam::Quat)>,
    hud: egui_wgpu::Renderer,
    hud_cache: hud_cache::HudCache,
    glass_backdrop: glass_backdrop::GlassBackdrop,
    voxel: Option<voxel::VoxelRenderer>,
    /// 装着的区块渲染器是用什么建的，见 `reuse_voxels`。
    voxel_source: Option<u64>,
    /// 高档写线性亮度并走后处理。
    glow: bool,
    /// 最高档的景深。
    depth_blur: DepthBlur,
    /// 最高档用哪套空气。
    air_model: AirModel,
    layered_sky: bool,
    /// 装上后主通道分两遍画不透明区块。
    culler: Option<Box<dyn voxel::cull::ChunkCuller>>,
    /// 场景画完后叠加的附加通道。
    effects: Vec<(&'static str, Box<dyn effect::SceneEffect>)>,
    /// 各项画质的请求，见 [`caps`]。
    quality_request: Option<caps::Request>,
    /// 镜头设置和装上的镜头通道，见 [`lens`]。
    lens: lens::LensRack,
    /// 相机周围的体素网格，有人要读时才建，见 [`grid::GridWriter`]。
    grid: Option<grid::VoxelGrid>,
    /// 没有指定时按光影档位。
    tracing: Option<grid::Tracing>,
    /// 装上后两张真实帧之间多送一张生成的画面。
    generation: Option<framegen::Generation>,
    generation_problem: Option<String>,
    shots: capture::Shots,
    peek: peek::Peeking,
    photo: photo::Meter,
    /// 显卡坐标的原点，见 [`origin`]。
    origin: origin::Origin,
    /// 第一人称的手。
    hand: viewmodel::ViewModel,
    monitors: monitor::Monitors,
    /// 离屏且不存图时画进这里，只有基准会用到。
    scratch: Option<Texture>,
    #[cfg(feature = "training-capture")]
    probe: Option<training::Probe>,
    /// Time of day, 0 = midnight, 0.5 = noon. Drives sky, fog and skylight.
    pub time_of_day: f32,
}

impl Renderer {
    /// 打开窗口。厂商超分算法要在创建设备时准备，所以 `method` 在这里就要给；
    /// 准备不成时照常打开，原因见 [`Renderer::upscale_refused`]。
    pub fn window(
        target: impl Into<SurfaceTarget<'static>>,
        size: [u32; 2],
        compat: bool,
        method: UpscaleMethod,
    ) -> Result<Self, String> {
        Self::window_with_preference(target, size, compat, method, BackendPreference::Auto)
    }

    /// 按后端偏好打开窗口。Windows 兼容模式始终只用 DX12，且关闭多重采样。
    /// 实际启用的后端见 [`Renderer::gpu_report`]。
    pub fn window_with_preference(
        target: impl Into<SurfaceTarget<'static>>,
        size: [u32; 2],
        compat: bool,
        method: UpscaleMethod,
        preference: BackendPreference,
    ) -> Result<Self, String> {
        Self::open(Some(target.into()), size, compat, method, preference)
    }

    /// Screenshots finished or failed since the last call; never waits. Call once a frame.
    pub fn take_shots(&mut self) -> Vec<(std::path::PathBuf, Result<(), String>)> {
        self.shots.poll(&self.screen.device)
    }

    pub fn offscreen(size: [u32; 2], compat: bool) -> Result<Self, String> {
        Self::offscreen_with_preference(size, compat, BackendPreference::Auto)
    }

    /// 离屏测试和跑分与窗口使用同一套后端选择和回退规则。
    pub fn offscreen_with_preference(
        size: [u32; 2],
        compat: bool,
        preference: BackendPreference,
    ) -> Result<Self, String> {
        Self::open(None, size, compat, UpscaleMethod::General, preference)
    }

    /// 为离屏同帧对照按所选算法申请原生设备特性，调用方仍需逐帧核对实际算法。
    pub fn offscreen_with_method(
        size: [u32; 2],
        compat: bool,
        method: UpscaleMethod,
    ) -> Result<Self, String> {
        Self::open(None, size, compat, method, BackendPreference::Auto)
    }

    fn open(
        target: Option<SurfaceTarget<'static>>,
        size: [u32; 2],
        compat: bool,
        method: UpscaleMethod,
        preference: BackendPreference,
    ) -> Result<Self, String> {
        let prepare = |screen: &Screen| {
            let device = &screen.device;
            guarded(device, || {
                let pipelines = Passes::new(device);
                let stage = stage::Stage::new(
                    device,
                    screen.size,
                    screen.output(),
                    &pipelines.layouts,
                    screen.gpu.transient_saves_memory,
                );
                let mesh = cube_mesh(device);
                let hud = egui_wgpu::Renderer::new(device, screen.format, Default::default());
                (pipelines, stage, mesh, hud)
            })
        };
        let (screen, (pipelines, stage, mesh, hud)) =
            Screen::open_with_preference(target, size, compat, method, preference, prepare)?;
        Ok(Self {
            times: DrawTimes::default(),
            screen,
            pipelines,
            stage,
            mesh,
            hud,
            hud_cache: Default::default(),
            glass_backdrop: glass_backdrop::GlassBackdrop::new(),
            voxel: None,
            voxel_source: None,
            glow: false,
            depth_blur: DepthBlur::Off,
            air_model: AirModel::Physical,
            layered_sky: true,
            culler: None,
            effects: Vec::new(),
            quality_request: None,
            lens: Default::default(),
            grid: None,
            tracing: None,
            generation: None,
            generation_problem: None,
            shots: Default::default(),
            peek: Default::default(),
            photo: Default::default(),
            origin: Default::default(),
            hand: Default::default(),
            monitors: Default::default(),
            scratch: None,
            #[cfg(feature = "training-capture")]
            probe: None,
            time_of_day: 0.45,
            revision: None,
            landscape: Batch::default(),
            casters: Batch::default(),
            structures: Batch::default(),
            moving: Batch::default(),
            avatars: Vec::new(),
        })
    }

    /// Chunk renderer, once enabled. Use it to feed meshes.
    pub fn voxels(&mut self) -> Option<(&mut voxel::VoxelRenderer, &wgpu::Device)> {
        let device = &self.screen.device;
        self.voxel.as_mut().map(|v| (v, device))
    }

    pub fn resize(&mut self, size: [u32; 2]) {
        self.screen.resize(size);
        self.scratch = None;
    }
}
