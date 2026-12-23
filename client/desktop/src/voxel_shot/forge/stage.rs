//! 在出生点旁一键搭好一座巨构，再从炉心量位置拍它。熔星炉和三轴天仪共用。

use super::super::ring::Reel;
use super::super::{settle, view, SIZE};
use super::FPS;
use glam::Vec3;
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::voxel::energy::EnergyBeam;
use mw_scene::voxel::figure::Person;
use mw_stream::{LodRing, StreamConfig};
use mw_world::{BlockPos, BlockRegistry};
use std::path::Path;
use std::time::Duration;

/// 等区块、搭建和网格最多多少帧。
const PATIENCE: u32 = 60_000;

/// 拍哪一种巨构。
pub struct Site {
    pub controller: &'static str,
    /// 炉心离控制器多远。
    pub core: [i32; 3],
    /// 从炉心量，水平和向上各有多大，等这么大一片区块。
    pub reach: i32,
    pub top: i32,
    /// 炉心点着时的光，不用真的喂燃料。
    pub energy: fn([i64; 3]) -> Vec<EnergyBeam>,
    /// 成形了没有。
    pub ready: fn(&mut VoxelGame) -> bool,
}

pub struct Stage {
    pub game: VoxelGame,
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
        gpu.time_of_day = time;
        let cfg = StreamConfig {
            radius_h: 18,
            radius_v: 14,
            lod: vec![LodRing { from: 16, step: 2 }],
            ..StreamConfig::default()
        };
        let (models, problems) = crate::voxel_pack::models();
        problems.iter().for_each(|p| eprintln!("{p}"));
        let mut game = VoxelGame::open_with(&models, None, 2026, cfg)?;
        for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
            eprintln!("{line}");
        }
        view::fit_fog(&mut gpu, 18);
        settle(&mut game, &mut gpu);

        let feet = mw_player::cell_at(game.player().body.pos);
        let at = BlockPos::new(feet.x, feet.y + 1, feet.z - 8);
        let id = game.registry().lookup(site.controller);
        game.set_block(at, id.ok_or("没有这种控制器")?);
        let core = at.offset(site.core);
        let mut stage = Self {
            game,
            gpu,
            reel: Reel::new(path),
            core: Vec3::new(core.x as f32, core.y as f32, core.z as f32) + 0.5,
            site,
        };
        stage.build(at)?;
        Ok(stage)
    }

    pub fn step(&mut self, input: &FrameInput) -> bool {
        self.reel.step(&mut self.game, &mut self.gpu, input)
    }

    pub fn wait(
        &mut self,
        what: &str,
        done: impl Fn(&mut VoxelGame) -> bool,
    ) -> Result<(), String> {
        for _ in 0..PATIENCE {
            if done(&mut self.game) {
                return Ok(());
            }
            self.step(&FrameInput::default());
            std::thread::sleep(Duration::from_millis(1));
        }
        Err(format!("等不到：{what}"))
    }

    fn build(&mut self, at: BlockPos) -> Result<(), String> {
        let Site {
            core, reach, top, ..
        } = *self.site;
        let top = [-reach, reach].map(|d| at.offset([core[0] + d, core[1] + top, core[2] + d]));
        self.wait("周围区块", |g| {
            top.iter().all(|&p| g.block(p).is_some())
        })?;
        // 控制器放下后的下一帧才查得到搭建清单。
        self.step(&FrameInput::default());
        let cells = self.game.megabuild_start(at);
        if cells == 0 {
            return Err("控制器没有搭建清单".into());
        }
        eprintln!("要搭 {cells} 格");
        self.wait("搭完", |g| {
            g.megabuild_tick();
            g.megabuild_remaining() == 0
        })?;
        self.wait("成形", self.site.ready)?;
        let mut built = false;
        for _ in 0..PATIENCE {
            built |= self.step(&FrameInput::default());
            if built {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        // 网格分许多帧送完。
        for _ in 0..FPS * 6 {
            self.step(&FrameInput::default());
            std::thread::sleep(Duration::from_millis(2));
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
            seen: people
                .iter()
                .enumerate()
                .map(|(i, &(feet, yaw))| Person::standing(i as u64, core + feet, yaw))
                .collect(),
            unseen: None,
        };
        let mut cast = crate::moving::Cast::default();
        cast.show(&mut self.gpu, &self.game, &standing, 0., Vec::new());
        let way = (to - from).normalize();
        let view = [core + from, way, up];
        self.reel.shoot(&mut self.game, &mut self.gpu, view, &[])
    }
}
