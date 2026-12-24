//! `MW_RIGS=场景.json`：在平地上摆一组机器造型，按镜头拍图或拍连续帧，给造型评审用。
//!
//! 场景文件写明造型文件、搭景的方块、机器摆放和镜头；坐标都相对搭景的西北角地面。
//! 静止的机身并进区块网格，会动的部件合批画，和游戏里的分工一致。

use super::spots::Spot;
use super::stage::Stage;
use super::view;
use glam::{Mat4, Vec3};
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_player::CellVec;
use mw_scene::scene::Frame;
use mw_scene::voxel::figure::Person;
use mw_scene::voxel::rig::{
    self,
    crowd::{Crowd, Stand, Viewpoint},
    stage::{Machine, Scene},
    Look, Placed, Slots,
};
use mw_scene::voxel::{parts::PartFrame, ChunkMesh, Frustum, CHUNK};
use mw_stream::{LodRing, StreamConfig};
use mw_world::{coord, coord3, BlockId, BlockPos, BlockRegistry, Coord};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

/// 搭景的位置：离出生点一段路，脚下铺平。
const BASE: CellVec = CellVec::new(304, 0, 304);

pub fn run(path: &Path, file: &Path, compat: bool, tier: Tier) -> Result<(), String> {
    let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}：{e}", p.display()));
    let scene: Scene = Scene::parse(&read(file)?)?;
    let rigs = rig::parse(&read(&file.with_file_name(&scene.rigs))?)?;
    let mut gpu = Renderer::offscreen(scene.size, compat)?;
    gpu.set_glow(std::env::var_os("MW_GLOW").is_some())?;
    let cfg = StreamConfig {
        radius_h: 7,
        radius_v: 3,
        lod: vec![LodRing { from: 5, step: 2 }],
        ..StreamConfig::default()
    };
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let mut stage = Stage::open(&models, 2026, cfg, false)?;
    let game = stage.game();
    let (blocks, mut names) = (game.tile_blocks(), game.tile_names());
    let used = blocks.iter().flat_map(|b| b.1);
    let first = used.chain(names.iter().map(|n| n.0)).max().unwrap_or(0) + 1;
    let slots: Slots = (first..)
        .zip(rig::textures(&rigs))
        .map(|(i, n)| (n, i))
        .collect();
    names.extend(slots.iter().map(|(n, i)| (*i, n.clone())));
    // 比区块大的机身整台当部件画，免得跟着一个区块被剔掉。
    let large = scene
        .machines
        .iter()
        .filter_map(|m| rigs.get(&m.rig))
        .any(|r| r.size.iter().any(|&n| n > 8));
    let mut crowd = if large {
        Crowd::whole(&rigs, &slots)
    } else {
        Crowd::new(&rigs, &slots)
    };
    for line in view::enable(&mut gpu, &blocks, &names, tier)? {
        eprintln!("{line}");
    }
    view::fit_fog(&mut gpu, 7);
    let spot = Spot {
        x: BASE.x as f32,
        y: 200.,
        z: BASE.z as f32,
        yaw: 0.,
        pitch: 0.,
    };
    stage.stand(&mut gpu, &spot)?;
    let mut meshes = BTreeMap::new();
    settle(&mut stage, &mut gpu, &mut meshes);
    let ground = stage.game().player().body.pos.y.floor() as i32;
    let base = BASE.with_y(coord(ground + scene.lift));
    build(stage.game(), base, &scene.fills);
    settle(&mut stage, &mut gpu, &mut meshes);
    stage.clock(scene.hours)?;
    let game = stage.game();
    let placed = |m: &Machine, t: f32| {
        let at = base + CellVec::from(coord3(m.at));
        let light = game.light_at(at + CellVec::new(0, coord(rigs[&m.rig].size[1] as i32), 0));
        let level = |v: u8| v * 17;
        Placed {
            at: at.as_dvec3().to_array(),
            turns: m.turns,
            tilt: glam::Quat::IDENTITY,
            look: m.look,
            seconds: if m.look == Look::Run {
                t + m.offset
            } else {
                m.offset
            },
            clock: t + m.offset,
            light: match m.light {
                Some(l) => l.map(level),
                None => light.map_or([0, 255], |l| [level(l.block), level(l.sky)]),
            },
        }
    };
    for m in &scene.machines {
        if !rigs.contains_key(&m.rig) {
            return Err(format!("没有造型 {}", m.rig));
        }
        if large {
            continue;
        }
        let p = placed(m, 0.);
        let key =
            CellVec::from_array(p.at.map(|v| v as Coord)).div_euclid(CellVec::splat(coord(CHUNK)));
        let mesh = meshes.entry(key.to_array()).or_insert_with(|| ChunkMesh {
            key: key.to_array().map(|v| v),
            ..Default::default()
        });
        mesh.revision += 1_000_000;
        let origin = mesh.origin();
        rigs[&m.rig].still(&p, origin, &slots, &mut mesh.opaque);
    }
    if let Some((voxels, device)) = gpu.voxels() {
        voxels.upload(device, &meshes.values().cloned().collect::<Vec<_>>());
        voxels.set_part_shapes(device, crowd.shapes());
    }
    view::WeatherView::default().update(&mut gpu, game, base.as_dvec3(), 0.);
    let mut parts = PartFrame::default();
    let mut cast = crate::moving::Cast::default();
    for shot in &scene.shots {
        let started = Instant::now();
        for i in 0..shot.frames {
            let t = shot.from + i as f32 / shot.fps;
            let along = i as f32 / (shot.frames.max(2) - 1) as f32;
            let mix = |a: [f32; 3], b: Option<[f32; 3]>| {
                base.as_vec3() + Vec3::from(a).lerp(Vec3::from(b.unwrap_or(a)), along)
            };
            let (eye, target) = (mix(shot.eye, shot.eye_to), mix(shot.target, shot.target_to));
            let stands: Vec<Stand> = (0..)
                .zip(&scene.machines)
                .filter_map(|(id, m)| {
                    Some(Stand {
                        id,
                        rig: crowd.find(&m.rig)?,
                        placed: placed(m, t),
                    })
                })
                .collect();
            let view = Viewpoint {
                eye: eye.as_dvec3(),
                frustum: frustum(scene.size, target - eye, shot.fov),
            };
            crowd.pose(&stands, &view, &mut parts);
            if i == 0 {
                eprintln!(
                    "{}：会动的部件 {} 个，{} 种形状",
                    shot.name,
                    parts.instances.len(),
                    parts.runs.len()
                );
            }
            if let Some((voxels, device)) = gpu.voxels() {
                voxels.set_parts(device, &parts);
            }
            let walking = crate::moving::People {
                holding: Default::default(),
                seen: people(&scene, base.as_vec3(), t - shot.from),
                unseen: None,
            };
            cast.show(&mut gpu, game, &walking, 1. / shot.fps, Vec::new());
            let name = if shot.frames == 1 {
                format!("{}.png", shot.name)
            } else {
                format!("{}-{i:04}.png", shot.name)
            };
            draw(
                &mut gpu,
                scene.size,
                eye,
                target,
                shot.fov,
                t,
                &path.with_file_name(name),
            )?;
        }
        eprintln!("{}：{:?}", shot.name, started.elapsed());
    }
    Ok(())
}

