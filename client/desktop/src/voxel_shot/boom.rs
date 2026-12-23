//! 爆炸样片：`MW_BOOM=single|thousand|fifty`，逐帧存成 `路径-0000.png`。不进主干。
//!
//! `MW_BOOM_AT=x,z` 选地方，`MW_BOOM_FRAMES=起:止` 只存这几帧（前面照样推演），`MW_BOOM_EVERY=5` 每五帧画一帧。

use super::vista::{self, take};
use crate::voxel_view as view;
use glam::{IVec3, Quat, Vec3};
use mw_blastfx::{BlastFx, Burst, Field, Fuse, Shared, Spark, Tuning};
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_play::{VistaView, VoxelGame};
use mw_player::FrameInput;
use mw_scene::scene::Frame;
use mw_scene::voxel::{mesh::ChunkMesh, mood::Mood, vertex, CHUNK};
use mw_stream::{LodRing, StreamConfig};
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

const FPS: f32 = 30.;

/// 一段样片怎么拍。
struct Shot {
    /// 炸药堆宽、高、深。
    pile: [i32; 3],
    /// 场的格子边长。
    cell: f32,
    /// 镜头离炸药多远、多高，看向炸药上方多高。
    back: f32,
    lift: f32,
    aim: f32,
    turn: f32,
    fuse: f32,
    seconds: f32,
    /// 连锁每秒几格，0 用默认。
    speed: u16,
    hours: f32,
    tune: Tuning,
}

fn tune() -> Tuning {
    Tuning {
        gas: 120.,
        burst: 0.055,
        cool: 1.15,
        fade_warm: 0.34,
        rise: 13.,
        jet: 46.,
        thin: 0.3,
        swirl: 5.,
        drag: 0.55,
        wind: Vec3::new(0.7, 0., 0.25),
        cap: 420.,
        sun: Vec3::Y,
    }
}

fn shot(name: &str) -> Option<Shot> {
    let single = Shot {
        pile: [1, 1, 1],
        cell: 0.25,
        back: 17.,
        lift: 5.,
        aim: 3.4,
        turn: 35.,
        fuse: 1.6,
        seconds: 8.,
        speed: 0,
        hours: 9.5,
        tune: tune(),
    };
    Some(match name {
        "single" => single,
        "thousand" => Shot {
            pile: [10, 10, 10],
            cell: 0.8,
            back: 66.,
            lift: 19.,
            aim: 15.,
            seconds: 12.,
            fuse: 0.8,
            tune: Tuning {
                gas: 6.5,
                burst: 0.1,
                cool: 0.95,
                fade_warm: 0.2,
                rise: 26.,
                jet: 52.,
                thin: 0.3,
                swirl: 10.,
                drag: 0.35,
                cap: 60.,
                wind: Vec3::new(1.6, 0., 0.6),
                ..tune()
            },
            ..single
        },
        "fifty" => Shot {
            pile: [50, 20, 50],
            cell: 2.,
            back: 190.,
            lift: 62.,
            aim: 34.,
            seconds: 14.,
            fuse: 0.6,
            speed: 9,
            tune: Tuning {
                gas: 2.6,
                burst: 0.16,
                cool: 0.7,
                fade_warm: 0.14,
                rise: 36.,
                jet: 75.,
                thin: 0.22,
                swirl: 14.,
                drag: 0.25,
                cap: 30.,
                wind: Vec3::new(2.4, 0., 1.),
                ..tune()
            },
            ..single
        },
        _ => return None,
    })
}

/// 掀飞的方块碎块。
struct Chip {
    at: Vec3,
    vel: Vec3,
    turn: Quat,
    spin: Vec3,
    half: f32,
    tiles: [u16; 6],
    age: f32,
    life: f32,
    /// 拖着火和烟的还剩几秒。
    hot: f32,
}

struct Dice(u32);
impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / 16_777_216.
    }
    fn span(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
    fn dir(&mut self) -> Vec3 {
        Vec3::new(self.span(-1., 1.), self.span(-1., 1.), self.span(-1., 1.)).normalize_or_zero()
    }
}

struct Ember {
    at: Vec3,
    vel: Vec3,
    age: f32,
    life: f32,
    half: f32,
}

fn solid(game: &VoxelGame, p: IVec3) -> bool {
    let id = game.block(BlockPos::new(p.x, p.y, p.z));
    id.and_then(|id| game.registry().def(id)).is_some_and(|d| d.solid)
}

