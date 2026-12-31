//! 单帧截图用的世界：进程内服务端（停住不走拍），布景直接改画面这边。

mod land;

use super::{figures, hand, spots::Spot, SIZE};
use crate::tool_world::ToolWorld;
use crate::voxel_view as view;
use glam::Vec3;
use land::land;
use mw_graphics::Renderer;
use mw_play::{FrameOutput, VoxelGame};
use mw_player::FrameInput;
use mw_scene::scene::Frame;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use std::{env, path::Path};

pub(super) struct Stage {
    pub(super) world: ToolWorld,
}

impl Stage {
    pub(super) fn open(models: &Models, seed: i64, view: StreamConfig) -> Result<Self, String> {
        ToolWorld::create(models, seed, view).map(|world| Self { world })
    }

    /// 打开 `dir` 里的存档。服务端开的是副本，原存档不动。
    pub(super) fn open_saved(
        models: &Models,
        dir: &Path,
        view: StreamConfig,
    ) -> Result<Self, String> {
        ToolWorld::open_copy(models, dir, view).map(|world| Self { world })
    }

    /// 飞到镜头眼睛在 `eye` 的地方，区块以那里为中心收。
    pub(super) fn hover(&mut self, eye: Vec3) -> Result<(), String> {
        // 脚放在机位点上；镜头另按机位算。
        self.world.command("/gamemode creative")?;
        self.world.travel(eye)?;
        let player = self.world.game.player_mut();
        player.body.can_fly = true;
        player.body.flying = true;
        player.teleport(eye);
        Ok(())
    }

    /// 已经到手的区块个数。
    pub(super) fn arrived(&mut self) -> usize {
        self.world.game.loaded_chunks().len()
    }

    pub(super) fn game(&mut self) -> &mut VoxelGame {
        &mut self.world.game
    }

    pub(super) fn frame(&mut self, dt: f32) -> FrameOutput {
        self.world.frame(&FrameInput::default(), dt)
    }

    /// 站到机位上。停住的服务端不认下落，要等脚下的区块到了，找出地面直接传过去。
    pub(super) fn stand(&mut self, gpu: &mut Renderer, spot: &Spot) -> Result<(), String> {
        let mut at = Vec3::new(spot.x, spot.y, spot.z);
        at.y = land(&mut self.world, gpu, at)?;
        let player = self.game().player_mut();
        player.teleport(at);
        player.look.yaw = spot.yaw.to_radians();
        player.look.pitch = spot.pitch;
        Ok(())
    }

    /// 拨时刻和天气。远端画面不能自己改，要服务端下发。
    pub(super) fn sky(&mut self, hours: f32, weather: &str) -> Result<(), String> {
        self.clock(hours)?;
        self.world.command(&format!("/weather {weather}"))?;
        // 天气随服务端的通知到画面这边，回执不代表已经到了。
        let id = format!("base:{weather}");
        self.world
            .wait("weather", |w| w.game.environment_view().weather == id)
    }

    /// 只拨时刻。
    pub(super) fn clock(&mut self, hours: f32) -> Result<(), String> {
        let hours = hours.rem_euclid(24.);
        self.world.command(&format!("/time set {hours}"))?;
        // 和天气一样，时刻随通知到画面这边。
        self.world.wait("time", |w| {
            let view = w.game.environment_view();
            let now = view.phase_ms as f64 / view.day_length_ms as f64 * 24.;
            (now - f64::from(hours)).abs() < 0.05
        })
    }

    /// 推进到流水线空闲并且玩家站稳。
    pub(super) fn settle(&mut self, gpu: &mut Renderer) {
        let world = &mut self.world;
        super::until_calm(|| {
            let out = world.frame(&FrameInput::default(), 1. / 60.);
            super::upload_idle(&mut world.game, gpu, out)
        });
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
        let cubes = crate::factory_cubes::factory_cubes(game);
        let frame = Frame {
            eye: out.camera.eye + glam::DVec3::Y * lift.unwrap_or(0.),
            forward: game.player().look.direction(),
            up: Vec3::Y,
            seconds: env::var("MW_SECONDS").map_or(0., |s| s.parse().unwrap_or(0.)),
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &cubes,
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
        let mut actors = out.actors.clone();
        if env::var("MW_DEMO").as_deref() == Ok("glow") {
            actors.extend(super::glow::stage(game, &mut moving));
        }
        moving.draw(gpu, game, &actors, &frame);
        if env::var("MW_DEMO").as_deref() == Ok("mobs") {
            super::mobs::show(gpu, game, None, 1)?;
            if let Some(dir) = env::var_os("MW_MOB_FILM") {
                return super::mobs::film(gpu, game, Path::new(&dir), |gpu, file| {
                    let empty = ctx.run_ui(Default::default(), |_| {});
                    gpu.draw(&frame, &ctx, empty, Some(file))
                });
            }
        }
        if env::var("MW_DEMO").as_deref() == Ok("figures") {
            figures::lineup(gpu, game);
        } else if env::var("MW_DEMO").as_deref() == Ok("wardrobe") {
            figures::wardrobe(gpu, game, frame.seconds);
        }
        let full = ctx.run_ui(raw, |ui| {
            mw_graphics::players::draw_names(ui.ctx(), &frame, &names)
        });
        let outfit = moving.hand_outfit(game);
        if let Some(dir) = env::var_os("MW_HAND_FILM") {
            return hand::film(gpu, game, &frame, outfit, Path::new(&dir), |gpu, file| {
                let empty = ctx.run_ui(Default::default(), |_| {});
                gpu.draw(&frame, &ctx, empty, Some(file))
            });
        }
        hand::still(gpu, game, &frame, outfit)?;
        gpu.draw(&frame, &ctx, full, Some(path))
    }
}
