//! `--frame-bench 目录`：无窗口、固定机位、固定界面的帧阶段基准。
//!
//! 只量主线程为一帧画面付的 CPU 时间：区块剔除、排序、批计划、写缓冲、命令记录，
//! 以及界面布局、网格化、上传、记录。世界加载完后不再推进，相机按写死的轨迹走，
//! 每帧等显卡做完再开始下一帧，相邻两帧互不干扰。结果写成 `frame-bench.md`，
//! 每组另存三张图，供两个版本逐像素对比。
//!
//! 环境变量：`MW_BENCH_WORLD` 存档目录（在副本上打开，人在存档里停下的地方；没有就用种子 2026 的新世界）、
//! `MW_BENCH_AT` 机位 `x,y,z`、`MW_BENCH_RADIUS` 水平视距（默认 12）、
//! `MW_BENCH_FRAMES` 每轮帧数（默认 300）、`MW_BENCH_ROUNDS` 轮数（默认 5）、
//! `MW_BENCH_SIZE` 界面大小 `宽,高`（默认 1600,1000）、`MW_BENCH_RATIO` 像素与界面点数之比
//! （默认 1；没有显卡时调到 0.25，软件光栅化少占处理器，界面图形数量不变）。

use crate::tool_world::ToolWorld;
use crate::{overlay::Overlay, survival::Mode, voxel_ui::VoxelUi, voxel_view as view};
use glam::{Mat3, Vec3};
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_player::FrameInput;
use mw_scene::{scene::Frame, voxel::ChunkMesh};
use mw_stream::StreamConfig;
use std::path::Path;
use std::time::{Duration, Instant};

const DEFAULT_WORLD_SEED: i64 = 2026;

mod cases;
mod place;
mod report;
use cases::{Motion, Panel, CASES};
use report::Samples;
mod frame;
pub use frame::run;

fn number(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn list(name: &str) -> Option<Vec<f32>> {
    let text = std::env::var(name).ok()?;
    text.split(',').map(|n| n.trim().parse().ok()).collect()
}

struct Rig {
    world: ToolWorld,
    vui: VoxelUi,
    gpu: Renderer,
    overlay: Overlay,
    ctx: egui::Context,
    /// 界面点数。
    size: [f32; 2],
    ratio: f32,
    eye: Vec3,
    /// 每帧重传用的网格，离相机最近的几块。
    near: Vec<ChunkMesh>,
}

impl Rig {
    fn open(compat: bool, tier: Tier, source: Option<&Path>) -> Result<Self, String> {
        let size = list("MW_BENCH_SIZE")
            .filter(|v| v.len() == 2)
            .map_or([1600., 1000.], |v| [v[0], v[1]]);
        let ratio = list("MW_BENCH_RATIO").map_or(1., |v| v[0]);
        let mut gpu = Renderer::offscreen(size.map(|v| (v * ratio) as u32), compat)?;
        gpu.keep_offscreen_target();
        let radius_h = number("MW_BENCH_RADIUS", 12) as i32;
        let cfg = StreamConfig {
            threads: 2,
            ..StreamConfig::for_view(
                radius_h,
                crate::fast_raster::detail(10) as i32,
                crate::fast_raster::enabled(),
            )
        };
        let (models, problems) = crate::voxel_pack::models();
        problems.iter().for_each(|p| eprintln!("{p}"));
        let mut world = match source {
            Some(save) => ToolWorld::open_copy(&models, save, cfg)?,
            None => ToolWorld::create(&models, DEFAULT_WORLD_SEED, cfg)?,
        };
        // 正午并停住时钟：画面看得清，前后两次运行也落在同一时刻。
        world.command("/time set 12")?;
        world.command("/time stop")?;
        view::enable(
            &mut gpu,
            &world.game.tile_blocks(),
            &world.game.tile_names(),
            tier,
        )?;
        view::fit_fog(&mut gpu, radius_h);
        place::stand(&mut world, source)?;
        // 机位已定。等待远景时沿用桌面的上报间隔，避免每次轮询都发送完整区块清单。
        world.use_desktop_sync();
        let ctx = egui::Context::default();
        crate::storage::fonts(&ctx);
        let mut rig = Self {
            vui: VoxelUi::in_world(&world.game)?,
            overlay: Overlay::new(None),
            world,
            gpu,
            ctx,
            size,
            ratio,
            eye: Vec3::ZERO,
            near: Vec::new(),
        };
        rig.settle()?;
        Ok(rig)
    }

    /// 以零游戏时间等区块、光照和网格全部交付。
    fn settle(&mut self) -> Result<(), String> {
        let deadline = Instant::now() + Duration::from_secs(300);
        let mut calm = 0;
        let mut loaded = 0;
        let mut meshes = std::collections::BTreeMap::new();
        while calm < 100 {
            if Instant::now() > deadline {
                return Err("等待区块加载超时".into());
            }
            let out = self.world.frame(&FrameInput::default(), 0.);
            for key in &out.removed {
                meshes.remove(&key.map(i64::from));
            }
            meshes.extend(out.meshes.iter().map(|m| (m.key, m.clone())));
            view::set_environment(&mut self.gpu, &out.environment);
            self.eye = out.camera.eye.as_vec3();
            // 区块是服务端陆续发来的，个数不再变才算到齐。
            let now = self.world.game.loaded_chunks().len();
            let arriving = std::mem::replace(&mut loaded, now) != now;
            let idle = self.world.game.stream_is_idle() && !arriving;
            calm = if idle { calm + 1 } else { 0 };
            std::thread::sleep(Duration::from_millis(2));
        }
        // 按坐标顺序一次传完：每次运行的缓冲分页相同，画面才能逐像素对比。
        if let Some((voxels, device)) = self.gpu.voxels() {
            for mesh in meshes.values() {
                voxels.upload(device, std::slice::from_ref(mesh));
            }
        }
        let centre = |k: [i64; 3]| Vec3::from(k.map(|v| (v * 16 + 8) as f32));
        let mut all: Vec<_> = meshes
            .into_values()
            .filter(|m| !m.opaque.is_empty())
            .collect();
        all.sort_by(|a, b| {
            let d = |m: &ChunkMesh| centre(m.key).distance_squared(self.eye);
            d(a).total_cmp(&d(b)).then(a.key.cmp(&b.key))
        });
        all.truncate(8);
        self.near = all;
        for _ in 0..40 {
            self.overlay.update(&self.world.game, 0., 0., false);
        }
        Ok(())
    }

    fn set_panel(&mut self, panel: Panel) {
        let open = !matches!(self.vui.ui.ui.screen, mw_ui::Screen::Hud);
        if open != (panel == Panel::Inventory) {
            let key = if open {
                mw_ui::Key::Escape
            } else {
                mw_ui::Key::Inventory
            };
            self.vui.ui.push_events([mw_ui::UiEvent::Key(key)]);
        }
        self.overlay.debug = panel == Panel::Debug;
    }
}
