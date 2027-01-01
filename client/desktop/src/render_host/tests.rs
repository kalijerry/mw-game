//! 桌面端渲染宿主抽象边界与默认降级钩子的单元测试。

use super::*;
#[cfg(feature = "factory")]
mod live;
use mw_graphics::{
    framegen::{Mode, Presented, State},
    voxel::pack::Tier,
    DrawDetail, DrawTimes, UpscaleMethod, VoxelStats,
};

/// 仅实现基线契约的最小无窗口桩后端，用于验证默认降级钩子与对象安全性。
#[derive(Default)]
struct StubHost {
    time: f32,
    followed: Option<DVec3>,
    removed: Vec<[i64; 3]>,
    uploaded: usize,
    tiles: Option<(u64, mw_scene::delivery::materials::TileSet)>,
    reject_once: bool,
    resets: usize,
    fog: Option<[f32; 2]>,
    draws: usize,
    flushes: usize,
    size: [u32; 2],
}

impl SceneSink for StubHost {
    fn set_world_tiles(
        &mut self,
        source: u64,
        tiles: mw_scene::delivery::materials::TileSet,
    ) -> Result<(), String> {
        self.tiles = Some((source, tiles));
        Ok(())
    }
    fn world_tiles(&self) -> Option<(u64, &mw_scene::delivery::materials::TileSet)> {
        self.tiles.as_ref().map(|(s, t)| (*s, t))
    }
    fn apply_resources(&mut self, eye: DVec3, batch: &mw_scene::delivery::Batch) -> bool {
        if std::mem::take(&mut self.reject_once) {
            return false;
        }
        if batch.full {
            self.resets += 1;
        }
        self.followed = Some(eye);
        self.removed.extend_from_slice(&batch.changes.removed);
        self.uploaded += batch.changes.meshes.len();
        true
    }
}

impl RenderHost for StubHost {
    fn backend_name(&self) -> &'static str {
        "stub"
    }

    fn resize(&mut self, size: [u32; 2]) {
        self.size = size;
    }

    fn suspend_window(&mut self) {}

    fn resume_window(&mut self, _window: Arc<Window>, size: [u32; 2]) -> Result<(), String> {
        self.size = size;
        Ok(())
    }

    fn time_of_day(&self) -> f32 {
        self.time
    }

    fn set_time_of_day(&mut self, time: f32) {
        self.time = time;
    }

    fn fit_fog(&mut self, radius_chunks: i32) {
        let reach = radius_chunks as f32 * 16.0;
        self.fog = Some([reach * 0.55, reach * 0.9]);
    }

    fn set_fog_range(&mut self, near: f32, far: f32) {
        self.fog = Some([near, far]);
    }

    fn voxels_ready(&self) -> bool {
        true
    }

    fn apply_egui_textures(&mut self, _delta: egui::TexturesDelta) {}

    fn flush(&mut self) {
        self.flushes += 1;
    }

    fn draw(
        &mut self,
        _frame: &Frame<'_>,
        _ctx: &egui::Context,
        _full: egui::FullOutput,
        _screenshot: Option<&Path>,
    ) -> Result<(), String> {
        self.draws += 1;
        Ok(())
    }

    fn take_shots(&mut self) -> Vec<(PathBuf, Result<(), String>)> {
        Vec::new()
    }

    fn gpu_info(&self) -> GpuInfo {
        GpuInfo {
            name: "Stub GPU".into(),
            vendor_id: 0,
            device_id: 0,
            device_type: "Virtual".into(),
            backend: "stub".into(),
            driver: String::new(),
            driver_info: String::new(),
            limits: Vec::new(),
        }
    }

    fn gpu_ms(&self) -> Option<f32> {
        None
    }

    fn gpu_passes(&self) -> Vec<HostPassTime> {
        Vec::new()
    }

    fn draw_times(&self) -> HostDrawTimes {
        HostDrawTimes::default()
    }

    fn voxel_stats(&self) -> Option<HostVoxelStats> {
        None
    }

    fn set_vsync(&mut self, on: bool) -> String {
        if on { "Fifo" } else { "Immediate" }.into()
    }

    fn render_size(&self) -> ([u32; 2], Option<&str>) {
        (self.size, None)
    }

    fn window_pixels(&self) -> u64 {
        u64::from(self.size[0]) * u64::from(self.size[1])
    }
}

