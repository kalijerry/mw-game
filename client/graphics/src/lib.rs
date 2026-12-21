//! GPU ownership ends here. Render inputs borrow a complete, read-only scene.
mod capture;
mod device;
mod device_select;
mod diagnostics;
mod draw_times;
mod geometry;
mod gpu_timer;
mod hud_cache;
mod hud_pass;
mod hud_sync;
mod pipeline;
pub mod players;
pub mod voxel;

pub use device::GpuReport;
use device::Screen;
pub use draw_times::{DrawDetail, DrawTimes};
use geometry::{cube_mesh, Batch, Camera};
use mw_scene::scene::Frame;
use mw_scene::voxel::sky::DayCycle;
use pipeline::{depth_attachment, Passes};
use std::path::Path;
use std::time::{Duration, Instant};
pub use voxel::VoxelStats;
use wgpu::*;

pub struct Renderer {
    times: DrawTimes,
    screen: Screen,
    pipelines: Passes,
    mesh: Buffer,
    revision: Option<u64>,
    landscape: Batch,
    casters: Batch,
    structures: Batch,
    moving: Batch,
    avatars: Vec<(mw_scene::scene::Cube, glam::Quat)>,
    hud: egui_wgpu::Renderer,
    hud_cache: hud_cache::HudCache,
    voxel: Option<voxel::VoxelRenderer>,
    shots: capture::Shots,
    /// 离屏且不存图时画进这里，只有基准会用到。
    scratch: Option<Texture>,
    /// Time of day, 0 = midnight, 0.5 = noon. Drives sky, fog and skylight.
    pub time_of_day: f32,
}

impl Renderer {
    pub fn window(
        target: impl Into<SurfaceTarget<'static>>,
        size: [u32; 2],
        compat: bool,
    ) -> Result<Self, String> {
        Self::new(Screen::open(Some(target.into()), size, compat)?)
    }

    /// Screenshots finished or failed since the last call; never waits. Call once a frame.
    pub fn take_shots(&mut self) -> Vec<(std::path::PathBuf, Result<(), String>)> {
        self.shots.poll(&self.screen.device)
    }

    pub fn offscreen(size: [u32; 2], compat: bool) -> Result<Self, String> {
        Self::new(Screen::open(None, size, compat)?)
    }

    fn new(screen: Screen) -> Result<Self, String> {
        let device = &screen.device;
        let validation = device.push_error_scope(ErrorFilter::Validation);
        let pipelines = Passes::new(device, screen.format, screen.samples);
        let mesh = cube_mesh(device);
        let hud = egui_wgpu::Renderer::new(device, screen.format, Default::default());
        if let Some(err) = pollster::block_on(validation.pop()) {
            return Err(err.to_string());
        }
        Ok(Self {
            times: DrawTimes::default(),
            screen,
            pipelines,
            mesh,
            hud,
            hud_cache: Default::default(),
            voxel: None,
            shots: Default::default(),
            scratch: None,
            time_of_day: 0.45,
            revision: None,
            landscape: Batch::default(),
            casters: Batch::default(),
            structures: Batch::default(),
            moving: Batch::default(),
            avatars: Vec::new(),
        })
    }

    /// Turns on the chunk renderer. `pack` selects the shader set; unusable
    /// packs fall back to the built-in baseline. Returns the pack in use.
    pub fn enable_voxels(
        &mut self,
        tiles: &voxel::textures::TileSet,
        pack: &voxel::pack::ShaderPack,
    ) -> Result<String, String> {
        let s = &self.screen;
        let v = voxel::VoxelRenderer::new(
            &s.device, &s.queue, s.format, s.samples, s.mdi, tiles, pack,
        )?;
        let origin = v.pack_origin.clone();
        self.voxel = Some(v);
        Ok(origin)
    }

    /// Chunk renderer, once enabled. Use it to feed meshes.
    pub fn voxels(&mut self) -> Option<(&mut voxel::VoxelRenderer, &wgpu::Device)> {
        let device = &self.screen.device;
        self.voxel.as_mut().map(|v| (v, device))
    }

    pub fn resize(&mut self, size: [u32; 2]) {
        self.screen.resize(size);
    }

