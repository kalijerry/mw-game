//! 原后端与可选后端走相同的录制、姿态、分辨率和转头路径，解码与读盘不计入绘制。
use super::{offline::argument, Native, RenderHost, WindowDraw};
use crate::render_host::{SceneSink, WgpuHost};
use glam::{DVec3, Vec3};
use mw_graphics::{voxel::pack::Tier, BackendPreference, Renderer, UpscaleMethod, WindowRenderer};
use mw_scene::{
    delivery::{
        materials::TileSet,
        tape::{self, Entry},
    },
    voxel::ChunkMesh,
};
use std::{
    env,
    ffi::OsString,
    fs::File,
    io::{BufWriter, Write},
    path::Path,
    time::{Duration, Instant},
};

mod runs;

pub(super) trait Replay: RenderHost {
    fn materials(&mut self, id: u64, tiles: &TileSet) -> Result<(), String>;
    fn viewport(&mut self, size: [u32; 2]);
    fn finish_gpu(&mut self) -> Result<(), String>;
    fn memory(&self) -> Option<u64>;
    fn timing(&mut self) -> Option<f32>;
    fn dynamic(&mut self, eye: DVec3, meshes: Vec<ChunkMesh>) -> Result<(), String>;
}
impl Replay for Native {
    fn materials(&mut self, id: u64, tiles: &TileSet) -> Result<(), String> {
        self.set_world_tiles(id, tiles.clone())
    }
    fn viewport(&mut self, size: [u32; 2]) {
        self.resize([size[0] * self.eyes, size[1]]);
    }
    fn finish_gpu(&mut self) -> Result<(), String> {
        self.wait_frame()
    }
    fn memory(&self) -> Option<u64> {
        Some(self.reply.gpu_bytes)
    }
    fn timing(&mut self) -> Option<f32> {
        self.gpu_ms()
    }
    fn dynamic(&mut self, _: DVec3, meshes: Vec<ChunkMesh>) -> Result<(), String> {
        self.draws.dynamic = meshes;
        Ok(())
    }
}
impl Replay for WgpuHost {
    fn materials(&mut self, id: u64, tiles: &TileSet) -> Result<(), String> {
        let pack = crate::fast_raster::pack(Tier::Baseline);
        let built = self.0.voxel_builder().build(tiles, &pack)?.from_source(id);
        self.0.install_voxels(built)?;
        Ok(())
    }
    fn viewport(&mut self, size: [u32; 2]) {
        if self.render_size().0 != size {
            self.resize(size);
            self.0.keep_offscreen_target();
        }
    }
    fn finish_gpu(&mut self) -> Result<(), String> {
        self.0.wait_idle()
    }
    fn memory(&self) -> Option<u64> {
        self.0.gpu_memory().map(|m| m.used)
    }
    fn timing(&mut self) -> Option<f32> {
        self.0.take_gpu_timings().map(|t| t.0)
    }
    fn dynamic(&mut self, eye: DVec3, meshes: Vec<ChunkMesh>) -> Result<(), String> {
        self.origin(eye);
        let (v, dev) = self.0.voxels().ok_or("录制缺少材质")?;
        v.set_dynamic(dev, &meshes);
        Ok(())
    }
}

