//! `--dual-bench 目录`：面向决策 0003 的 `wgpu` / `metal` 同场景离屏对照基准。
//!
//! 两个后端复用同一份世界种子（或 `MW_BENCH_WORLD` 存档副本）、区块网格上传顺序、
//! 渲染分辨率、光影档位、视距、昼夜时刻、预热帧数与相机轨迹，独立输出冷启动分段、
//! CPU 提交耗时、输入到提交延迟、GPU 耗时、内存口径、参考帧 PNG 以及状态回退核对结果。
//!
//! 环境变量：`MW_BENCH_WORLD` 存档目录（可选，默认种子 2026 新世界）、`MW_BENCH_RADIUS`
//! 水平视距（默认 8）、`MW_BENCH_SIZE` 分辨率 `宽,高`（默认 1280,720）、`MW_BENCH_WARMUP`
//! 预热帧数（默认 20）、`MW_BENCH_FRAMES` 每轮帧数（默认 60）、`MW_BENCH_ROUNDS` 轮数
//! （默认 3）、`MW_BENCH_MOTION` 轨迹 `still` / `turn` / `orbit`（默认 `turn`）。

#[cfg(all(feature = "factory", target_os = "macos"))]
mod metal_run;
#[cfg(feature = "factory")]
mod prepare;
#[cfg(feature = "factory")]
mod wgpu_run;

use crate::metal_backend::RenderBackend;
#[cfg(feature = "factory")]
use glam::{Mat3, Vec3};
use mw_graphics::voxel::pack::Tier;
use std::path::Path;

#[cfg(feature = "factory")]
pub(super) const SEED: i64 = 2026;
#[cfg(feature = "factory")]
pub(super) const TIME_OF_DAY: f32 = 12.0 / 24.0;
#[cfg(feature = "factory")]
pub(super) const VIEW_FOV_DEG: f32 = 0.0;

#[cfg(feature = "factory")]
#[derive(Clone, Copy, Debug)]
pub(super) enum Motion {
    Still,
    Turn,
    Orbit,
}

#[cfg(feature = "factory")]
pub(super) struct BenchCfg {
    pub(super) size: [u32; 2],
    pub(super) radius_h: i32,
    pub(super) warmup: usize,
    pub(super) frames: usize,
    pub(super) rounds: usize,
    pub(super) motion: Motion,
    pub(super) tier: Tier,
    pub(super) compat: bool,
    pub(super) world_dir: Option<std::path::PathBuf>,
}

#[cfg(feature = "factory")]
impl BenchCfg {
    fn from_env(compat: bool, tier: Tier) -> Self {
        let num = |k: &str, d: usize| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(d)
        };
        let size = std::env::var("MW_BENCH_SIZE")
            .ok()
            .and_then(|s| {
                let mut it = s.split(',').filter_map(|p| p.trim().parse::<u32>().ok());
                Some([it.next()?, it.next()?])
            })
            .unwrap_or([1280, 720]);
        let motion = match std::env::var("MW_BENCH_MOTION")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "still" => Motion::Still,
            "orbit" => Motion::Orbit,
            _ => Motion::Turn,
        };
        Self {
            size: [size[0].max(64), size[1].max(64)],
            radius_h: (num("MW_BENCH_RADIUS", 8) as i32).max(2),
            warmup: num("MW_BENCH_WARMUP", 20),
            frames: num("MW_BENCH_FRAMES", 60).max(1),
            rounds: num("MW_BENCH_ROUNDS", 3).max(1),
            motion,
            tier,
            compat,
            world_dir: std::env::var_os("MW_BENCH_WORLD").map(Into::into),
        }
    }
}

#[cfg(feature = "factory")]
pub(super) struct PreparedWorld {
    pub(super) world: crate::tool_world::ToolWorld,
    pub(super) meshes: Vec<mw_scene::voxel::ChunkMesh>,
    pub(super) eye: glam::DVec3,
    pub(super) far: f32,
    pub(super) world_init_ms: f64,
    pub(super) probe: serde_json::Value,
}

