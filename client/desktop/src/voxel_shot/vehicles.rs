//! `MW_VEHICLES=种类,秒数[,每秒张数[,货物]]`：在本进程的服务端里铺一块平地、摆一辆现成的载具，
//! 坐上去开，从斜后方跟拍。连拍按实际时间走，拍几秒就要等几秒以上。
//!
//! 种类见 `mw_play::spaces::PRESETS`。每秒张数缺省为 1；连拍出来的可以合成录像。
//! 货物是方块名，出发前放在核心正上方的车顶上，例如 `base:crusher`。船会先挖一片水面。最后停车放回世界，再拍一张，看两边接不接得上。
//!
//! `MW_ABOARD=高度,时刻`：只给飞艇用，搭在这个高度，镜头站在舱里往前看，用来看云和舱内的关系。
//! `MW_HOLD=1`：镜头在驾驶座上方低头看舱底，用来看船舱里有没有水。

use super::{spots::Spot, stage::Stage, view, SIZE};
use crate::tool_world::ToolWorld;
use glam::Vec3;
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_net_glue::Scene;

use mw_play::{RemoteCmd, VoxelGame};
use mw_player::CellVec;
use mw_player::{FrameInput, MoveInput};
use mw_scene::scene::Frame;
use mw_stream::{LodRing, StreamConfig};
use mw_world::{coord, BlockPos, BlockRegistry, Coord};
use std::path::Path;

/// 场地正中，和 `rigs` 错开。
const BASE: CellVec = CellVec::new(304, 0, 304);
const FPS: u32 = 60;
/// `/vehicle` 把车摆在脚下往北这么远。
const AHEAD: i32 = 20;
/// 命令里的操作号：出发、停车。
const LAUNCH: u8 = 0;
const PARK: u8 = 3;
/// 停车最多试几次。
const PARK_TRIES: u32 = 10;

