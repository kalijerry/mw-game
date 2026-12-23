//! `MW_FORGE=秒数[,每秒张数]`：在出生点旁搭一座熔星炉，拍全貌、人在环上、站在环上看炉心，
//! 再从楼梯塔顶走上环往前走这么多秒，用玩家自己的镜头连拍，可以合成录像。
//!
//! 加上 `MW_FAR=160,600,1500` 改成走到这么远的地方看它，见 `afar`。
//!
//! `MW_FORGE=gyro[,秒数,每秒张数]`：改拍三轴天仪，见 `gyro`。
//!
//! `MW_FORGE=behind`：站上环跟着转，在底部、侧面和顶部各用第三人称拍背面和正面。
//!
//! 炉心按点着来画，不用真的喂燃料。

mod behind;
mod gyro;
mod stage;

use glam::{Vec2, Vec3};
use mw_graphics::voxel::pack::Tier;
use mw_player::{FrameInput, MoveInput};
use mw_scene::voxel::energy;
use stage::{Site, Stage};
use std::path::Path;

const FPS: u32 = 60;
/// 熔星炉，与蓝图一致。
const FORGE: Site = Site {
    controller: "base:star_forge_core_controller",
    core: [0, 111, -50],
    reach: 85,
    top: 84,
    energy: energy::star_forge,
    ready: |g| g.ring_landing().is_some(),
};

pub fn run(path: &Path, scene: &str, compat: bool, tier: Tier, time: f32) -> Result<(), String> {
    if let Some(rest) = scene.trim().strip_prefix("gyro") {
        return gyro::run(path, rest, compat, tier, time);
    }
    let mut words = scene.split(',').map(str::trim);
    let mut number = |or: u32| words.next().and_then(|w| w.parse().ok()).unwrap_or(or);
    let (seconds, rate) = (number(6), number(1).clamp(1, FPS));
    let mut stage = Stage::open(path, compat, tier, time, &FORGE)?;
    if let Some(far) = std::env::var_os("MW_FAR") {
        let far = far.to_string_lossy();
        let Stage {
            game,
            gpu,
            reel,
            core,
            ..
        } = &mut stage;
        return super::afar::run(game, gpu, reel, *core, &far);
    }
    if scene.trim() == "behind" {
        return stage.portraits();
    }
    stage.pictures()?;
    stage.walk(seconds, rate)
}

impl Stage {
    fn pictures(&mut self) -> Result<(), String> {
        // 环内侧最低处的地面在炉心下方 70.4 格。
        let deck = -70.4;
        let people = [
            (Vec3::new(3.0, deck + 0.1, 1.0), 1.2),
            (Vec3::new(-6.0, deck + 0.3, -2.0), -1.0),
            (Vec3::new(-2.0, deck + 0.4, 15.5), 0.0),
            (Vec3::new(-9.0, deck + 0.6, 10.0), 2.2),
        ];
        let up = Vec3::Y;
        self.look(
            Vec3::new(62.0, -84.0, 138.0),
            Vec3::new(0., -10., 0.),
            up,
            &people,
        )?;
        self.look(
            Vec3::new(34.0, -52.0, 44.0),
            Vec3::new(-4., deck + 2.0, 6.),
            up,
            &people,
        )?;
        self.look(
            Vec3::new(20.0, deck + 5.5, 21.0),
            Vec3::new(-6., deck + 5.0, 2.),
            up,
            &people,
        )?;
        // 站在环的两侧，头朝炉心：看见炉心在头顶，环从两边翻上去。
        for angle in [-0.35f32, -0.95] {
            let inward = -Vec3::new(angle.cos(), angle.sin(), 0.0);
            let eye = inward * (deck + 1.7) + Vec3::Z * 9.0;
            let along = inward.cross(Vec3::Z);
            let to = eye + along * 0.35 + inward - Vec3::Z * 0.1;
            self.look(eye, to, inward, &people)?;
        }
        Ok(())
    }

    /// 沿水平方向走到离炉心轴线 `to` 的地方，每 `every` 帧拍一张。
    fn go(&mut self, to: Vec2, every: u32) -> Result<(), String> {
        for i in 0..600 {
            let p = self.game.player().body.pos.as_vec3() - self.core;
            let way = to - Vec2::new(p.x, p.z);
            if way.length() < 0.3 || self.game.on_space().is_some() {
                break;
            }
            self.game.player_mut().look.yaw = way.x.atan2(-way.y);
            self.advance(i, every, [1.0, 0.0])?;
        }
        Ok(())
    }

    fn advance(&mut self, i: u32, every: u32, [forward, right]: [f32; 2]) -> Result<(), String> {
        let ahead = FrameInput {
            movement: MoveInput {
                forward,
                right,
                ..MoveInput::default()
            },
            ..FrameInput::default()
        };
        if i.is_multiple_of(every) {
            self.light();
            self.reel.take(&mut self.game, &mut self.gpu, &ahead)
        } else {
            self.step(&ahead);
            Ok(())
        }
    }

    /// 从楼梯塔顶走上环。
    fn board(&mut self, every: u32) -> Result<(), String> {
        // 楼梯最后一段的起点，再上六级就是塔顶。
        self.game.teleport(self.core + Vec3::new(3.5, -72.5, 30.0));
        self.wait("站稳", |g| !g.teleporting() && g.player().body.on_ground)?;
        self.game.player_mut().look.pitch = 0.05;
        for to in [[3.5, 22.5], [1.0, 20.0], [0.0, 13.2], [0.0, 4.0]] {
            self.go(Vec2::from(to), every)?;
        }
        if self.game.on_space().is_none() {
            return Err("没有踏上环".into());
        }
        Ok(())
    }

    fn walk(&mut self, seconds: u32, rate: u32) -> Result<(), String> {
        let every = FPS / rate;
        self.board(every)?;
        // 踏上来时面朝步道；走到中线后慢慢转向前进方向，再抬头看炉心。
        let mut turned = 0.0;
        for i in 0..seconds * FPS {
            let across = self.game.on_space().map_or(0.0, |(_, p)| p.z);
            let look = &mut self.game.player_mut().look;
            if across < 14.0 && turned < std::f32::consts::FRAC_PI_2 {
                look.yaw += 0.02;
                turned += 0.02;
            }
            if turned > 1.5 && look.pitch < 0.62 {
                look.pitch += 0.003;
            }
            // 面前是护栏就先沿圆边走到没有护栏的一段。
            let bay = self
                .game
                .on_space()
                .map_or(0.0, |(_, p)| p.x.rem_euclid(32.0));
            let open = (20.0..29.0).contains(&bay) || across < 17.0;
            let way = if open { [1.0, 0.0] } else { [0.0, 1.0] };
            self.advance(i, every, way)?;
        }
        eprintln!("走了 {seconds} 秒，在环上：{:?}", self.game.on_space());
        Ok(())
    }
}
