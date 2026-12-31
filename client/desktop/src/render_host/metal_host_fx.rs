//! `MetalHost` 高级局内视觉特效接线（D2：#4313）：
//! 第一人称手部与手持光源、挖掘裂纹与厂房漏风贴图、粒子/能量光束/白汽/监控屏、
//! 以及附着空间、旋转线框与移动实体实例。

use super::metal_host::MetalHost;
use super::RenderHost;
use glam::{DMat4, DVec3, Vec3};
use mw_metal::hand::{HandDraw, HandImage, HandLight, HandVertex};
use mw_metal::{FogConfig, GpuInfoSnapshot};
use mw_net::DigMark;
use mw_play::{FrameOutput, FxEvent, VoxelGame};
use mw_scene::{
    scene::Frame,
    voxel::{actors::ActorRenderInstance, sky::DayCycle, Frustum},
};
use mw_telemetry::GpuInfo;
use mw_world::{BlockPos, Coord};

/// 将 `mw_metal::GpuInfoSnapshot` 逐字段转入 `mw_telemetry::GpuInfo`。
pub(super) fn map_gpu_info(s: GpuInfoSnapshot) -> GpuInfo {
    GpuInfo {
        name: s.name,
        vendor_id: s.vendor_id,
        device_id: s.device_id,
        device_type: s.device_type,
        backend: s.backend,
        driver: s.driver,
        driver_info: s.driver_info,
        limits: s.limits,
    }
}

/// 按水平视距（区块）计算默认距离雾起止范围（与 `voxel_view::fit_fog` 基线一致）。
pub(super) fn fit_fog_range(radius_chunks: i32) -> FogConfig {
    let reach = radius_chunks.max(1) as f32 * 16.0;
    FogConfig {
        start: reach * 0.55,
        end: reach * 0.9,
        enabled: true,
    }
}

/// 合并暂存的 `egui` 纹理增量，保证旧增量先于新增量应用。
pub(super) fn merge_textures_delta(
    pending: &mut egui::TexturesDelta,
    newer: egui::TexturesDelta,
) -> egui::TexturesDelta {
    if pending.is_empty() {
        return newer;
    }
    let mut merged = std::mem::take(pending);
    merged.append(newer);
    merged
}

/// 与 `mw_graphics::view::NEAR` / `FAR` 保持一致的视锥构建参数。
const VIEW_NEAR: f32 = 0.035;
const VIEW_FAR: f32 = 220.0;

/// 基于 `Frame` 与当前内部绘制尺寸构建与 `mw_graphics::Renderer::frustum` 等价的视锥。
pub(super) fn frustum_for_frame(frame: &Frame<'_>, render_size: [u32; 2]) -> Frustum {
    let aspect = render_size[0].max(1) as f32 / render_size[1].max(1) as f32;
    let fovy = if frame.fov > 0.0 {
        frame.fov.clamp(30.0, 120.0).to_radians()
    } else {
        2.0 * (0.87 / aspect).clamp(0.54, 0.97).atan()
    };
    let far = if frame.far > 0.0 { frame.far } else { VIEW_FAR };
    let forward = frame.forward.normalize_or(Vec3::NEG_Z);
    let up = frame.up.normalize_or(Vec3::Y);
    let rel = DMat4::perspective_rh(fovy.into(), aspect.into(), VIEW_NEAR.into(), far.into())
        * DMat4::look_to_rh(DVec3::ZERO, forward.into(), up.into());
    Frustum::from_view_proj(rel.as_mat4())
}

impl MetalHost {
    pub(super) fn open_window(
        window: std::sync::Arc<winit::window::Window>,
        size: [u32; 2],
        vsync: bool,
    ) -> Result<Self, String> {
        let safe_size = [size[0].max(1), size[1].max(1)];
        let renderer = mw_metal::Renderer::window(&*window, safe_size, vsync)?;
        Ok(Self {
            renderer,
            overridden: false,
            time_of_day: 0.5,
            fog_end: 0.0,
            window_size: safe_size,
            last_stats: mw_metal::FrameStats::default(),
            last_draw_times: super::HostDrawTimes::default(),
            tiles_source: None,
            pending_textures: egui::TexturesDelta::default(),
            quality: super::metal_host_quality::MetalQualityState::default(),
        })
    }

    pub(super) fn fx_draw(
        &mut self,
        frame: &Frame<'_>,
        ctx: &egui::Context,
        mut full: egui::FullOutput,
        screenshot: Option<&std::path::Path>,
    ) -> Result<(), String> {
        let started = std::time::Instant::now();
        full.textures_delta = merge_textures_delta(&mut self.pending_textures, full.textures_delta);
        if let Some(path) = screenshot {
            self.renderer.request_screenshot(path.to_path_buf());
        }
        let stats = self.renderer.draw(frame, ctx, full, None)?;
        self.last_stats = stats;
        self.last_draw_times = super::HostDrawTimes {
            submit: started.elapsed().as_secs_f32() * 1000.0,
            ..super::HostDrawTimes::default()
        };
        Ok(())
    }

