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
        crate::top_effects::ready(self.gpu, &mut self.world.game);
        let deadline = Instant::now() + SETTLE_LIMIT;
        let mut calm = 0;
        let mut loaded = 0;
        while calm < 30 {
            if Instant::now() >= deadline {
                return Err("等区块稳定超时".to_string());
            }
            let mut out = self.world.frame(&FrameInput::default(), 0.);
            let quiet = out.meshes.is_empty();
            crate::top_effects::sync(self.gpu, &mut self.world.game);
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
        // 地下的机位要先在服务端挖出站人的两格，不然不让传过去。
        if s.offset.y < 0. {
            let cell = mw_player::cell_at(at.as_dvec3());
            for dy in 0..2 {
                let (x, y, z) = (cell.x, cell.y + dy, cell.z);
                self.world
                    .command(&format!("/setblock {x} {y} {z} base:air"))?;
            }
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
        crate::top_effects::sync(self.gpu, &mut self.world.game);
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

/// 返回各机位各配置的数据，和要写进报告的说明。
pub(super) fn run(
    world: &mut ToolWorld,
    gpu: &mut Renderer,
    plan: &Plan,
    dir: &Path,
) -> Result<(Vec<Series>, Vec<String>), String> {
    let stations: Vec<&Station> = ROUTE
        .iter()
        .filter(|s| plan.only.is_empty() || plan.only.iter().any(|k| k == s.key))
        .collect();
    if stations.is_empty() {
        let known: Vec<_> = ROUTE.iter().map(|s| s.key).collect();
        return Err(format!("没有这个机位，可选：{}", known.join("、")));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("建立目录失败：{e}"))?;
    gpu.time_of_day = 0.45;
    let mut bench = Bench {
        world,
        gpu,
        base: Vec3::ZERO,
        now: None,
    };
    // 飞行状态下服务端不管悬空的机位。
    bench.world.command("/gamemode creative")?;
    // 先在出生点落稳，再以落脚点为基准摆机位。
    bench.settle()?;
    bench.base = bench.world.game.player().body.pos.as_vec3();
    let mut series: Vec<Series> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut progress = Progress::new(plan, &stations);
    // 这台机器上开不起来的配置（多半是显存不够最高档），记一笔后跳过，其余照测。
    let mut unusable: Vec<String> = Vec::new();
    for round in 0..plan.rounds {
        for &s in &stations {
            bench.arrive(s)?;
            for case in &plan.cases {
                // 单项开关只比静止画面，移动路线留给完整配置。
                if s.walk && case.off.is_some() {
                    continue;
                }
                let frames = if s.walk { walk::FRAMES } else { plan.samples };
                if unusable.contains(&case.key()) {
                    progress.advance(frames);
                    continue;
                }
                let trial = bench.measure(s, case, frames)?;
                progress.advance(frames);
                let samples = match trial {
                    Trial::Measured(samples) => samples,
                    Trial::Skipped(why) => {
                        notes.push(format!("配置 {} 已跳过：{why}", case.key()));
                        unusable.push(case.key());
                        // 中途失败也不留半套机位或不足计划遍数的成绩。
                        series.retain(|x| x.case != *case);
                        continue;
                    }
                };
                if round > 0 {
                    let found = series
                        .iter_mut()
                        .find(|x| x.station == s.key && x.case == *case);
                    if let Some(x) = found {
                        x.rounds.push(samples);
                    }
                    continue;
                }
                let stats = bench.gpu.voxel_stats().unwrap_or_default();
                let samples_per_pixel = bench.gpu.samples();
                let counts = bench.counts(s, case)?;
                series.push(Series {
                    station: s.key,
                    title: s.title,
                    case: case.clone(),
                    drawn_chunks: stats.drawn_chunks,
                    draw_calls: stats.draw_calls,
                    samples_per_pixel,
                    counts,
                    memory: bench.gpu.gpu_memory().unwrap_or_default(),
                    pages: bench.gpu.chunk_pages().unwrap_or_default(),
                    rounds: vec![samples],
                });
            }
            if round == 0
                && bench
                    .now
                    .as_ref()
                    .is_some_and(|c| !unusable.contains(&c.key()) && c.problem(bench.gpu).is_none())
            {
                // 采样之后再截图，读回画面的开销不进数字。
                let shot = dir.join(format!("{}.png", s.key));
                bench.draw(s, 0, Some(&shot))?;
            }
            eprintln!("第 {}/{} 遍，机位 {} 完成", round + 1, plan.rounds, s.title);
        }
    }
    if series
        .iter()
        .any(|s| s.case.layered() && s.rounds.iter().flatten().any(|f| f.passes.is_empty()))
    {
        notes.push("缺少分段计时，无法逐帧核对高档和最高档的全局光照和远景通道。".into());
    }
    Ok((series, notes))
}