/// 景里的人走了 `seconds` 秒之后站在哪。
fn people(scene: &Scene, base: Vec3, seconds: f32) -> Vec<Person> {
    (1..)
        .zip(&scene.people)
        .map(|(id, &(feet, yaw, speed))| {
            let way = Vec3::new(yaw.sin(), 0., -yaw.cos());
            let feet = base + Vec3::from(feet) + way * speed * seconds;
            Person::standing(id, feet, yaw)
        })
        .collect()
}

/// 与渲染器相同的视锥，以眼睛为原点，朝 `ahead` 看；`fov` 是竖直视角，弧度由场景层换算。
fn frustum(size: [u32; 2], ahead: Vec3, fov: f32) -> Frustum {
    let aspect = size[0] as f32 / size[1] as f32;
    let lens = Mat4::perspective_rh(fov, aspect, 0.05, 2000.);
    Frustum::from_view_proj(lens * Mat4::look_at_rh(Vec3::ZERO, ahead, Vec3::Y))
}

fn draw(
    gpu: &mut Renderer,
    size: [u32; 2],
    eye: Vec3,
    target: Vec3,
    fov: f32,
    seconds: f32,
    path: &Path,
) -> Result<(), String> {
    let ctx = egui::Context::default();
    let points = egui::vec2(size[0] as f32, size[1] as f32);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, points)),
        ..Default::default()
    };
    let frame = Frame {
        eye: eye.into(),
        forward: (target - eye).normalize(),
        up: Vec3::Y,
        seconds,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov,
        far: 0.,
    };
    let full = ctx.run_ui(raw, |_| {});
    gpu.draw(&frame, &ctx, full, Some(path))
}

fn build(game: &mut VoxelGame, base: CellVec, fills: &[(String, [i32; 3], [i32; 3])]) {
    for (name, lo, hi) in fills {
        let id = match name.as_str() {
            "air" => BlockId(0),
            _ => match game.registry().lookup(&format!("base:{name}")) {
                Some(id) => id,
                None => {
                    eprintln!("没有方块 {name}");
                    continue;
                }
            },
        };
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                for x in lo[0]..=hi[0] {
                    let at = base + CellVec::from(coord3([x, y, z]));
                    game.set_block(BlockPos::new(at.x, at.y, at.z), id);
                }
            }
        }
    }
}

/// 推进到没有新网格为止，并留一份最新的区块网格。
fn settle(stage: &mut Stage, gpu: &mut Renderer, keep: &mut BTreeMap<[Coord; 3], ChunkMesh>) {
    let deadline = Instant::now() + Duration::from_secs(120);
    let mut calm = 0;
    while calm < 30 && Instant::now() < deadline {
        let mut out = stage.frame(1. / 60.);
        let game = stage.game();
        out.removed.iter().for_each(|k| drop(keep.remove(k)));
        keep.extend(
            out.meshes
                .iter()
                .map(|m| (m.key.map(|v| v as Coord), m.clone())),
        );
        view::upload(gpu, game, &mut out);
        let s = game.stats();
        let busy = s.generating + s.meshing + s.lighting > 0
            || !game.player().body.on_ground
            || crate::voxel_grid::busy();
        calm = if out.meshes.is_empty() && !busy {
            calm + 1
        } else {
            0
        };
        std::thread::sleep(Duration::from_millis(4));
    }
}