    /// 尝试从当前材质包装载 10 阶段裂纹贴图与洁净室漏风高亮贴图（缺失时安全退回）。
    pub(super) fn install_fx_textures(&mut self) {
        if let Some((size, layers)) = crate::voxel_pack::crack_textures() {
            if let Err(e) = self.renderer.set_crack_textures(size, &layers) {
                eprintln!("Metal 裂纹贴图改用内置退路：{e}");
            }
        }
        if let Some((size, pixels)) = crate::voxel_pack::breach_texture() {
            if let Err(e) = self.renderer.set_breach_texture(size, &pixels) {
                eprintln!("Metal 漏风高亮贴图改用描边退路：{e}");
            }
        }
    }

    pub(super) fn fx_clear_world_residuals(&mut self) {
        self.renderer.clear_world_residuals();
    }

    pub(super) fn fx_upload_world_frame(
        &mut self,
        game: &mut VoxelGame,
        out: &mut FrameOutput,
    ) -> bool {
        self.follow(out.camera.eye);
        let removed: Vec<[Coord; 3]> = out.removed.drain(..).collect();
        crate::probe::timed("upload.chunks", || {
            self.upload_chunks(&removed, &out.meshes)
        });

        let sight = self.fog_end;
        let spaces = game.space_draws(out.camera.eye, sight);
        let news = spaces.frames.iter().any(|s| !s.meshes.is_empty());
        for id in spaces.gone {
            self.renderer.remove_space(id);
        }
        for s in spaces.frames {
            for k in &s.removed {
                self.renderer.remove_space_chunk(s.id, k.map(Coord::from));
            }
            if let Some(ring) = s.bend {
                self.renderer.bend_space(s.id, ring);
            }
            self.renderer.upload_space(s.id, &s.meshes);
            if s.hidden {
                self.renderer.hide_space(s.id);
            } else {
                self.renderer.place_space(s.id, s.place, s.cut);
            }
        }
        news
    }

    pub(super) fn fx_update_particles(
        &mut self,
        particles: &mut crate::particles::ParticleHost,
        game: &VoxelGame,
        events: &[FxEvent],
        dt: f32,
    ) {
        particles.ingest_and_step(game, events, dt);
        self.renderer.set_particles(particles.scratch());
    }

    pub(super) fn fx_update_hand(
        &mut self,
        hand: &mut crate::hand::Hand,
        game: &VoxelGame,
        view: crate::hand::View<'_>,
    ) {
        let sky = DayCycle::new(self.time_of_day).state();
        let sun_dir = Some(Vec3::from(sky.sun_dir));
        // 这个后端没有局部灯，手里的光全走手灯。
        let (lamp, step) = hand.step_hand(game, view, sun_dir, false);
        self.renderer
            .set_hand_lamp([lamp[0], lamp[1], lamp[2]], lamp[3] as f32);
        let Some(step) = step else {
            self.renderer.set_hand(None);
            return;
        };
        let verts: Vec<HandVertex> = step
            .vertices
            .iter()
            .map(|v| HandVertex {
                pos: v.pos,
                normal: v.normal,
                uv: v.uv,
                image: v.image,
            })
            .collect();
        let images: Vec<HandImage> = step
            .images
            .iter()
            .map(|img| HandImage {
                width: img.width,
                height: img.height,
                pixels: img.px.clone(),
            })
            .collect();
        self.renderer.set_hand(Some(HandDraw {
            vertices: &verts,
            key: step.key,
            images: &images,
            view_to_world: step.view_to_world,
            light: HandLight {
                sky: step.light.sky,
                block: step.light.block,
                sun: step.light.sun,
            },
        }));
    }

    pub(super) fn fx_set_spectacles(&mut self, game: &VoxelGame, dt: f32) {
        self.renderer.set_monitors(game.monitors());
        let (beams, plumes) = game.spectacles();
        self.renderer.set_energy(&beams);
        self.renderer.set_plumes(&plumes, dt);
    }

    pub(super) fn fx_draw_moving(
        &mut self,
        moving: &mut crate::moving::Moving,
        game: &mut VoxelGame,
        actors: &[ActorRenderInstance],
        frame: &Frame<'_>,
    ) {
        let frustum = frustum_for_frame(frame, self.renderer.render_size());
        let (dynamic, unseen, machines) = moving.step_for_host(game, actors, frame, frustum);
        self.renderer.set_dynamic_meshes(&dynamic);
        self.renderer.set_unseen_meshes(&unseen);
        if let Some((shapes, part_frame)) = machines {
            if !self.renderer.has_part_shapes() {
                self.renderer.set_part_shapes(shapes);
            }
            self.renderer.set_parts(part_frame);
        }
    }

    pub(super) fn fx_draw_cracks(
        &mut self,
        game: &VoxelGame,
        out: &FrameOutput,
        in_command: bool,
        others: &[DigMark],
    ) {
        if !in_command {
            let turned = crate::voxel_view::space_marks(game);
            self.renderer.set_turned(&turned);
            let cracks = crate::voxel_view::build_cracks(out, game, others);
            self.renderer.set_cracks(&cracks);
            self.renderer.set_armor_overlay(Some(game.armor_overlay()));
        } else {
            self.renderer.set_turned(&[]);
            self.renderer.set_cracks(&[]);
            self.renderer.set_armor_overlay(None);
        }
    }

    pub(super) fn fx_set_breach(&mut self, cells: &[BlockPos]) {
        let coords: Vec<[Coord; 3]> = cells.iter().map(|p| [p.x, p.y, p.z]).collect();
        self.renderer.set_breach(&coords);
    }
}