pub fn run(path: &Path, scene: &str, compat: bool, tier: Tier) -> Result<(), String> {
    let mut words = scene.split(',').map(str::trim);
    let kind = words.next().unwrap_or("car").to_owned();
    let mut number = |or: u32| words.next().and_then(|w| w.parse().ok()).unwrap_or(or);
    let (seconds, rate) = (number(3), number(1).clamp(1, FPS));
    let cargo = words.next();
    let mut gpu = Renderer::offscreen(SIZE, compat)?;
    let cfg = StreamConfig {
        radius_h: 8,
        radius_v: 3,
        lod: vec![LodRing { from: 6, step: 2 }],
        ..StreamConfig::default()
    };
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let mut stage = Stage::open(&models, 2026, cfg, false)?;
    let game = stage.game();
    for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
        eprintln!("{line}");
    }
    view::fit_fog(&mut gpu, 8);
    let aboard = aboard()?;
    let hours = aboard.map_or(10., |(_, hours)| hours);
    let boat = kind == "boat";
    let (x, z) = (BASE.x as f32 + 0.5, BASE.z as f32 + 0.5);
    // 车摆在脚下那一层。船由 `/vehicle` 摆在水面上，出发后自己落进水里。
    let feet = match aboard {
        Some((height, _)) => {
            stage.hover(Vec3::new(x, height as f32, z + AHEAD as f32))?;
            height
        }
        None => {
            stage.hover(Vec3::new(x, 160., z))?;
            let spot = Spot {
                x,
                y: 200.,
                z,
                yaw: 0.,
                pitch: 0.,
            };
            stage.stand(&mut gpu, &spot)?;
            let ground = stage.game().player().body.pos.y.floor() as i32 + 2;
            let Stage::Hosted(world) = &mut stage else {
                return Err("载具要在本地服务端里拍".into());
            };
            world.stage(move |scene| field(scene, ground, boat))?;
            stage.hover(Vec3::new(x, ground as f32, z + AHEAD as f32))?;
            ground
        }
    };
    stage.settle(&mut gpu);
    stage.clock(hours)?;
    let Stage::Hosted(mut world) = stage else {
        return Err("载具要在本地服务端里拍".into());
    };
    world.command(&format!("/vehicle {kind}"))?;
    world.wait("vehicle", |w| find_core(&w.game, feet).is_some())?;
    let core = find_core(&world.game, feet).ok_or("找不到载具核心")?;
    if let Some(name) = cargo {
        let solid = |p: &BlockPos| world.game.block(*p).is_some_and(|b| b != mw_world::AIR);
        let above = (1..8).map(|y| core.offset([0, y, 0]));
        let roof = above.filter(solid).last();
        let at = roof.unwrap_or(core).offset([0, 1, 0]);
        world.command(&format!("/setblock {} {} {} {name}", at.x, at.y, at.z))?;
    }
    let still = Vec3::new(core.x as f32 + 0.5, core.y as f32, core.z as f32 + 0.5);
    world.travel(still + Vec3::new(0., 1., 3.))?;
    super::until_calm(|| {
        let out = world.frame(&FrameInput::default(), 1. / 60.);
        super::upload_idle(&mut world.game, &mut gpu, out)
    });
    let mut lens = Lens {
        name: path.with_extension(""),
        shots: 0,
        back: if kind == "airship" { 2.2 } else { 1. },
        moving: Default::default(),
        hours,
        aboard: aboard.is_some(),
    };
    lens.take(&mut world.game, &mut gpu, still)?;
    let pos = [core.x, core.y, core.z];
    world.send(RemoteCmd::Vehicle {
        op: LAUNCH,
        id: 0,
        pos,
    })?;
    world.wait("driver seat", |w| w.game.driving().is_some())?;
    let key = world.game.driving().ok_or("没坐上去")?;
    let flies = kind == "airship";
    for i in 0..seconds * FPS {
        let t = i as f32 / FPS as f32;
        let input = FrameInput {
            movement: MoveInput {
                forward: if t > 0.5 { 1. } else { 0. },
                right: if t > 2.0 && !flies { 0.6 } else { 0. },
                jump: flies || (kind == "plane" && t > 2.5),
                ..MoveInput::default()
            },
            ..FrameInput::default()
        };
        live(&mut world, &mut gpu, &input)?;
        if (i + 1) % (FPS / rate) == 0 {
            let at = world.game.player().body.pos.as_vec3();
            lens.take(&mut world.game, &mut gpu, at)?;
        }
    }
    if let Some(p) = world.game.vehicle_pose(key) {
        eprintln!("{kind}：开到 {:?}，速度 {:?}", p.at, p.velocity);
    }
    let at = world.game.player().body.pos.as_vec3();
    world.game.leave_vehicle();
    for _ in 0..5 * FPS {
        live(&mut world, &mut gpu, &FrameInput::default())?;
    }
    park(&mut world, &mut gpu, key.0)?;
    super::until_calm(|| {
        let out = world.frame(&FrameInput::default(), 1. / 60.);
        super::upload_idle(&mut world.game, &mut gpu, out)
    });
    lens.take(&mut world.game, &mut gpu, at)
}

/// 停车。服务端要车停稳才肯收，隔一秒再试，试几次还不行就照实说。
fn park(world: &mut ToolWorld, gpu: &mut Renderer, id: u32) -> Result<(), String> {
    let mut refused = String::new();
    for _ in 0..PARK_TRIES {
        let cmd = RemoteCmd::Vehicle {
            op: PARK,
            id,
            pos: [Coord::default(); 3],
        };
        match world.send(cmd) {
            Ok(()) => {
                // 车收掉的消息要世界走拍、画面走帧才到。
                for _ in 0..10 * FPS {
                    if world.game.vehicles().is_empty() {
                        break;
                    }
                    live(world, gpu, &FrameInput::default())?;
                }
                eprintln!("停下了");
                return Ok(());
            }
            Err(e) => refused = e,
        }
        for _ in 0..FPS {
            live(world, gpu, &FrameInput::default())?;
        }
    }
    eprintln!("没停下：{refused}");
    Ok(())
}