#[test]
fn baseline_host_degrades_optional_hooks_safely() {
    let mut host: Box<dyn RenderHost> = Box::new(StubHost::default());
    assert_eq!(host.backend_name(), "stub");
    assert_eq!(host.capabilities(), HostCapabilities::baseline());
    assert_eq!(host.active_tier(), HostShaderTier::Baseline);
    assert!(!host.needs_smoothing());
    assert!(!host.has_breach_texture());
    assert_eq!(host.upscale_method(), None);
    assert!(!host.generating());
    assert_eq!(host.frame_generation_problem(), None);
    assert_eq!(host.generation_state(), None);
    assert_eq!(host.presented(), None);
    assert_eq!(host.presented_gaps(), None);
    assert!(host.as_wgpu().is_none());
    assert!(host.as_wgpu_mut().is_none());

    host.resize([1280, 720]);
    assert_eq!(host.render_size(), ([1280, 720], None));
    assert_eq!(host.window_pixels(), 1280 * 720);
    host.set_time_of_day(0.45);
    assert!((host.time_of_day() - 0.45).abs() < 1e-6);
    host.set_generation_limit(Some(60));
    host.set_generation_mode(HostGenerationMode::Always);
    host.remove_frame_generator();
    host.clear_world_residuals();
    host.set_breach(&[]);
}

#[test]
fn wgpu_host_type_mappings_preserve_fields() {
    assert_eq!(wgpu_map::map_tier(Tier::Baseline), HostShaderTier::Baseline);
    assert_eq!(wgpu_map::map_tier(Tier::Top), HostShaderTier::Top);
    assert_eq!(
        wgpu_map::map_upscale(UpscaleMethod::Ai),
        HostUpscaleMethod::Ai
    );
    assert_eq!(
        wgpu_map::map_upscale(UpscaleMethod::XessSr),
        HostUpscaleMethod::XessSr
    );
    assert_eq!(wgpu_map::map_gen_mode(HostGenerationMode::Auto), Mode::Auto);
    assert_eq!(
        wgpu_map::map_gen_state(State::Running),
        HostGenerationState::Running
    );
    assert_eq!(
        wgpu_map::map_presented(Presented {
            real: 10,
            generated: 5
        }),
        HostPresented {
            real: 10,
            generated: 5
        }
    );
    let dt = DrawTimes {
        slot_wait: 0.125,
        turn_wait: 0.75,
        acquire: 1.0,
        scene: 2.0,
        hud: 0.5,
        submit: 0.25,
        present: 3.0,
        detail: DrawDetail {
            cull: 0.1,
            sort: 0.2,
            batch: 0.3,
            write: 0.4,
            hud_mesh: 0.05,
            hud_upload: 0.06,
            hud_record: 0.07,
        },
    };
    let mapped_dt = wgpu_map::map_draw_times(dt);
    assert_eq!(mapped_dt.slot_wait, 0.125);
    assert_eq!(mapped_dt.turn_wait, 0.75);
    assert_eq!(mapped_dt.acquire, 1.0);
    assert_eq!(mapped_dt.scene, 2.0);
    assert_eq!(mapped_dt.detail.hud_record, 0.07);
    let stats = VoxelStats::from_counts(100, 80, 120, 2, 4096).with_shadow_redraws(7);
    let mapped_stats = wgpu_map::map_voxel_stats(stats);
    assert_eq!(mapped_stats.truncated_chunks, 20);
    assert_eq!(mapped_stats.shadow_redraws, 7);
}

#[test]
fn world_tiles_reach_the_alternative_host_in_order() {
    let mut host = StubHost::default();
    assert!(!host.wants_world_tiles(42));
    let mut set = mw_scene::delivery::materials::TileSet::placeholder(1);
    set.surfaces.push(mw_scene::delivery::materials::Surface {
        map: vec![0x6f; 1024],
        ..Default::default()
    });
    host.set_world_tiles(42, set.clone()).unwrap();
    assert_eq!(host.world_tiles(), Some((42, &set)));
}

#[cfg(target_os = "macos")]
#[test]
fn metal_host_helpers_map_gpu_info_fog_and_texture_deltas() {
    use super::metal_host::{fit_fog_range, map_gpu_info, merge_textures_delta};

    let snap = mw_metal::GpuInfoSnapshot {
        name: "Apple M5 Max".into(),
        vendor_id: mw_metal::APPLE_VENDOR_ID,
        device_id: 0,
        device_type: "integrated".into(),
        backend: "metal".into(),
        driver: "Metal4".into(),
        driver_info: "Apple10".into(),
        limits: vec![("metalfx_temporal".into(), "true".into())],
    };
    let info = map_gpu_info(snap);
    assert_eq!(info.backend, "metal");
    assert_eq!(info.vendor_id, mw_metal::APPLE_VENDOR_ID);
    assert_eq!(info.name, "Apple M5 Max");
    assert_eq!(info.limits.len(), 1);

    let fog = fit_fog_range(10);
    assert!(fog.enabled);
    assert!((fog.start - 88.0).abs() < 1e-4);
    assert!((fog.end - 144.0).abs() < 1e-4);

    let mut pending = egui::TexturesDelta::default();
    pending.free.push(egui::TextureId::Managed(1));
    let mut newer = egui::TexturesDelta::default();
    newer.free.push(egui::TextureId::Managed(2));
    let merged = merge_textures_delta(&mut pending, newer);
    assert!(pending.is_empty());
    assert_eq!(
        merged.free,
        vec![egui::TextureId::Managed(1), egui::TextureId::Managed(2)]
    );
}
