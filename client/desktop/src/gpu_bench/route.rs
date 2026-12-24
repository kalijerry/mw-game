//! 走一遍全部机位：传过去，等区块稳定，再对每种配置预热并采样。

use super::args::Plan;
use super::case::Case;
use super::progress::Progress;
use super::report::{Counts, Series};
use super::scenery::build;
use super::stations::{Station, ROUTE};
use super::stats::Sample;
use super::walk;
use crate::tool_world::ToolWorld;
use crate::voxel_view as view;
use glam::Vec3;
use mw_graphics::Renderer;
use mw_player::FrameInput;
use mw_scene::scene::Frame;
use std::path::Path;
use std::time::{Duration, Instant};
mod run_ops;
pub(super) use run_ops::run;

/// 换配置后先画几帧，让缓存、时域历史和显卡频率稳下来。
pub(super) const WARMUP: usize = 12;
const SETTLE_LIMIT: Duration = Duration::from_secs(300);

enum Trial {
    Measured(Vec<Sample>),
    Skipped(String),
}

struct Bench<'a> {
    world: &'a mut ToolWorld,
    gpu: &'a mut Renderer,
    base: Vec3,
    now: Option<Case>,
}

impl Bench<'_> {
    /// 移动路线按帧号走，其余机位不动。
    fn place(&mut self, s: &Station, frame: usize) {
        let (step, turn) = if s.walk {
            walk::at(frame)
        } else {
            (Vec3::ZERO, 0.)
        };
        let player = self.world.game.player_mut();
        // 连插值用的上一位置一起换掉，时间步长为零时相机才会跟过去。
        player.teleport(self.base + s.offset + step);
        player.look.yaw = s.yaw.to_radians() + turn;
        player.look.pitch = s.pitch;
    }

    /// 推进到区块生成、光照、网格都空闲。游戏时间步长为零，机位和世界不动。
    fn settle(&mut self) -> Result<(), String> {
        // 换档会重新安装远景，跨机位也可能切换高度场。等后台算完再预热。
        crate::top_effects::ready(self.gpu, &self.world.game);
        let deadline = Instant::now() + SETTLE_LIMIT;
        let mut calm = 0;
        let mut loaded = 0;
        while calm < 30 {
            if Instant::now() >= deadline {
                return Err("等区块稳定超时".to_string());
            }
            let mut out = self.world.frame(&FrameInput::default(), 0.);
            let quiet = out.meshes.is_empty();
            crate::top_effects::sync(self.gpu, &self.world.game);
            let spaces = view::upload(self.gpu, &mut self.world.game, &mut out);
            let s = self.world.game.stats();
            let busy = s.generating + s.meshing + s.lighting > 0;
            let busy = busy || crate::voxel_grid::busy();
            if !quiet || spaces || busy {
                // 稳定前还不画帧，及时提交积压的网格和体素数据。
                self.gpu.flush();
            }
            // 区块是服务端陆续发来的，个数不再变才算到齐。
            let now = self.world.game.loaded_chunks().len();
            let arriving = std::mem::replace(&mut loaded, now) != now;
            calm = if quiet && !spaces && !busy && !arriving {
                calm + 1
            } else {
                0
            };
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }

    fn arrive(&mut self, s: &Station) -> Result<(), String> {
        // 服务端那边也要到位，不然会按“走得太快”把人拉回去。
        let at = self.base + s.offset;
        // 地下的机位要先挖出站人的地方。
        if s.offset.y < 0. {
            self.world.carve(at)?;
        }
        self.world.travel(at)?;
        self.place(s, 0);
        self.settle()?;
        if let Some(what) = s.build {
            build(&mut self.world.game, self.base + s.offset, what)?;
            self.settle()?;
        }
        Ok(())
    }

    fn draw(&mut self, s: &Station, frame: usize, shot: Option<&Path>) -> Result<Sample, String> {
        self.place(s, frame);
        let mut out = self.world.frame(&FrameInput::default(), 0.);
        crate::top_effects::sync(self.gpu, &self.world.game);
        view::upload(self.gpu, &mut self.world.game, &mut out);
        let size = self.now.as_ref().map_or([1, 1], |c| c.size);
        let ctx = egui::Context::default();
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(size[0] as f32, size[1] as f32),
            )),
            ..Default::default()
        };
        let view = Frame {
            eye: out.camera.eye,
            forward: self.world.game.player().look.direction(),
            up: Vec3::Y,
            seconds: frame as f32 / 60.,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.,
            far: 0.,
        };
        let full = ctx.run_ui(raw, |_| {});
        let redraws = |gpu: &Renderer| gpu.voxel_stats().map_or(0, |v| v.shadow_redraws);
        let before = redraws(self.gpu);
        let start = Instant::now();
        self.gpu.draw(&view, &ctx, full, shot)?;
        let cpu_ms = start.elapsed().as_secs_f32() * 1000.;
        // 做完这一帧再画下一帧，读到的就是这一帧的耗时。
        self.gpu.wait_idle()?;
        Ok(Sample {
            cpu_ms,
            gpu_ms: self.gpu.gpu_ms(),
            passes: self
                .gpu
                .gpu_passes()
                .iter()
                .map(|p| (p.name, p.ms))
                .collect(),
            redrew_shadow: redraws(self.gpu) > before,
        })
    }

    fn measure(&mut self, s: &Station, case: &Case, frames: usize) -> Result<Trial, String> {
        // 换配置失败时下次整套重装。世界加载和绘制本身失败时仍然报错退出。
        let before = self.now.take();
        if let Err(why) = case.apply(self.gpu, before.as_ref()) {
            return Ok(Trial::Skipped(why));
        }
        self.now = Some(case.clone());
        if case.layered() && before.is_none_or(|b| b.tier != case.tier) {
            // 新建的体素网格分多帧写入，全局光照换细致程度也从头算，不能只等固定帧数。
            self.settle()?;
        }
        // 路线首尾相接，预热用末尾那几帧。离屏绘制会等待时域管线编译。
        for i in 0..WARMUP {
            self.draw(s, walk::FRAMES - WARMUP + i, None)?;
        }
        // 预热结束和采样每一帧后都核对实际算法，运行中途也可能回退。
        let mut samples = Vec::with_capacity(frames);
        loop {
            if let Some(note) = case.problem(self.gpu) {
                return Ok(Trial::Skipped(note));
            }
            if samples.len() == frames {
                return Ok(Trial::Measured(samples));
            }
            samples.push(self.draw(s, samples.len(), None)?);
        }
    }

    /// 数量统计会拖慢画面，所以采样之后单独画两帧取数。
    fn counts(&mut self, s: &Station, case: &Case) -> Result<Vec<Counts>, String> {
        if !self.gpu.set_gpu_counting(true) {
            return Ok(Vec::new());
        }
        self.draw(s, 0, None)?;
        self.draw(s, 1, None)?;
        let counts = if case.problem(self.gpu).is_none() {
            Counts::of(self.gpu, case)
        } else {
            Vec::new()
        };
        self.gpu.set_gpu_counting(false);
        Ok(counts)
    }
}
