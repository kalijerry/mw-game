//! 用游戏自己的世界生成、材质和天气录超分训练序列。验收景观走另一条入口，这里不读任何存档。
//! 每处机位在本地服务上开一个停住的新世界，布景直接改画面这边。
//!
//! `MW_DATASET=目录` 开启，`MW_SEED` 定世界、机位、时刻和天气，`MW_DATASET_SPOTS` 是一个世界里拍几处，
//! `MW_SIZE` 是输出画幅，`MW_STEPS` 是每段帧数。

use super::{demos, running, stage::Stage, view, yard};
use glam::Vec3;
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_lab_reconstruction::{export_world, Settings, WorldClip};
use mw_play::VoxelGame;
use mw_scene::scene::Frame;
use mw_stream::StreamConfig;
use std::cell::RefCell;
use std::path::Path;
mod run_ops;
pub use run_ops::run;

/// 视距（区块）。
const RADIUS: i32 = 7;
/// 机位离出生点最远多少格。每处换一个世界，不用跑远。
const SPREAD: f32 = 200.;
/// 每处搭不搭样板。空名是只看地形。
const STAGES: [&str; 10] = [
    "land", "land", "land", "yard", "blocks", "glass", "surfaces", "machines", "lights", "water",
];

/// 只为可复现，不求统计质量。
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut n = self.0;
        n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((n ^ (n >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next()
    }

    fn pick<T: Copy>(&mut self, all: &[T]) -> T {
        all[(self.next() * all.len() as f32) as usize % all.len()]
    }
}

/// 露天的空格：天光满且不在液体里。
fn open(game: &VoxelGame, p: Vec3) -> bool {
    let cell = mw_player::cell_at(p.as_dvec3()).to_array();
    game.light_at(cell.into()).is_some_and(|l| l.sky == 15) && game.liquid_top(cell).is_none()
}

/// 脚下第一层不露天的格子上面。
fn ground(game: &VoxelGame, x: f32, z: f32) -> f32 {
    let mut y = 150.;
    while y > 2. && open(game, Vec3::new(x, y - 1., z)) {
        y -= 1.;
    }
    y
}

#[derive(Clone, Copy)]
struct Path3 {
    name: &'static str,
    eye: Vec3,
    yaw: f32,
    pitch: f32,
    /// 每帧平移。
    step: Vec3,
    /// 每帧转角和俯仰变化，度。
    turn: f32,
    nod: f32,
    /// 垂直视角。收窄一些时贴图格子在画面上更大，接近高分辨率下看到的样子。
    fov: f32,
}

impl Path3 {
    fn frame(&self, i: u32) -> Frame<'static> {
        let t = i as f32;
        let look = mw_player::Look {
            yaw: (self.yaw + self.turn * t).to_radians(),
            pitch: (self.pitch + self.nod * t).clamp(-80., 60.).to_radians(),
        };
        Frame {
            eye: (self.eye + self.step * t).as_dvec3(),
            forward: look.direction(),
            up: Vec3::Y,
            seconds: t / 60.,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: self.fov,
            far: RADIUS as f32 * 16. * 1.5,
        }
    }

    fn pick(dice: &mut Dice, stand: Vec3, facing: f32, built: bool) -> Self {
        let name = dice.pick(&["still", "walk", "walk", "strafe", "turn", "whip"]);
        let yaw = facing
            + if built {
                dice.range(-30., 30.)
            } else {
                dice.range(-180., 180.)
            };
        let ahead = mw_player::Look {
            yaw: yaw.to_radians(),
            pitch: 0.,
        }
        .direction();
        let side = ahead.cross(Vec3::Y).normalize();
        let pace = dice.range(0.03, 0.12);
        let (step, turn, nod) = match name {
            "walk" => (ahead * pace, dice.range(-0.4, 0.4), 0.),
            "strafe" => (
                side * pace * if dice.next() < 0.5 { 1. } else { -1. },
                0.,
                0.,
            ),
            "turn" => (
                ahead * pace * 0.4,
                dice.range(-1.5, 1.5),
                dice.range(-0.4, 0.4),
            ),
            "whip" => (Vec3::ZERO, dice.pick(&[-1., 1.]) * dice.range(3., 7.), 0.),
            _ => (Vec3::ZERO, 0., 0.),
        };
        let high = if !built && dice.next() < 0.2 {
            dice.range(4., 25.)
        } else {
            0.
        };
        Path3 {
            name,
            eye: stand + Vec3::Y * (1.62 + high),
            yaw,
            pitch: dice.range(-28., 12.) - high,
            step,
            turn,
            nod,
            fov: if dice.next() < 0.5 {
                70.
            } else {
                dice.range(32., 70.)
            },
        }
    }
}

fn dress(world: &mut Stage, kind: &str) -> Result<(), String> {
    match kind {
        "yard" => yard::build(world.game()),
        "blocks" => yard::gallery(world.game()),
        "glass" => yard::glass(world.game()),
        "surfaces" => yard::surfaces(world.game()),
        "lights" => demos::demo_lights(world.game()),
        // 机器和水池要服务端认得并走几拍。
        "machines" => running::build("machines", world).map(drop)?,
        "water" => running::build("tank", world).map(drop)?,
        _ => {}
    }
    Ok(())
}
