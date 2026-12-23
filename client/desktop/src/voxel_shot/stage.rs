//! 单帧截图用的世界：默认是进程内服务端（停住不走拍），布景直接改画面这边；
//! 要世界自己往下走的布景仍开旧单机。

use super::{figures, hand, spots::Spot, SIZE};
use crate::tool_world::ToolWorld;
use crate::voxel_view as view;
use glam::Vec3;
use mw_graphics::Renderer;
use mw_play::{FrameOutput, VoxelGame};
use mw_player::FrameInput;
use mw_scene::scene::Frame;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{coord, BlockPos, BlockRegistry};
use std::{
    env,
    path::Path,
    time::{Duration, Instant},
};

/// 玩家身体宽度的一半。
const HALF_WIDTH: f32 = 0.3;
/// 最高从这里往下找地面。
const LOOK_FIRST: f32 = 150.;
/// 一次往下看多高，也是找不到时往下挪的距离。
const LOOK_STEP: f32 = 56.;
/// 区块个数连续这么多帧不变才算收齐。
const ARRIVED: u32 = 60;

/// 把人送到 `from` 正下方的地面上，返回脚的高度。一次只能看到上下几个区块，
/// 没找到地面就往下挪一段再找。
fn land(world: &mut ToolWorld, gpu: &mut Renderer, from: Vec3) -> Result<f32, String> {
    let mut height = from.y.min(LOOK_FIRST);
    let ground = loop {
        let high = from.with_y(height);
        world.travel(high)?;
        arrive(world, gpu, high)?;
        let top = height as i32 + if height < from.y { LOOK_STEP as i32 } else { 0 };
        let found = stand_height(&world.game, high, top, height as i32 - LOOK_STEP as i32);
        if let Some(y) = found {
            break y;
        }
        height -= LOOK_STEP;
        if height < -LOOK_STEP {
            return Err("机位下面没有地面".into());
        }
    };
    let feet = from.with_y(ground as f32 + 1.);
    world.travel(feet)?;
    Ok(feet.y)
}

/// 身体压着的几列里最高的实心格：人跨在格线上时停在高的那一边。
fn stand_height(game: &VoxelGame, at: Vec3, top: i32, bottom: i32) -> Option<i32> {
    let solid = |x: f32, y: i32, z: f32| {
        let cell = mw_player::cell_at(Vec3::new(x, at.y, z).as_dvec3());
        let id = game.block(BlockPos::new(cell.x, coord(y), cell.z));
        id.is_some_and(|id| game.registry().is_solid(id))
    };
    let edges = |v: f32| [v - HALF_WIDTH, v + HALF_WIDTH];
    (bottom..=top).rev().find(|&y| {
        edges(at.x)
            .iter()
            .any(|&x| edges(at.z).iter().any(|&z| solid(x, y, z)))
    })
}