#[cfg(feature = "factory")]
pub(super) struct RunStats {
    pub(super) backend: &'static str,
    pub(super) device: String,
    pub(super) driver: String,
    pub(super) driver_info: String,
    pub(super) renderer_init_ms: f64,
    pub(super) tiles_upload_ms: f64,
    pub(super) chunks_upload_ms: f64,
    pub(super) first_frame_ms: f64,
    pub(super) gpu_source: &'static str,
    pub(super) cpu_submit_us: Vec<u64>,
    pub(super) input_to_submit_us: Vec<u64>,
    pub(super) gpu_us: Vec<u64>,
    pub(super) rss_peak_kib: Option<u64>,
    pub(super) metal_allocated_peak_bytes: Option<u64>,
    pub(super) chunks_drawn: usize,
    pub(super) triangles_drawn: u64,
    pub(super) tiles_count: usize,
    pub(super) ref_frame_index: usize,
}

#[cfg(feature = "factory")]
pub(super) fn camera_pose(
    base_eye: glam::DVec3,
    motion: Motion,
    index: usize,
) -> (glam::DVec3, Vec3) {
    let t = index as f32;
    let base_fwd = Vec3::new(0.0, -0.14, -1.0).normalize();
    match motion {
        Motion::Still => (base_eye, base_fwd),
        Motion::Turn => {
            let yaw = (t * 0.75).to_radians();
            (base_eye, Mat3::from_rotation_y(-yaw) * base_fwd)
        }
        Motion::Orbit => {
            let ang = (t * 1.2).to_radians();
            let offset = glam::DVec3::new((ang.sin() * 6.0) as f64, 1.5, (ang.cos() * 6.0) as f64);
            let eye = base_eye + offset;
            let look = (base_eye - eye).as_vec3().normalize_or(base_fwd);
            (eye, look)
        }
    }
}

#[cfg(feature = "factory")]
pub(super) fn rss_now_kib() -> Option<u64> {
    #[cfg(target_os = "linux")]
    return mw_play::bench::stats::peak_rss_kib();
    #[cfg(target_os = "macos")]
    {
        let pid = std::process::id().to_string();
        let out = std::process::Command::new("ps")
            .args(["-o", "rss=", "-p", &pid])
            .output()
            .ok()?;
        let s = String::from_utf8_lossy(&out.stdout);
        s.trim().parse::<u64>().ok()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    None
}

pub fn run(dir: &Path, backend: RenderBackend, compat: bool, tier: Tier) -> Result<(), String> {
    #[cfg(not(feature = "factory"))]
    {
        let _ = (dir, backend, compat, tier);
        Err("--dual-bench 需要带工厂内容的构建".into())
    }
    #[cfg(feature = "factory")]
    {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let cfg = BenchCfg::from_env(compat, tier);
        let prep = prepare::prepare_world(&cfg)?;
        let name = if backend == RenderBackend::Metal {
            "metal"
        } else {
            "wgpu"
        };
        let shot = dir.join(format!("{name}.png"));
        let stats = match backend {
            RenderBackend::Wgpu => wgpu_run::run(&cfg, &prep, &shot)?,
            RenderBackend::Metal => {
                #[cfg(target_os = "macos")]
                {
                    metal_run::run(&cfg, &prep, &shot)?
                }
                #[cfg(not(target_os = "macos"))]
                {
                    return Err("原生 Metal 后端仅支持 macOS；请使用默认的 wgpu 后端".into());
                }
            }
        };
        let report = prepare::build_report(&cfg, &prep, &stats, &shot);
        let out_json = dir.join(format!("{}.json", stats.backend));
        let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
        std::fs::write(&out_json, &text).map_err(|e| e.to_string())?;
        println!("{text}");
        Ok(())
    }
}