/// 让服务端和画面一起走一帧。
fn live(world: &mut ToolWorld, gpu: &mut Renderer, input: &FrameInput) -> Result<(), String> {
    let mut out = world.live_frame(input, 1. / FPS as f32)?;
    view::upload(gpu, &mut world.game, &mut out);
    Ok(())
}

/// 场地里这一层附近的载具核心。
fn find_core(game: &VoxelGame, feet: i32) -> Option<BlockPos> {
    let near = |y: i32| {
        (-8..=8).flat_map(move |x| {
            (-8..=8).map(move |z| BlockPos::new(BASE.x + x, coord(feet + y), BASE.z + z))
        })
    };
    (-1..20).flat_map(near).find(|p| {
        let def = game.block(*p).and_then(|b| game.registry().def(b));
        def.is_some_and(|d| d.name.starts_with("base:vehicle_core"))
    })
}

struct Lens {
    name: std::path::PathBuf,
    shots: u32,
    /// 镜头离得多远，倍数。
    back: f32,
    moving: crate::moving::Moving,
    hours: f32,
    /// 镜头在舱里，否则在斜后方。
    aboard: bool,
}

/// `MW_ABOARD` 的高度和时刻。
fn aboard() -> Result<Option<(i32, f32)>, String> {
    let Ok(text) = std::env::var("MW_ABOARD") else {
        return Ok(None);
    };
    let parts = text.split_once(',');
    parts
        .and_then(|(y, h)| Some((y.trim().parse().ok()?, h.trim().parse().ok()?)))
        .map(Some)
        .ok_or_else(|| format!("MW_ABOARD 的格式应为 高度,时刻：{text}"))
}

impl Lens {
    fn take(&mut self, game: &mut VoxelGame, gpu: &mut Renderer, on: Vec3) -> Result<(), String> {
        gpu.time_of_day = self.hours / 24.;
        let (eye, aim) = if std::env::var_os("MW_HOLD").is_some() {
            (on + Vec3::new(0.3, 2.4, 1.6), on + Vec3::new(0., 0., -0.8))
        } else if self.aboard {
            let eye = on + Vec3::new(2.2, 2.6, 4.2);
            (eye, on + Vec3::new(-1.5, 2.6, -3.))
        } else {
            (on + Vec3::new(13., 7., 15.) * self.back, on + Vec3::Y)
        };
        let frame = Frame {
            up: Vec3::Y,
            eye: eye.into(),
            forward: (aim - eye).normalize(),
            seconds: self.shots as f32,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.,
            far: 0.,
        };
        self.moving.draw(gpu, game, &[], &frame);
        let ctx = egui::Context::default();
        let size = egui::vec2(SIZE[0] as f32, SIZE[1] as f32);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let full = ctx.run_ui(raw, |_| {});
        let file = format!("{}-{:04}.png", self.name.display(), self.shots);
        self.shots += 1;
        gpu.draw(&frame, &ctx, full, Some(Path::new(&file)))
    }
}

/// 铺一片草地；开船时换成三格深的水。
fn field(scene: &mut Scene<'_>, ground: i32, water: bool) {
    let mut put = |x: i32, y: i32, z: i32, name: &str| {
        let at = [BASE.x + coord(x), coord(ground + y), BASE.z + coord(z)];
        if let Err(e) = scene.put(at, name) {
            eprintln!("{e:#}");
        }
    };
    for x in -40i32..=40 {
        for z in -60..=30 {
            let edge = x.abs() == 40 || z == -60 || z == 30;
            for y in -4..0 {
                let floor = if y == -1 { "grass" } else { "stone" };
                let deep = water && y > -4 && !edge;
                put(x, y, z, if deep { "water" } else { floor });
            }
            for y in 0..22 {
                put(x, y, z, "air");
            }
        }
    }
}