/// 人停在 `at`，等周围的区块收齐。
fn arrive(world: &mut ToolWorld, gpu: &mut Renderer, at: Vec3) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(120);
    let (mut calm, mut loaded) = (0, 0);
    while calm < ARRIVED {
        if Instant::now() >= deadline {
            return Err("机位的区块迟迟没有到".into());
        }
        world.game.player_mut().teleport(at);
        // 等待时出的网格照样交给显卡，丢了就缺区块。
        let mut out = world.frame(&FrameInput::default(), 0.);
        view::upload(gpu, &mut world.game, &mut out);
        let now = world.game.loaded_chunks().len();
        calm = if std::mem::replace(&mut loaded, now) == now && now > 0 {
            calm + 1
        } else {
            0
        };
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

/// 靠推进才看得出东西的布景：掉落、流水、开工的机器和厂房。
pub(super) fn needs_ticks(demo: &str) -> bool {
    let running = [
        "1",
        "drops",
        "stream",
        "bend",
        "tank",
        "circuit",
        "halls",
        "assembly",
        "plate_line",
        "steelworks",
        "early",
        "machines",
    ];
    running.contains(&demo)
}

pub(super) enum Stage {
    Hosted(Box<ToolWorld>),
    Local(Box<VoxelGame>),
}

impl Stage {
    pub(super) fn open(
        models: &Models,
        seed: i64,
        view: StreamConfig,
        live: bool,
    ) -> Result<Self, String> {
        Ok(if live {
            Self::Local(Box::new(VoxelGame::open_with(models, None, seed, view)?))
        } else {
            Self::Hosted(Box::new(ToolWorld::create(models, seed, view)?))
        })
    }

    /// 打开 `dir` 里的存档。停住的服务端开的是副本，原存档不动。
    pub(super) fn open_saved(
        models: &Models,
        dir: &Path,
        view: StreamConfig,
        live: bool,
    ) -> Result<Self, String> {
        Ok(if live {
            Self::Local(Box::new(VoxelGame::open_with(
                models,
                Some(dir.to_path_buf()),
                1,
                view,
            )?))
        } else {
            Self::Hosted(Box::new(ToolWorld::open_copy(models, dir, view)?))
        })
    }

    /// 飞到镜头眼睛在 `eye` 的地方，区块以那里为中心收。
    pub(super) fn hover(&mut self, eye: Vec3) -> Result<(), String> {
        if let Self::Hosted(w) = self {
            // 和旧单机一样，脚放在机位点上；镜头另按机位算。
            w.command("/gamemode creative")?;
            w.travel(eye)?;
            let player = w.game.player_mut();
            player.body.can_fly = true;
            player.body.flying = true;
            player.teleport(eye);
            return Ok(());
        }
        let game = self.game();
        game.allow_flight(true);
        game.set_flying(true);
        game.teleport(eye);
        Ok(())
    }

    /// 已经到手的区块个数；旧单机不靠网络，总是 0。
    pub(super) fn arrived(&mut self) -> usize {
        match self {
            Self::Hosted(w) => w.game.loaded_chunks().len(),
            Self::Local(_) => 0,
        }
    }

    pub(super) fn game(&mut self) -> &mut VoxelGame {
        match self {
            Self::Hosted(w) => &mut w.game,
            Self::Local(g) => g,
        }
    }

    pub(super) fn frame(&mut self, dt: f32) -> FrameOutput {
        let input = FrameInput::default();
        match self {
            Self::Hosted(w) => w.frame(&input, dt),
            Self::Local(g) => g.frame(&input, dt),
        }
    }

    /// 站到机位上。旧单机从 `spot.y` 高处落下；停住的服务端不认下落，
    /// 要等脚下的区块到了，找出地面直接传过去。
    pub(super) fn stand(&mut self, gpu: &mut Renderer, spot: &Spot) -> Result<(), String> {
        let mut at = Vec3::new(spot.x, spot.y, spot.z);
        if let Self::Hosted(w) = self {
            at.y = land(w, gpu, at)?;
        }
        let player = self.game().player_mut();
        player.teleport(at);
        player.look.yaw = spot.yaw.to_radians();
        player.look.pitch = spot.pitch;
        Ok(())
    }

    /// 拨时刻和天气。远端画面不能自己改，要服务端下发。
    pub(super) fn sky(&mut self, hours: f32, weather: &str) -> Result<(), String> {
        match self {
            Self::Local(g) => {
                g.set_time_hours(hours);
                g.set_weather(weather).map(drop)
            }
            Self::Hosted(w) => {
                let hours = hours.rem_euclid(24.);
                w.command(&format!("/time set {hours}"))?;
                // 和天气一样，时刻随通知到画面这边。
                w.wait("time", |w| {
                    let view = w.game.environment_view();
                    let now = view.phase_ms as f64 / view.day_length_ms as f64 * 24.;
                    (now - f64::from(hours)).abs() < 0.05
                })?;
                w.command(&format!("/weather {weather}"))?;
                // 天气随服务端的通知到画面这边，回执不代表已经到了。
                let id = format!("base:{weather}");
                w.wait("weather", |w| w.game.environment_view().weather == id)
            }
        }
    }

    /// 推进到流水线空闲并且玩家站稳。
    pub(super) fn settle(&mut self, gpu: &mut Renderer) {
        match self {
            Self::Local(game) => super::settle(game, gpu),
            Self::Hosted(world) => super::until_calm(|| {
                let out = world.frame(&FrameInput::default(), 1. / 60.);
                super::upload_idle(&mut world.game, gpu, out)
            }),
        }
    }

    pub(super) fn capture(
        &mut self,
        gpu: &mut Renderer,
        time: f32,
        path: &Path,
    ) -> Result<(), String> {
        if let Ok(weather) = env::var("MW_WEATHER") {
            self.sky(time * 24., &weather)?;
        }
        let out = self.frame(0.);
        let game = self.game();
        gpu.time_of_day = time;
        if env::var_os("MW_WEATHER").is_some() {
            view::WeatherView::default().update(gpu, game, out.camera.eye, 0.);
        }
        crate::top_effects::ready(gpu, game);
        let lift = env::var("MW_LIFT").ok().and_then(|v| v.parse().ok());
        let ctx = egui::Context::default();
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(SIZE[0] as f32, SIZE[1] as f32),
            )),
            ..Default::default()
        };
        let frame = Frame {
            eye: out.camera.eye + glam::DVec3::Y * lift.unwrap_or(0.),
            forward: game.player().look.direction(),
            up: Vec3::Y,
            seconds: env::var("MW_SECONDS").map_or(0., |s| s.parse().unwrap_or(0.)),
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.,
            far: 0.,
        };
        view::set_submerged(gpu, game, frame.eye);
        // MW_DEMO=players 复用联机绘制入口，便于无窗口验证身体方向、头部俯仰与姓名位置。
        let (mut moving, mut names) = (crate::moving::Moving::default(), Vec::new());
        if env::var("MW_DEMO").as_deref() == Ok("players") {
            (moving.people.seen, names) = figures::pair(game, frame.forward);
        }
        moving.people.unseen = Some(game.own_person(false));
        moving.draw(gpu, game, &out.actors, &frame);
        if env::var("MW_DEMO").as_deref() == Ok("figures") {
            figures::lineup(gpu, game);
        }
        let full = ctx.run_ui(raw, |ui| {
            mw_graphics::players::draw_names(ui.ctx(), &frame, &names)
        });
        if let Some(dir) = env::var_os("MW_HAND_FILM") {
            return hand::film(gpu, game, &frame, Path::new(&dir), |gpu, file| {
                let empty = ctx.run_ui(Default::default(), |_| {});
                gpu.draw(&frame, &ctx, empty, Some(file))
            });
        }
        hand::still(gpu, game, &frame)?;
        gpu.draw(&frame, &ctx, full, Some(path))
    }
}
