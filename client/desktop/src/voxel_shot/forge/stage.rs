//! 在本进程的服务端里放下控制器、让工程队搭好一座巨构，再从炉心量位置拍它。熔星炉和三轴天仪共用。

use super::super::ring::Reel;
use super::super::{until_calm, upload_idle, view, SIZE};
use super::FPS;
use crate::tool_world::ToolWorld;
use glam::Vec3;
use mw_crew::Order;
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_player::FrameInput;
use mw_scene::voxel::energy::EnergyBeam;
use mw_scene::voxel::figure::Person;
use mw_stream::{LodRing, StreamConfig};
use mw_world::{BlockPos, Coord};
use std::path::Path;

/// 等搭建和网格最多多少帧（按实际时间走，一秒 60 帧）。
const PATIENCE: u32 = 36_000;

/// 拍哪一种巨构。
pub struct Site {
    pub controller: &'static str,
    /// 炉心离控制器多远。
    pub core: [i32; 3],
    /// 拍远景时人悬在炉心南边这么远，让整座的区块都到手。
    pub stand_off: f32,
    /// 炉心点着时的光，不用真的喂燃料。
    pub energy: fn([i64; 3]) -> Vec<EnergyBeam>,
    /// 成形后会不会带一座大环。
    pub ring: bool,
}

pub struct Stage {
    pub world: ToolWorld,
    pub gpu: Renderer,
    pub reel: Reel,
    /// 炉心正中。
    pub core: Vec3,
    site: &'static Site,
}

impl Stage {
    /// 开一局、搭好、等网格送完。
    pub fn open(
        path: &Path,
        compat: bool,
        tier: Tier,
        time: f32,
        site: &'static Site,
    ) -> Result<Self, String> {
        let mut gpu = Renderer::offscreen(SIZE, compat)?;
        gpu.set_glow(std::env::var_os("MW_GLOW").is_some())?;
        crate::air::apply(&mut gpu);
        gpu.time_of_day = time;
        let cfg = StreamConfig {
            radius_h: 18,
            radius_v: 8,
            lod: vec![LodRing { from: 16, step: 2 }],
            ..StreamConfig::default()
        };
        let (models, problems) = crate::voxel_pack::models();
        problems.iter().for_each(|p| eprintln!("{p}"));
        let mut world = ToolWorld::create(&models, 2026, cfg)?;
        let game = &world.game;
        for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
            eprintln!("{line}");
        }
        view::fit_fog(&mut gpu, 18);
        world.command("/gamemode creative")?;

        let feet = mw_player::cell_at(world.game.player().body.pos);
        let at = BlockPos::new(feet.x, feet.y + 1, feet.z - 8);
        let core = at.offset(site.core);
        let mut stage = Self {
            world,
            gpu,
            reel: Reel::new(path),
            core: Vec3::new(core.x as f32, core.y as f32, core.z as f32) + 0.5,
            site,
        };
        stage.calm();
        stage.build(at)?;
        Ok(stage)
    }

    fn calm(&mut self) {
        let (world, gpu) = (&mut self.world, &mut self.gpu);
        until_calm(|| {
            let out = world.frame(&FrameInput::default(), 1. / 60.);
            upload_idle(&mut world.game, gpu, out)
        });
    }

    /// 世界走一帧并收下网格，返回大环有没有送来网格。
    pub fn step(&mut self, input: &FrameInput) -> Result<bool, String> {
        let mut out = self.world.live_frame(input, 1.0 / FPS as f32)?;
        self.reel.tick();
        Ok(view::upload(&mut self.gpu, &mut self.world.game, &mut out))
    }

    /// 世界走一帧，用玩家的镜头拍下来。
    pub fn take(&mut self, input: &FrameInput) -> Result<(), String> {
        let mut out = self.world.live_frame(input, 1.0 / FPS as f32)?;
        self.reel.tick();
        view::upload(&mut self.gpu, &mut self.world.game, &mut out);
        self.reel.picture(&mut self.world.game, &mut self.gpu, &out)
    }

    pub fn wait(
        &mut self,
        what: &str,
        done: impl Fn(&mut ToolWorld) -> bool,
    ) -> Result<(), String> {
        for _ in 0..PATIENCE {
            if done(&mut self.world) {
                return Ok(());
            }
            self.step(&FrameInput::default())?;
        }
        Err(format!("等不到：{what}"))
    }

    fn build(&mut self, at: BlockPos) -> Result<(), String> {
        let cell: [Coord; 3] = [at.x, at.y, at.z];
        let controller = self.site.controller;
        self.world.stage(move |scene| {
            if let Err(e) = scene.put(cell, controller).and_then(|()| scene.land()) {
                eprintln!("{e:#}");
            }
        })?;
        self.wait("控制器", |w| w.game.block(at).is_some())?;
        // 开工要人在控制器跟前；开工以后让开，免得挡住要铺的格子。
        let near = Vec3::new(at.x as f32 + 3.5, at.y as f32, at.z as f32 + 2.5);
        self.world.travel(near)?;
        self.calm();
        if !self.world.game.request_crew(cell, Order::Build) {
            return Err("开工的命令发不出去".into());
        }
        self.wait("开工", |w| !w.told().is_empty())?;
        eprintln!("{}", self.world.told().join("；"));
        self.world.travel(near + Vec3::new(-8., 0., 30.))?;
        self.wait("搭完", |w| w.told().iter().any(|t| t == "搭建完成"))?;
        if self.site.ring {
            self.wait("成形后出现环", |w| w.game.ring_landing().is_some())?;
        }
        // 人悬到炉心南边，整座的区块都在视距里。
        let eye = self.core + Vec3::Z * self.site.stand_off;
        self.world.travel(eye)?;
        let player = self.world.game.player_mut();
        (player.body.can_fly, player.body.flying) = (true, true);
        player.teleport(eye);
        self.calm();
        // 大环的网格分许多帧送完。
        for _ in 0..FPS * 6 {
            self.step(&FrameInput::default())?;
        }
        self.light();
        Ok(())
    }

    pub fn light(&mut self) {
        let core = mw_player::cell_at(self.core.as_dvec3()).to_array();
        if let Some((voxels, _)) = self.gpu.voxels() {
            voxels.set_energy(&(self.site.energy)(core.map(i64::from)));
        }
    }

    /// 从 `from` 看 `to`，都从炉心量起。
    pub fn look(
        &mut self,
        from: Vec3,
        to: Vec3,
        up: Vec3,
        people: &[(Vec3, f32)],
    ) -> Result<(), String> {
        self.light();
        let core = self.core;
        let standing = crate::moving::People {
            holding: Default::default(),
            off_holding: Default::default(),
            seen: people
                .iter()
                .enumerate()
                .map(|(i, &(feet, yaw))| Person::standing(i as u64, core + feet, yaw))
                .collect(),
            unseen: None,
            outfits: Default::default(),
        };
        let mut cast = crate::moving::Cast::default();
        cast.show(&mut self.gpu, &self.world.game, &standing, 0., Vec::new());
        let way = (to - from).normalize();
        let view = [core + from, way, up];
        self.reel
            .shoot(&mut self.world.game, &mut self.gpu, view, &[])
    }
}