pub(crate) fn original(args: &[OsString], mode: BackendPreference) -> Result<(), String> {
    let input = argument(args, "--scene-replay")?.ok_or("缺少录制")?;
    let shot = argument(args, "--snapshot")?;
    let mut gpu = Renderer::offscreen_with_preference([1600, 1000], false, mode)?;
    // 无截图的基准帧仍须有真实绘制目标，尺寸变更后要重新分配。
    gpu.keep_offscreen_target();
    let mut host = WgpuHost::new(WindowRenderer::new(gpu), true, UpscaleMethod::General);
    eprintln!(
        "原后端回放，{}，{}",
        host.gpu_info().backend,
        host.gpu_info().name
    );
    play(&mut host, &egui::Context::default(), input, shot)?;
    if let Some(path) = shot {
        let start = Instant::now();
        loop {
            if let Some((_, r)) = host.take_shots().pop() {
                return r;
            }
            if path.is_file() {
                break;
            }
            if start.elapsed() > Duration::from_secs(15) {
                return Err("原后端截图超时".into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    Ok(())
}

struct Timing {
    sync: bool,
    apply: f64,
    out: Option<BufWriter<File>>,
}
impl Timing {
    fn new() -> Result<Self, String> {
        let out = if let Some(path) = env::var_os("MW_REPLAY_METRICS") {
            let mut w = BufWriter::new(File::create_new(path).map_err(|e| e.to_string())?);
            writeln!(
                w,
                "world,frame,width,height,apply_ms,draw_ms,gpu_ms,wait_ms,device_bytes"
            )
            .map_err(|e| e.to_string())?;
            Some(w)
        } else {
            None
        };
        Ok(Self {
            sync: env::var("MW_REPLAY_SYNC").as_deref() == Ok("1"),
            apply: 0.,
            out,
        })
    }
    fn measure(
        &mut self,
        host: &mut dyn Replay,
        ctx: &egui::Context,
        draw: &tape::Draw,
        shot: Option<&Path>,
    ) -> Result<(), String> {
        let t = Instant::now();
        recorded(host, ctx, draw, shot)?;
        let draw_ms = t.elapsed().as_secs_f64() * 1000.;
        if let Some(w) = &mut self.out {
            let [width, height] = draw.moment.view.size;
            let m = &draw.moment;
            // 同步计时单独执行，等待和显存采样不混入 CPU 录制时间。
            let start = Instant::now();
            let wait = if self.sync {
                host.finish_gpu()?;
                start.elapsed().as_secs_f64() * 1000.
            } else {
                0.
            };
            let memory = if self.sync && m.frame % 16 == 1 {
                host.memory().unwrap_or(0)
            } else {
                0
            };
            let gpu = host.timing().unwrap_or(-1.);
            writeln!(
                w,
                "{},{},{width},{height},{},{draw_ms},{gpu},{wait},{memory}",
                m.resources.world, m.frame, self.apply
            )
            .map_err(|e| e.to_string())?;
        }
        self.apply = 0.;
        Ok(())
    }
}

// 录制里只有姿态，没有在线装扮和生物资源表。用场景包的基础形状重建实例。
fn recorded(
    host: &mut dyn Replay,
    ctx: &egui::Context,
    draw: &tape::Draw,
    shot: Option<&Path>,
) -> Result<(), String> {
    use mw_scene::voxel::actor_mesh::{actor_meshes, ActorDraw};
    let actors: Vec<_> = draw
        .actors
        .iter()
        .cloned()
        .map(|actor| ActorDraw {
            actor,
            tile: 0,
            eye_tile: 0,
            skin: None,
            creature: None,
            arrow: None,
            tip: Default::default(),
            anim: Default::default(),
            block_light: 0,
            sky_light: 255,
            hurt: 0.,
        })
        .collect();
    host.dynamic(
        draw.moment.view.eye.into(),
        actor_meshes(&actors, draw.moment.frame),
    )?;
    draw.picture(|p| {
        host.submit_picture(
            &p,
            WindowDraw {
                ctx,
                full: egui::FullOutput {
                    pixels_per_point: 1.,
                    ..Default::default()
                },
                shot,
                targets: None,
            },
        )
    })
}

pub(super) fn play(
    host: &mut dyn Replay,
    ctx: &egui::Context,
    input: &Path,
    shot: Option<&Path>,
) -> Result<(), String> {
    // 让两个后端都先建好字体图集，空界面也能走完整的绘制流程。
    let initial = ctx.run_ui(Default::default(), |_| {});
    host.apply_egui_textures(initial.textures_delta);
    let mut last = None;
    let mut timer = Timing::new()?;
    let mut eye = DVec3::ZERO;
    runs::read(input, |entry| match entry {
        Entry::Materials(id, set) => host.materials(id, set),
        Entry::Resources(batch) => {
            let t = Instant::now();
            if host.apply_resources(eye, batch) {
                timer.apply += t.elapsed().as_secs_f64() * 1000.;
                Ok(())
            } else {
                Err("录制资源序列错误".into())
            }
        }
        Entry::Frame(draw) => {
            let size = draw.moment.view.size;
            eye = draw.moment.view.eye.into();
            host.viewport(size);
            last = Some(draw.clone());
            timer.measure(host, ctx, draw, None)
        }
    })?;
    let mut draw = last.ok_or("录制不含画面")?;
    let turns = env::var("MW_NATIVE_TURNS")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    let steps = turns.max(u32::from(shot.is_some()));
    let at = Vec3::from(draw.moment.view.forward);
    for i in 1..=steps {
        let m = &mut draw.moment;
        m.frame = m.frame.checked_add(1).ok_or("录制帧号溢出")?;
        m.previous = Some(m.view);
        m.view.forward =
            (glam::Quat::from_rotation_y(std::f32::consts::TAU * i as f32 / steps as f32) * at)
                .to_array();
        timer.measure(host, ctx, &draw, shot.filter(|_| i == steps))?;
    }
    Ok(())
}