    fn scene(&mut self, encoder: &mut CommandEncoder, frame: &Frame<'_>, target: &TextureView) {
        let s = &self.screen;
        let p = &self.pipelines;
        let camera = Camera::new(frame, s.size, s.format.is_srgb());
        s.queue
            .write_buffer(&p.camera, 0, bytemuck::bytes_of(&camera));
        if self.revision.is_none() {
            self.landscape.upload(&s.device, &s.queue, frame.landscape);
            let casters: Vec<_> = frame
                .landscape
                .iter()
                .copied()
                .filter(|c| c.glow >= 0. && c.center[1] < 14.)
                .collect();
            self.casters.upload(&s.device, &s.queue, &casters);
        }
        if self.revision != Some(frame.revision) {
            self.structures
                .upload(&s.device, &s.queue, frame.structures);
            self.revision = Some(frame.revision);
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("sunlight"),
                color_attachments: &[],
                depth_stencil_attachment: depth_attachment(&p.shadow, StoreOp::Store),
                ..Default::default()
            });
            pass.set_pipeline(&p.depth);
            pass.set_bind_group(0, &p.global, &[]);
            pass.set_vertex_buffer(0, self.mesh.slice(..));
            self.casters.draw(&mut pass);
            self.structures.draw(&mut pass);
        }
        self.moving
            .upload_moving(&s.device, &s.queue, frame.moving, &self.avatars);
        self.avatars.clear();
        let sky = DayCycle::new(self.time_of_day).state();
        let active_voxels = self.voxel.as_mut().filter(|v| v.has_chunks()).map(|v| {
            let vp = Camera::view_proj(frame, s.size);
            v.prepare(&s.device, &s.queue, vp, frame.eye, frame.seconds, &sky);
            v.draw_shadow(encoder);
            &*v
        });
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("coast"),
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: s.color.as_ref().unwrap_or(target),
                resolve_target: s.color.as_ref().map(|_| target),
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: if s.color.is_some() {
                        StoreOp::Discard
                    } else {
                        StoreOp::Store
                    },
                },
            })],
            depth_stencil_attachment: depth_attachment(&s.depth, StoreOp::Discard),
            ..Default::default()
        });
        match active_voxels.as_ref() {
            Some(v) => v.draw_sky(&mut pass),
            None => {
                pass.set_pipeline(&p.sky);
                pass.set_bind_group(0, &p.global, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        pass.set_pipeline(&p.terrain);
        pass.set_bind_group(0, &p.global, &[]);
        pass.set_bind_group(1, &p.sampling, &[]);
        pass.set_vertex_buffer(0, self.mesh.slice(..));
        self.structures.draw(&mut pass);
        self.moving.draw(&mut pass);
        if active_voxels.is_none() {
            self.landscape.draw(&mut pass);
        }
        if let Some(v) = active_voxels {
            v.draw(&mut pass);
        }
    }

    pub fn draw(
        &mut self,
        frame: &Frame<'_>,
        ctx: &egui::Context,
        out: egui::FullOutput,
        file: Option<&Path>,
    ) -> Result<(), String> {
        self.set_egui_textures(&out.textures_delta.set);
        let s = &self.screen;
        let t0 = Instant::now();
        let present = s.acquire()?;
        let acquired = t0.elapsed();
        // Window frames are copied out once drawn; offscreen tools draw into their own texture.
        let snapshot = file
            .filter(|_| present.is_none())
            .map(|_| capture::texture(&s.device, s.size, s.format));
        let copy_out = self
            .shots
            .window_copy(file, present.is_some(), s.can_copy_surface());
        if let Some(texture) = snapshot
            .as_ref()
            .or_else(|| present.as_ref().map(|p| &p.texture))
            .or(self.scratch.as_ref())
        {
            let target = texture.create_view(&Default::default());
            let mut encoder = s.device.create_command_encoder(&Default::default());
            if let Some(t) = &s.timer {
                t.begin(&mut encoder);
            }
            let t1 = Instant::now();
            self.scene(&mut encoder, frame, &target);
            let scene = t1.elapsed();
            let t2 = Instant::now();
            let (extra, hud_parts) =
                self.draw_hud(&mut encoder, &target, ctx, out.shapes, out.pixels_per_point);
            let hud = t2.elapsed();
            let s = &self.screen;
            let window = present.as_ref().filter(|_| copy_out).map(|p| &p.texture);
            let readback =
                capture::Shots::record(&s.device, &mut encoder, snapshot.as_ref(), window);
            let wrote = self.screen.timer.as_ref().is_some_and(|t| t.will_write());
            if let Some(t) = &mut self.screen.timer {
                t.end(&mut encoder);
            }
            let s = &self.screen;
            let t3 = Instant::now();
            s.queue.submit(extra.into_iter().chain([encoder.finish()]));
            let submit = t3.elapsed();
            if let Some(t) = &mut self.screen.timer {
                t.collect(&self.screen.device, wrote);
            }
            let s = &self.screen;
            let t4 = Instant::now();
            if let Some(p) = present {
                p.present();
            }
            let prepare = self
                .voxel
                .as_ref()
                .map_or([Duration::ZERO; 4], |v| v.prepare_times());
            let detail = DrawDetail::of(prepare, hud_parts);
            self.times = DrawTimes::of([acquired, scene, hud, submit, t4.elapsed()], detail);
            if let (Some(readback), Some(path)) = (readback, file) {
                let offscreen = snapshot.is_some();
                self.shots.submitted(&s.device, readback, path, offscreen)?;
            }
        }
        self.free_egui_textures(out.textures_delta.free);
        Ok(())
    }
}