fn mesh_of(chips: &[Chip], revision: u64) -> Vec<ChunkMesh> {
    let mut all: BTreeMap<[i32; 3], ChunkMesh> = BTreeMap::new();
    let faces: [(Vec3, Vec3, Vec3); 6] = [
        (Vec3::X, -Vec3::Z, Vec3::Y),
        (-Vec3::X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::X, -Vec3::Z),
        (-Vec3::Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (-Vec3::Z, -Vec3::X, Vec3::Y),
    ];
    for c in chips {
        let half = c.half * ((c.life - c.age) / 0.5).clamp(0., 1.);
        if half <= 0. {
            continue;
        }
        let key = c.at.to_array().map(|v| (v / CHUNK as f32).floor() as i32);
        let base = Vec3::from(key.map(|k| (k * CHUNK) as f32));
        let mesh = all.entry(key).or_insert_with(|| ChunkMesh {
            key,
            revision,
            ..ChunkMesh::default()
        });
        let part = &mut mesh.opaque;
        for (f, (n, r, u)) in faces.iter().enumerate() {
            let normal = vertex::turned_normal(c.turn * *n);
            let first = part.vertices.len() as u32;
            for (sr, su, uv) in [(-1., -1., [0, 1]), (1., -1., [1, 1]), (1., 1., [1, 0]), (-1., 1., [0, 0])] {
                let p = c.at - base + c.turn * ((*n + *r * sr + *u * su) * half);
                part.vertices.push(vertex::ChunkVertex {
                    pos: p.to_array(),
                    normal,
                    u: uv[0],
                    v: uv[1],
                    tile: c.tiles[f],
                    block_light: 0,
                    sky_light: 255,
                    ao: 0,
                    flags: 0,
                });
            }
            part.indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        }
    }
    all.into_values().collect()
}

/// 推进到没有新网格为止，时间不走。
fn catch_up(game: &mut VoxelGame, gpu: &mut Renderer) {
    let start = Instant::now();
    let mut calm = 0;
    while calm < 3 && start.elapsed().as_secs() < 20 {
        let mut out = game.frame(&FrameInput::default(), 0.);
        view::upload(gpu, game, &mut out);
        let s = game.stats();
        let busy = s.generating + s.meshing + s.lighting > 0
            || !out.meshes.is_empty()
            || crate::voxel_grid::busy();
        calm = if busy { 0 } else { calm + 1 };
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

pub fn run(path: &Path, scene: &str, compat: bool, tier: Tier) -> Result<(), String> {
    let s = shot(scene).ok_or("MW_BOOM 要是 single、thousand 或 fifty")?;
    let var = |name: &str| std::env::var(name).ok();
    let place: Vec<f32> = var("MW_BOOM_AT")
        .map(|v| v.split(',').filter_map(|n| n.parse().ok()).collect())
        .unwrap_or(vec![0., 0.]);
    let seed = var("MW_SEED").and_then(|v| v.parse().ok()).unwrap_or(2026);
    let range: Vec<u32> = var("MW_BOOM_FRAMES")
        .map(|v| v.split(':').filter_map(|n| n.parse().ok()).collect())
        .unwrap_or(vec![0, 100_000]);
    let every: u32 = var("MW_BOOM_EVERY").and_then(|v| v.parse().ok()).unwrap_or(1);
    let size = vista::size()?;
    let mut gpu = Renderer::offscreen(size, compat)?;
    gpu.set_glow(true)?;
    let far = if scene == "single" { 10 } else { 16 };
    let cfg = StreamConfig {
        radius_h: far,
        radius_v: 6,
        lod: vec![LodRing { from: 14, step: 2 }],
        ..StreamConfig::default()
    };
    let (models, _) = crate::voxel_pack::models();
    let mut game = VoxelGame::open_with(&models, None, seed, cfg)?;
    game.set_bushy_leaves(crate::voxel_app::BUSHY_CHUNKS);
    game.set_ground_cover(crate::voxel_app::cover_from_env());
    game.set_manual_autosave(true);
    game.set_time_frozen(true);
    game.allow_flight(true);
    game.set_flying(true);
    let (x, z) = (place[0] as i32, place[1] as i32);
    game.teleport(Vec3::new(x as f32 + 0.5, 110., z as f32 + 0.5));
    let tiles: BTreeMap<String, [u16; 6]> = game.tile_blocks().into_iter().collect();
    view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)?;
    view::fit_fog(&mut gpu, far);
    let mut at = VistaView {
        eye: [x as f32, 110., z as f32],
        yaw: 0.,
        pitch: 0.,
        hours: s.hours,
        weather: "clear",
        dry: true,
        mood: [0.1, 0.55, 0.4],
        clouds: 0.,
        chunks: (far, 6),
    };
    vista::load(&mut game, &mut gpu, &at)?;
    let ground = game
        .surface_below(x, z, 200, 200)
        .ok_or("这里没有地面")?;
    // 摆炸药：最低那层贴着地，悬空的补上泥土。
    let tnt = game.registry().lookup("base:tnt").ok_or("没有炸药方块")?;
    let dirt = game.registry().lookup("base:dirt").ok_or("没有泥土")?;
    let [w, h, d] = s.pile;
    let low = IVec3::new(x - w / 2, ground + 1, z - d / 2);
    for i in 0..w {
        for k in 0..d {
            for j in 0..h {
                let p = low + IVec3::new(i, j, k);
                game.set_block(BlockPos::new(p.x, p.y, p.z), tnt);
            }
            let mut j = 1;
            while j < 12 && !solid(&game, low + IVec3::new(i, -j, k)) {
                let p = low + IVec3::new(i, -j, k);
                game.set_block(BlockPos::new(p.x, p.y, p.z), dirt);
                j += 1;
            }
        }
    }
    // 单个炸药只有一格高，周围踩出一小片土地，别让草挡住引信。
    if s.pile == [1, 1, 1] {
        for i in -4..=4i32 {
            for k in -4..=4i32 {
                let ragged = (i * 7 + k * 13).rem_euclid(5);
                if (i, k) == (0, 0) || i * i + k * k > 9 + ragged {
                    continue;
                }
                let Some(y) = game.surface_below(x + i, z + k, 200, 200) else { continue };
                if (y - ground).abs() > 2 {
                    continue;
                }
                game.set_block(BlockPos::new(x + i, y, z + k), dirt);
                for up in 1..=2 {
                    game.set_block(BlockPos::new(x + i, y + up, z + k), mw_world::AIR);
                }
            }
        }
    }
    let middle = low.as_vec3() + Vec3::new(w as f32, 0., d as f32) * 0.5;
    let turn = var("MW_BOOM_TURN").and_then(|v| v.parse().ok()).unwrap_or(s.turn);
    let look = mw_player::Look { yaw: f32::to_radians(turn), pitch: 0. }.direction();
    let eye = middle - look * s.back + Vec3::Y * s.lift;
    let gaze = (middle + Vec3::Y * s.aim - eye).normalize();
    at.eye = eye.to_array();
    game.teleport(eye);
    vista::load(&mut game, &mut gpu, &at)?;

    let shared = Arc::new(Mutex::new(Shared::default()));
    crate::top_effects::reset(&mut gpu);
    let hold = shared.clone();
    gpu.set_scene_effect(mw_blastfx::ID, |device| Box::new(BlastFx::new(device, hold)))?;
    crate::top_effects::ready(&mut gpu, &game);
    let mut weather = view::WeatherView::default();
    weather.dry = true;
    for _ in 0..8 {
        weather.update(&mut gpu, &game, eye, 0.);
    }
    if let Some((voxels, _)) = gpu.voxels() {
        voxels.set_cloud_clock(0., true);
        if let Some(sky) = voxels.sky_override.as_mut() {
            let [dust, heaps, veils] = at.mood;
            sky.mood = Mood { dust, heaps, veils };
        }
    }
    gpu.set_quality(vista::quality(&var("MW_UPSCALE").unwrap_or("own:100".into()))?);

    let reach = Vec3::new(96., 80., 96.) * s.cell;
    let mut tune = s.tune;
    let sky = gpu.voxels().and_then(|(v, _)| v.sky_override).ok_or("没有天空")?;
    tune.sun = Vec3::from(sky.sun_dir);
    // 风往画面右后方吹，烟不糊镜头。
    tune.wind = (look * 0.7 + look.cross(Vec3::Y)).normalize() * s.tune.wind.length();
    let below = match scene { "single" => 5., "thousand" => 14., _ => 36. };
    let corner = middle - Vec3::new(reach.x * 0.5, below, reach.z * 0.5);
    let mut field = Field::new((corner / s.cell).floor() * s.cell, s.cell, tune);
    field.block(|p| solid(&game, p));
    // 点最靠近镜头的那个底角。
    let near = |a: i32, n: i32, l: f32| if l > 0. { a } else { a + n - 1 };
    let first = IVec3::new(near(low.x, w, look.x), low.y, near(low.z, d, look.z));
    if s.speed > 0 {
        game.set_blast_speed(s.speed);
    }
    game.ignite_charges(&[first.to_array()], (s.fuse * 1000.) as u64);

    let mut dice = Dice(7);
    let (mut chips, mut embers) = (Vec::<Chip>::new(), Vec::<Ember>::new());
    let mut bursts = Vec::<Burst>::new();
    let mut worn = 0f32;
    let (mut shake, mut flash, mut fired_all) = (0f32, 0f32, 0usize);
    let (mut sim_ms, mut sim_top, mut sims) = (0f32, 0f32, 0u32);
    let dt = 1. / FPS;
    let warm = 24;
    let frames = (s.seconds * FPS) as u32;
    let limit = if scene == "single" { 90 } else { 1400 };
    for i in 0..warm + frames {
        let running = i >= warm;
        let n = i.saturating_sub(warm);
        let t = n as f32 * dt;
        if running && n > range[1] {
            break;
        }
        if running {
            let mut out = game.frame(&FrameInput::default(), dt);
            view::upload(&mut gpu, &mut game, &mut out);
            let steps = game.take_blast_film();
            let hit = !steps.is_empty();
            for (fired, gone) in steps {
                fired_all += fired.len();
                // 按场的格子归堆，几百个同时炸也只算几十处。
                let mut heaps: BTreeMap<[i32; 3], (Vec3, f32)> = BTreeMap::new();
                let grid = (s.cell * 3.).max(1.);
                for p in &fired {
                    let c = IVec3::from(*p).as_vec3() + 0.5;
                    let e = heaps.entry((c / grid).floor().as_ivec3().to_array()).or_default();
                    e.0 += c;
                    e.1 += 1.;
                }
                field.block(|p| solid(&game, p));
                for (sum, many) in heaps.values() {
                    let c = *sum / *many;
                    field.detonate(c, *many);
                    let r = 4.6 * many.cbrt();
                    if c.y - (ground as f32) < 4. + s.cell * 2. {
                        field.kick_dust(Vec3::new(c.x, ground as f32 + 1.2, c.z), r * 1.5, 1.1, 22. * s.cell.sqrt() * 1.4);
                    }
                    let close = bursts.iter_mut().find(|b| b.at.distance(c) < b.reach * 0.45);
                    match close {
                        Some(b) => {
                            b.age = b.age.min(0.4);
                            b.reach = b.reach.max(r * 1.2);
                        }
                        None => bursts.push(Burst { at: c, reach: r * 1.2, age: 0. }),
                    }
                    let sparks = if scene == "single" { 46 } else { 3 };
                    for _ in 0..sparks {
                        let dir = (dice.dir() + Vec3::Y * 0.55).normalize_or_zero();
                        embers.push(Ember {
                            at: c + dir * 0.8,
                            vel: dir * dice.span(7., 21.) * s.cell.max(0.5).sqrt() * 1.3,
                            age: 0.,
                            life: dice.span(0.4, 1.5) * s.cell.max(0.5).sqrt() * 1.3,
                            half: dice.span(0.035, 0.085) * (s.cell * 4.).sqrt(),
                        });
                    }
                }
                let source = if fired.is_empty() {
                    bursts.last().map_or(middle, |b| b.at)
                } else {
                    fired.iter().map(|p| IVec3::from(*p).as_vec3() + 0.5).sum::<Vec3>() / fired.len() as f32
                };
                let gone: Vec<_> = gone
                    .iter()
                    .filter(|(_, b)| *b != tnt && game.registry().def(*b).is_some_and(|d| d.solid))
                    .collect();
                let room = limit.max(chips.len()) - chips.len();
                let want = if scene == "single" { 60 } else { 36 };
                let take = want.min(room).min(gone.len());
                for k in 0..take {
                    let (p, b) = gone[(k * gone.len() + (dice.next() * gone.len() as f32) as usize) / take % gone.len()];
                    let Some(set) = name_of(&game, *b).and_then(|n| tiles.get(&n)) else { continue };
                    let c = IVec3::from(*p).as_vec3() + 0.5;
                    let away = (c - source).normalize_or_zero();
                    let up = dice.span(0.6, 1.5);
                    let dir = (away * Vec3::new(1., 0.3, 1.) + Vec3::Y * up + dice.dir() * 0.35).normalize_or_zero();
                    let big = s.cell.max(0.25) * 4.;
                    let half = dice.span(0.09, 0.30) * if scene == "single" { 1. } else { 1.9 };
                    chips.push(Chip {
                        at: c + Vec3::Y * 0.3,
                        vel: dir * dice.span(7., 15.) * big.powf(0.42),
                        turn: Quat::from_scaled_axis(dice.dir() * 3.),
                        spin: dice.dir() * dice.span(3., 11.),
                        half,
                        tiles: *set,
                        age: 0.,
                        life: dice.span(3.5, 6.5) * big.powf(0.3),
                        hot: if dice.next() < 0.3 { dice.span(0.4, 1.1) * big.powf(0.3) } else { 0. },
                    });
                }
                let kick = (fired.len() as f32).cbrt();
                // 头一下最重；连着炸时人会习惯，只留一点低低的颤。
                worn = (worn + 0.35 * kick).min(1.);
                let most = 0.6 - 0.52 * worn;
                shake = shake.max((shake + 0.22 * kick).min(most));
                flash = flash.max((0.5 + 0.12 * kick).min(1.));
            }
            // 炸药边上冒着的火和飞着的碎块。
            for c in &mut chips {
                c.age += dt;
                for _ in 0..4 {
                    let h = dt / 4.;
                    c.vel.y -= 22. * h;
                    c.vel *= 1. - 0.25 * h;
                    let next = c.at + c.vel * h;
                    let foot = next - Vec3::Y * c.half;
                    if solid(&game, foot.floor().as_ivec3()) {
                        if c.vel.y < 0. && !solid(&game, (Vec3::new(next.x, c.at.y, next.z)).floor().as_ivec3()) {
                            c.at.y = foot.y.floor() + 1. + c.half;
                            c.vel = Vec3::new(c.vel.x * 0.55, -c.vel.y * 0.3, c.vel.z * 0.55);
                            c.spin *= 0.5;
                            if c.vel.length() < 1.2 {
                                c.vel = Vec3::ZERO;
                                c.spin = Vec3::ZERO;
                                // 停下来的碎块平放。
                                let (y, _, _) = c.turn.to_euler(glam::EulerRot::YXZ);
                                c.turn = c.turn.slerp(Quat::from_rotation_y(y), 0.5);
                            }
                        } else {
                            c.vel = Vec3::new(-c.vel.x * 0.3, c.vel.y, -c.vel.z * 0.3);
                        }
                    } else {
                        c.at = next;
                    }
                    c.turn = (Quat::from_scaled_axis(c.spin * h) * c.turn).normalize();
                }
                if c.age < c.hot {
                    if s.cell >= 1. {
                        field.trail(c.at, 0.3, 0.5 * (1. - c.age / c.hot));
                    }
                    // 烧着的碎块一路掉火星。
                    for _ in 0..2 {
                        embers.push(Ember {
                            at: c.at + dice.dir() * c.half,
                            vel: c.vel * 0.15 + dice.dir(),
                            age: 0.,
                            life: dice.span(0.25, 0.7),
                            half: dice.span(0.03, 0.06) * (s.cell * 4.).sqrt(),
                        });
                    }
                }
            }
            chips.retain(|c| c.age < c.life);
            for e in &mut embers {
                e.age += dt;
                e.vel.y -= 9. * dt;
                e.vel *= 1. - 1.4 * dt;
                e.at += e.vel * dt;
            }
            embers.retain(|e| e.age < e.life && !solid(&game, e.at.floor().as_ivec3()));
            bursts.iter_mut().for_each(|b| b.age += dt);
            shake *= (-3.6 * dt).exp();
            worn *= (-0.4 * dt).exp();
            let start = Instant::now();
            if !bursts.is_empty() {
                field.step(dt);
                let ms = start.elapsed().as_secs_f32() * 1000.;
                (sim_ms, sim_top, sims) = (sim_ms + ms, sim_top.max(ms), sims + 1);
            }
            if hit {
                catch_up(&mut game, &mut gpu);
            }
        }
        let draw = !running || (n >= range[0] && n % every == 0);
        if !draw {
            flash *= 0.55;
            continue;
        }
        let mut sparks: Vec<Spark> = embers
            .iter()
            .map(|e| {
                let k = e.age / e.life;
                let (color, bright) = match k {
                    k if k < 0.3 => ([1., 0.88, 0.5], 9.),
                    k if k < 0.65 => ([1., 0.58, 0.15], 5.),
                    _ => ([0.85, 0.26, 0.06], 2.5),
                };
                Spark {
                    at: e.at.to_array(),
                    half: e.half * (1. - k * 0.6),
                    color: [color[0], color[1], color[2], bright],
                }
            })
            .collect();
        let mut fuses = Vec::new();
        if t < s.fuse {
            let k = t / s.fuse;
            let base = first.as_vec3();
            fuses.push(Fuse { at: base, burnt: k * 0.95 });
            // 引信头上蹦火星。
            for j in 0..14 {
                let life = 0.35;
                let clock = t / life + j as f32 / 14.;
                let age = clock.fract() * life;
                let mut own = Dice((clock.floor() as u32).wrapping_mul(977) ^ (j * 131 + 5));
                own.next();
                let dir = (own.dir() * Vec3::new(1., 0.4, 1.) + Vec3::Y * 1.1).normalize_or_zero();
                let p = base + Vec3::new(0.5, 1.04, 0.5) + dir * own.span(1.5, 3.4) * age - Vec3::Y * 5. * age * age;
                sparks.push(Spark {
                    at: p.to_array(),
                    half: 0.03,
                    color: if age < life * 0.5 { [1., 0.9, 0.6, 10.] } else { [1., 0.55, 0.15, 5.] },
                });
            }
        }
        {
            let mut out = shared.lock().unwrap();
            out.show(&field);
            (out.time, out.flash, out.sun_share) = (t, flash, 0.72);
            (out.bursts, out.fuses, out.sparks) = (bursts.clone(), fuses, sparks);
        }
        flash *= 0.55;
        let mesh = mesh_of(&chips, 1000 + u64::from(i));
        if let Some((voxels, device)) = gpu.voxels() {
            voxels.set_dynamic(device, &mesh);
        }
        weather.update(&mut gpu, &game, eye, if running { dt } else { 0. });
        if let Some(sky) = gpu.voxels().and_then(|(v, _)| v.sky_override.as_mut()) {
            let [dust, heaps, veils] = at.mood;
            sky.mood = Mood { dust, heaps, veils };
        }
        // 震动幅度小、收得快，只晃方向。
        let wave = |f: f32, p: f32| (t * f + p).sin() + 0.5 * (t * f * 2.3 + p * 2.).sin();
        let side = gaze.cross(Vec3::Y).normalize();
        let sway = (side * wave(31., 0.) + Vec3::Y * wave(27., 1.7)) * shake * 0.011;
        let frame = Frame {
            eye,
            forward: (gaze + sway).normalize(),
            up: Vec3::Y,
            seconds: t,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.,
            far: far as f32 * 16. * 1.5,
        };
        let file = if running {
            take::tagged(path, &format!("-{n:04}"))
        } else {
            take::tagged(path, "-warm")
        };
        take::render(&mut gpu, &frame, size, &file)?;
        if running && n % 15 == 0 && std::env::var_os("MW_BOOM_ROWS").is_some() {
            use mw_blastfx::field::{at, NX, NY, NZ};
            let rows: Vec<String> = (0..NY).step_by(5).map(|y| {
                let cells = (0..NZ).flat_map(|z| (0..NX).map(move |x| at(x, y, z)));
                let many = cells.filter(|&i| field.mat[i][1] + field.mat[i][2] > 0.1).count();
                many.to_string()
            }).collect();
            eprintln!("各层 {}", rows.join(" "));
        }
        if running && n % 15 == 0 {
            eprintln!(
                "{n}/{frames} 起爆 {fired_all} 碎块 {} 场每帧 {:.1} ms 最长 {:.1}",
                chips.len(),
                sim_ms / sims.max(1) as f32,
                sim_top
            );
        }
    }
    eprintln!("完：起爆 {fired_all}，场平均 {:.1} ms，最长 {:.1} ms", sim_ms / sims.max(1) as f32, sim_top);
    Ok(())
}

fn name_of(game: &VoxelGame, id: BlockId) -> Option<String> {
    game.registry().def(id).map(|d| d.name.to_string())
}
